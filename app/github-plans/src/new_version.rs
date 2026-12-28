//! Finds a newer version of the app on its public release page, and downloads it.
//!
//! No sign-in is needed for it, and none is sent along.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::github::GitHub;
use crate::{Addresses, Problem, CLIENT_ID};

/// The file beside each app that says which version is there.
const ABOUT: &str = "update.json";

/// Which of the apps for Android looks for a newer version of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Tatty,
    Trial,
}

impl App {
    /// The tag of the release that always has the newest version.
    fn tag(self) -> &'static str {
        match self {
            Self::Tatty => "phone-app",
            Self::Trial => "trial-app",
        }
    }

    /// The name of the app's file there.
    fn file(self) -> &'static str {
        match self {
            Self::Tatty => "Tatty.apk",
            Self::Trial => "Tatty-Trial.apk",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewVersion {
    /// The last part of `version`. A higher one is newer.
    pub build: u64,
    pub version: String,
    /// In bytes.
    pub size: u64,
    /// The newest first, only those after the installed version.
    pub changes: Vec<String>,
    /// The number and the title of the pull request that a trial is from.
    pub pull: Option<(u64, String)>,
}

/// What came of a download.
#[derive(Debug, PartialEq, Eq)]
pub enum Download {
    /// The file, whole and checked.
    Ready(PathBuf),
    /// Another version has been published since. Nothing was downloaded.
    Newer(NewVersion),
}

/// The newer versions of one installed app.
pub struct NewVersions {
    github: GitHub,
    app: App,
    installed: u64,
    count: Option<u64>,
    folder: PathBuf,
}

/// What `update.json` says. Installed apps read it, so a field may be added, but
/// none may change.
#[derive(Deserialize)]
struct Published {
    version: String,
    size: u64,
    /// Finds a broken download. It doesn't prove who made the app: Android
    /// checks that by the key.
    sha256: String,
    /// How many changes the app has had, up to this version.
    count: Option<u64>,
    /// The titles of the last of them, the newest first.
    changes: Option<Vec<String>>,
    pull: Option<Pull>,
}

#[derive(Deserialize)]
struct Pull {
    number: u64,
    title: String,
}

impl NewVersions {
    /// `installed` is the build of the installed app, or 0 if it was built by
    /// hand. `count` is how many changes it has, if it knows. `folder` is for
    /// the download alone: each one empties it first.
    pub fn new(
        addresses: Addresses,
        app: App,
        installed: u64,
        count: Option<u64>,
        folder: PathBuf,
    ) -> Self {
        Self {
            github: GitHub::new(addresses, CLIENT_ID),
            app,
            installed,
            count,
            folder,
        }
    }

    /// `None` if there is nothing newer, or if the app was built by hand.
    pub fn find(&self) -> Result<Option<NewVersion>, Problem> {
        if self.installed == 0 {
            return Ok(None);
        }
        let (new, _) = self.published()?;
        Ok((new.build > self.installed).then_some(new))
    }

    /// Downloads the version with this build, unless there is another by now.
    /// After a problem, no part of it is left.
    pub fn download(&self, build: u64) -> Result<Download, Problem> {
        match fs::remove_dir_all(&self.folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => fs::create_dir_all(&self.folder)?,
        }

        // Each file is missing for a moment while a build replaces it.
        let missing = |problem| match problem {
            Problem::NoAccess => incomplete(),
            other => other,
        };
        let (new, sha256) = self.published().map_err(missing)?;
        if new.build != build {
            return Ok(Download::Newer(new));
        }
        let response = self
            .github
            .release_file(self.app.tag(), self.app.file())
            .map_err(missing)?;

        let path = self.folder.join(self.app.file());
        let saved = save(response.into_body().into_reader(), &path, new.size, &sha256);
        if let Err(problem) = saved {
            let _ = fs::remove_file(&path);
            return Err(problem);
        }
        Ok(Download::Ready(path))
    }

    /// The version on the release page, whether it is newer or not, and the
    /// SHA-256 of its file.
    fn published(&self) -> Result<(NewVersion, String), Problem> {
        let mut response = self.github.release_file(self.app.tag(), ABOUT)?;
        let body = response.body_mut().read_to_vec();
        let body = body.map_err(|_| Problem::Unreachable)?;
        let published: Published = serde_json::from_slice(&body)
            .map_err(|error| Problem::Archive(format!("{ABOUT} can't be read: {error}")))?;
        let build = build(&published.version)
            .ok_or_else(|| Problem::Archive(format!("{ABOUT} has no valid version")))?;

        let mut changes = published.changes.unwrap_or_default();
        let new = match (published.count, self.count) {
            (Some(published), Some(installed)) => published.saturating_sub(installed),
            _ => 0,
        };
        changes.truncate(usize::try_from(new).unwrap_or(usize::MAX));

        let new = NewVersion {
            build,
            version: published.version,
            size: published.size,
            changes,
            pull: published.pull.map(|pull| (pull.number, pull.title)),
        };
        Ok((new, published.sha256))
    }
}

/// The last of the three numbers of a version.
fn build(version: &str) -> Option<u64> {
    let mut numbers = version.split('.').map(|part| {
        let digits = part.bytes().all(|byte| byte.is_ascii_digit());
        digits.then(|| part.parse().ok()).flatten()
    });
    let (_, _, build) = (numbers.next()??, numbers.next()??, numbers.next()??);
    numbers.next().is_none().then_some(build)
}

fn incomplete() -> Problem {
    Problem::Archive("the new version isn't complete there yet. Try again in a minute".into())
}

/// Writes what is read to `path`, and checks its size and its SHA-256.
fn save(mut from: impl Read, path: &Path, size: u64, sha256: &str) -> Result<(), Problem> {
    let mut file = File::create(path)?;
    let mut sum = Sha256::new();
    let mut bytes = 0;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        // Not `io::copy`, which doesn't tell a broken connection from a full
        // device.
        let read = match from.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(Problem::Unreachable),
        };
        bytes += read as u64;
        if bytes > size {
            return Err(incomplete());
        }
        sum.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
    }
    if bytes != size || hex(&sum.finalize()) != sha256 {
        return Err(incomplete());
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::server::{Reply, Request, Server};
    use serde_json::{json, Value};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    const APK: &[u8] = b"a made-up app";
    const INCOMPLETE: &str = "the new version isn't complete there yet. Try again in a minute";

    /// A stand-in for GitHub, and a folder that is deleted at the end.
    struct Setup {
        server: Server,
        folder: PathBuf,
    }

    impl Setup {
        fn new() -> Self {
            static LAST: AtomicU32 = AtomicU32::new(0);
            let number = LAST.fetch_add(1, Ordering::Relaxed);
            let name = format!("tatty-new-version-{}-{number}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir(&folder).unwrap();
            Self {
                server: Server::start(),
                folder,
            }
        }

        fn versions(&self, app: App, installed: u64, count: Option<u64>) -> NewVersions {
            // Doesn't exist before the first download.
            let folder = self.folder.join("cache").join("new-version");
            NewVersions::new(self.addresses(), app, installed, count, folder)
        }

        fn addresses(&self) -> Addresses {
            Addresses {
                web: self.server.address(),
                api: self.server.address(),
            }
        }

        /// The requests since the last call. None of them may have a key.
        fn requests(&self) -> Vec<Request> {
            let requests = self.server.requests();
            for request in &requests {
                assert_eq!(request.method, "GET");
                assert_eq!(request.header("authorization"), None);
            }
            requests
        }

        fn paths(&self) -> Vec<String> {
            let requests = self.requests().into_iter();
            requests.map(|request| request.path).collect()
        }
    }

    impl Drop for Setup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    /// An `update.json` for `APK`, with only what it has to have.
    fn about(build: u64) -> Value {
        json!({
            "version": format!("0.1.{build}"),
            "size": APK.len(),
            "sha256": hex(&Sha256::digest(APK)),
        })
    }

    fn reply(about: &Value) -> Reply {
        Reply::ok(about.to_string())
    }

    fn missing() -> Reply {
        Reply::new(404, &[], "Not Found")
    }

    fn files(versions: &NewVersions) -> usize {
        fs::read_dir(&versions.folder).unwrap().count()
    }

    #[test]
    fn only_a_higher_build_is_a_new_version() {
        let setup = Setup::new();
        let find = |installed, published| {
            setup.server.prepare(reply(&about(published)));
            setup.versions(App::Tatty, installed, None).find().unwrap()
        };

        let new = find(9, 10).unwrap();
        assert_eq!((new.build, new.version.as_str()), (10, "0.1.10"));
        assert_eq!(new.size, APK.len() as u64);
        assert_eq!(find(10, 10), None);
        assert_eq!(find(11, 10), None);
        let expected = "/TimLewisDev/Tatty/releases/download/phone-app/update.json";
        assert_eq!(setup.paths(), [expected; 3]);

        // Built by hand, so it doesn't even ask.
        let by_hand = setup.versions(App::Tatty, 0, None);
        assert_eq!(by_hand.find().unwrap(), None);
        assert!(setup.requests().is_empty());
    }

    #[test]
    fn only_changes_after_the_installed_version_are_new() {
        let setup = Setup::new();
        let titles: Vec<String> = (28..=57).rev().map(|n| format!("Change {n}")).collect();
        let changes = |installed, published: Option<u64>| {
            let mut about = about(180);
            about["count"] = json!(published);
            about["changes"] = json!(titles);
            setup.server.prepare(reply(&about));
            let versions = setup.versions(App::Tatty, 170, installed);
            versions.find().unwrap().unwrap().changes
        };

        assert_eq!(changes(Some(55), Some(57)), ["Change 57", "Change 56"]);
        // Further behind than there are titles.
        assert_eq!(changes(Some(3), Some(57)), titles);
        assert!(changes(Some(57), Some(57)).is_empty());
        assert!(changes(Some(58), Some(57)).is_empty());
        assert!(changes(None, Some(57)).is_empty());
        assert!(changes(Some(55), None).is_empty());

        // A count without titles.
        let mut about = about(180);
        about["count"] = json!(57);
        setup.server.prepare(reply(&about));
        let versions = setup.versions(App::Tatty, 170, Some(55));
        assert!(versions.find().unwrap().unwrap().changes.is_empty());
    }

    #[test]
    fn a_trial_names_its_pull_request() {
        let setup = Setup::new();
        let mut about = about(12);
        about["pull"] = json!({"number": 4, "title": "Water the \"garden\"", "more": 1});
        about["later"] = json!(["a field that nobody knows yet"]);
        setup.server.prepare(reply(&about));

        let new = setup.versions(App::Trial, 11, None).find().unwrap();
        let pull = new.unwrap().pull;
        assert_eq!(pull, Some((4, "Water the \"garden\"".into())));
        assert_eq!(
            setup.paths(),
            ["/TimLewisDev/Tatty/releases/download/trial-app/update.json"]
        );
    }

    #[test]
    fn a_failed_look_is_a_problem() {
        let setup = Setup::new();
        let limit = Duration::from_millis(300);
        let versions = NewVersions {
            github: GitHub::with_limit(setup.addresses(), CLIENT_ID, limit),
            ..setup.versions(App::Tatty, 1, None)
        };
        let problem = |reply| {
            setup.server.prepare(reply);
            versions.find().unwrap_err()
        };

        assert!(matches!(problem(missing()), Problem::NoAccess));
        assert!(matches!(problem(Reply::silence()), Problem::Unreachable));
        let stuck = reply(&about(2)).stuck();
        assert!(matches!(problem(stuck), Problem::Unreachable));
        let page = Reply::ok("<html>Not JSON</html>");
        assert!(matches!(problem(page), Problem::Archive(_)));

        for field in ["version", "size", "sha256"] {
            let mut about = about(2);
            about.as_object_mut().unwrap().remove(field);
            assert!(matches!(problem(reply(&about)), Problem::Archive(_)));
        }
        for version in [
            "", "2", "0.2", "0.1.2.3", "0.1.", "0.1.+2", "0.1.2-a", "a.1.2",
        ] {
            let mut about = about(2);
            about["version"] = json!(version);
            let problem = problem(reply(&about));
            assert!(matches!(problem, Problem::Archive(_)), "{version}");
        }
        setup.requests();
    }

    #[test]
    fn a_whole_download_is_ready() {
        let setup = Setup::new();
        let cases = [
            (App::Tatty, "phone-app", "Tatty.apk"),
            (App::Trial, "trial-app", "Tatty-Trial.apk"),
        ];
        for (app, tag, file) in cases {
            let versions = setup.versions(app, 1, None);
            // GitHub keeps the files at another address.
            let address = format!("{}/the-file", setup.server.other_address());
            setup.server.prepare(reply(&about(2)));
            let moved = Reply::new(302, &[("Location", &address)], "");
            setup.server.prepare(moved);
            setup.server.prepare(Reply::ok(APK));

            let Download::Ready(path) = versions.download(2).unwrap() else {
                panic!("not ready");
            };
            assert_eq!(path, versions.folder.join(file));
            assert_eq!(fs::read(path).unwrap(), APK);
            // What an earlier download left is gone.
            assert_eq!(files(&versions), 1);
            let release = format!("/TimLewisDev/Tatty/releases/download/{tag}");
            assert_eq!(
                setup.paths(),
                [
                    format!("{release}/update.json"),
                    format!("{release}/{file}"),
                    "/the-file".into()
                ]
            );
        }
    }

    #[test]
    fn a_download_that_does_not_fit_leaves_nothing() {
        let setup = Setup::new();
        let versions = setup.versions(App::Tatty, 1, None);
        let problem = |replies: Vec<Reply>| {
            // Something from before, which must not pass for the new version.
            fs::create_dir_all(&versions.folder).unwrap();
            fs::write(versions.folder.join("Tatty.apk"), "old").unwrap();
            let asked = replies.len();
            for reply in replies {
                setup.server.prepare(reply);
            }
            let problem = versions.download(2).unwrap_err();
            assert_eq!(files(&versions), 0);
            assert_eq!(setup.requests().len(), asked);
            problem
        };
        let not_complete =
            |problem| matches!(problem, Problem::Archive(reason) if reason == INCOMPLETE);

        let short = Reply::ok(&APK[1..]);
        assert!(not_complete(problem(vec![reply(&about(2)), short])));
        // Too long, and it ends before the rest arrives.
        let long = Reply::ok([APK, b"and more"].concat()).stuck();
        assert!(not_complete(problem(vec![reply(&about(2)), long])));
        let mut other = APK.to_vec();
        other[0] ^= 1;
        let other = Reply::ok(other);
        assert!(not_complete(problem(vec![reply(&about(2)), other])));

        assert!(not_complete(problem(vec![missing()])));
        assert!(not_complete(problem(vec![reply(&about(2)), missing()])));
    }

    #[test]
    fn a_broken_connection_is_not_blamed_on_the_device() {
        let setup = Setup::new();
        let limit = Duration::from_millis(300);
        let versions = NewVersions {
            github: GitHub::with_limit(setup.addresses(), CLIENT_ID, limit),
            ..setup.versions(App::Tatty, 1, None)
        };
        for broken in [Reply::ok(APK).stuck(), Reply::ok(APK).cut_off()] {
            setup.server.prepare(reply(&about(2)));
            setup.server.prepare(broken);
            let problem = versions.download(2).unwrap_err();
            assert!(matches!(problem, Problem::Unreachable), "{problem:?}");
            assert_eq!(files(&versions), 0);
        }

        // The device is only to blame if it can't store the file.
        fs::write(setup.folder.join("file"), "").unwrap();
        let versions = NewVersions {
            folder: setup.folder.join("file").join("new-version"),
            ..versions
        };
        let problem = versions.download(2).unwrap_err();
        assert!(matches!(problem, Problem::Device(_)), "{problem:?}");
    }

    #[test]
    fn a_still_newer_version_is_returned_instead() {
        let setup = Setup::new();
        let mut about = about(3);
        about["count"] = json!(9);
        about["changes"] = json!(["Third", "Second", "First"]);
        setup.server.prepare(reply(&about));

        let versions = setup.versions(App::Tatty, 1, Some(7));
        let Download::Newer(new) = versions.download(2).unwrap() else {
            panic!("not newer");
        };
        assert_eq!(new.build, 3);
        assert_eq!(new.changes, ["Third", "Second"]);
        assert_eq!(files(&versions), 0);
        assert_eq!(
            setup.paths(),
            ["/TimLewisDev/Tatty/releases/download/phone-app/update.json"]
        );
    }
}
