//! What the commands for a newer version of the app do, for the window and for the
//! stand-in. Handing the download to Android is the window's own work.

use std::path::PathBuf;
use std::sync::Mutex;

use github_plans::{Addresses, App, Download, NewVersion, NewVersions};
use serde::Serialize;

use crate::problem_text;

/// A newer version, as the page draws it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVersionView {
    /// Names the version when the page asks for its download.
    build: u64,
    /// The line that says that it is there.
    line: String,
    /// What is new in it, the newest first.
    changes: Vec<String>,
    megabytes: u64,
}

/// The installed version, as the page draws it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct InstalledView {
    line: String,
    /// Whether a look for a newer one says anything. An app that was built by hand
    /// has no number to compare.
    comparable: bool,
}

/// The newer versions of the installed app, and the one that is downloaded.
pub struct Updates {
    app: App,
    installed: u64,
    versions: NewVersions,
    /// The finished download, until the next one starts.
    ready: Mutex<Option<PathBuf>>,
}

impl Updates {
    /// Takes the same as [`NewVersions::new`].
    pub fn new(
        addresses: Addresses,
        app: App,
        installed: u64,
        count: Option<u64>,
        folder: PathBuf,
    ) -> Self {
        Self {
            app,
            installed,
            versions: NewVersions::new(addresses, app, installed, count, folder),
            ready: Mutex::default(),
        }
    }

    /// `version` is the whole number of the installed version, such as `0.1.180`.
    pub fn installed(&self, version: &str) -> InstalledView {
        let word = match self.app {
            App::Tatty => "Version",
            App::Trial => "Trial version",
        };
        InstalledView {
            line: format!("{word} {version}"),
            comparable: self.installed != 0,
        }
    }

    pub fn find(&self) -> Result<Option<NewVersionView>, String> {
        let found = self.versions.find();
        let found = found.map_err(|problem| problem_text(&problem, None))?;
        Ok(found.map(|new| view(self.app, new)))
    }

    /// Downloads the version with this build. If another has come out since, that
    /// one is the answer, and nothing is downloaded.
    pub fn download(&self, build: u64) -> Result<Option<NewVersionView>, String> {
        // Held until the end, because two downloads would share one folder.
        let mut ready = self.ready.lock().unwrap();
        *ready = None;
        let download = self.versions.download(build);
        match download.map_err(|problem| problem_text(&problem, None))? {
            Download::Ready(path) => {
                *ready = Some(path);
                Ok(None)
            }
            Download::Newer(new) => Ok(Some(view(self.app, new))),
        }
    }

    /// The file to install.
    #[cfg(not(windows))]
    pub fn ready(&self) -> Result<PathBuf, String> {
        let ready = self.ready.lock().unwrap().clone();
        ready.ok_or_else(|| "The new version isn't downloaded yet.".into())
    }
}

/// Why Android didn't install the update, in its own words.
#[cfg(not(windows))]
pub fn install_problem_text(reason: &str) -> String {
    let reason = reason.trim_end_matches('.');
    format!("Android couldn't install the update: {reason}.")
}

fn view(app: App, new: NewVersion) -> NewVersionView {
    let line = match (app, new.pull) {
        (App::Tatty | App::Windows, _) => format!("Tatty {} is ready.", new.version),
        (App::Trial, Some((number, title))) => {
            format!("A new trial is ready: {title} (pull request {number}).")
        }
        (App::Trial, None) => "A new trial is ready.".into(),
    };
    NewVersionView {
        build: new.build,
        line,
        changes: new.changes,
        megabytes: ((new.size + 500_000) / 1_000_000).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installed_version_is_named() {
        let shown = |app, build, version: &str| {
            let updates = Updates::new(Addresses::default(), app, build, None, PathBuf::new());
            let view = updates.installed(version);
            (view.line, view.comparable)
        };

        let tatty = shown(App::Tatty, 180, "0.1.180");
        assert_eq!(tatty, ("Version 0.1.180".into(), true));
        let trial = shown(App::Trial, 181, "0.1.181");
        assert_eq!(trial, ("Trial version 0.1.181".into(), true));
        let by_hand = shown(App::Tatty, 0, "0.1.0");
        assert_eq!(by_hand, ("Version 0.1.0".into(), false));
    }

    #[test]
    fn a_line_names_the_version_or_the_pull_request() {
        let shown = |app, size, pull: Option<(u64, &str)>| {
            let new = NewVersion {
                build: 180,
                version: "0.1.180".into(),
                size,
                changes: Vec::new(),
                pull: pull.map(|(number, title)| (number, title.into())),
            };
            let view = view(app, new);
            (view.line, view.megabytes)
        };

        let tatty = shown(App::Tatty, 21_028_240, None);
        assert_eq!(tatty, ("Tatty 0.1.180 is ready.".into(), 21));
        let windows = shown(App::Windows, 4_000_000, None);
        assert_eq!(windows, ("Tatty 0.1.180 is ready.".into(), 4));
        let trial = shown(App::Trial, 21_500_000, Some((4, "Water the garden")));
        let line = "A new trial is ready: Water the garden (pull request 4).";
        assert_eq!(trial, (line.into(), 22));
        let nameless = shown(App::Trial, 13, None);
        assert_eq!(nameless, ("A new trial is ready.".into(), 1));
    }
}
