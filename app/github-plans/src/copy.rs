//! The copy of the plans on the device.
//!
//! Everything is in one folder. Each version of the plans has a folder there,
//! named after its commit, and `state.json` says which one is in use. Beside it,
//! `progress.json` holds what is known about the pull requests, and `products.json` the
//! products that the person has added.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock, RwLockWriteGuard};

use flate2::read::GzDecoder;
use plan_reader::PullRequest;
use serde::{Deserialize, Serialize};
use tar::Archive;

use crate::products::Products;
use crate::Problem;

/// More than this in one archive can't be plans.
const MOST_BYTES: u64 = 200_000_000;

/// Whose plans the copy holds, and which version of them is in use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    pub account: u64,
    /// As "owner/name".
    pub repository: Option<String>,
    pub commit: Option<String>,
    /// When the app last got the plans, in seconds since 1970.
    pub got: Option<u64>,
    /// Files whose names can't be stored, as paths in the repository.
    pub left_out: Vec<String>,
}

impl State {
    /// Whether the plans are from this repository.
    pub fn holds(&self, repository: &str) -> bool {
        self.repository.as_deref() == Some(repository)
    }
}

/// What the device keeps about the pull requests of one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Kept {
    /// When they were got, in seconds since 1970.
    pub got: u64,
    /// GitHub's name for this version of the list, to ask whether it changed.
    pub etag: Option<String>,
    /// The time of the newest change to any pull request, as GitHub writes it. The
    /// next reading goes back to there.
    pub newest: Option<String>,
    /// Only those that name a unit.
    pub pulls: Vec<PullRequest>,
}

/// What is kept of each repository, by its name in small letters.
pub(crate) type Progress = BTreeMap<String, Kept>;

/// The version of the form in which the progress is written.
const PROGRESS_FORMAT: u32 = 2;

#[derive(Serialize, Deserialize)]
struct ProgressFile<T> {
    format: u32,
    repositories: T,
}

pub(crate) struct Copy {
    root: PathBuf,
    /// Held for reading while the plans are read, and for writing while others
    /// are put in use or deleted. A thread must not take it twice.
    in_use: RwLock<()>,
}

impl Copy {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            in_use: RwLock::default(),
        }
    }

    /// A state file that is absent or can't be read counts as none.
    pub fn state(&self) -> Option<State> {
        let text = fs::read(self.root.join("state.json")).ok()?;
        serde_json::from_slice(&text).ok()
    }

    pub fn save_state(&self, state: &State) -> io::Result<()> {
        let _changing = self.change();
        self.write_state(state)
    }

    /// For a caller that holds the lock.
    fn write_state(&self, state: &State) -> io::Result<()> {
        self.write("state.json", state)
    }

    /// A file that is absent, can't be read or has another format counts as none.
    pub fn progress(&self) -> Progress {
        let read = || {
            let text = fs::read(self.root.join("progress.json")).ok()?;
            serde_json::from_slice::<ProgressFile<Progress>>(&text).ok()
        };
        read()
            .filter(|file| file.format == PROGRESS_FORMAT)
            .map(|file| file.repositories)
            .unwrap_or_default()
    }

    pub fn save_progress(&self, progress: &Progress) -> io::Result<()> {
        let _changing = self.change();
        let file = ProgressFile {
            format: PROGRESS_FORMAT,
            repositories: progress,
        };
        self.write("progress.json", &file)
    }

    /// A file that is absent or can't be read counts as none.
    pub fn products(&self) -> Option<Products> {
        let text = fs::read(self.root.join("products.json")).ok()?;
        serde_json::from_slice(&text).ok()
    }

    pub fn save_products(&self, products: &Products) -> io::Result<()> {
        let _changing = self.change();
        self.write("products.json", products)
    }

    /// For a caller that holds the lock.
    ///
    /// Writes a new file and renames it over the old one, so that a failure
    /// halfway leaves the old one whole.
    fn write(&self, name: &str, contents: &impl Serialize) -> io::Result<()> {
        let text = serde_json::to_vec_pretty(contents)?;
        fs::create_dir_all(&self.root)?;
        let new = self.root.join(format!("{name}.new"));
        fs::write(&new, text)?;
        fs::rename(&new, self.root.join(name))
    }

    /// The folder with the plans in use.
    pub fn folder(&self) -> Option<PathBuf> {
        let folder = self.root.join(self.state()?.commit?);
        folder.is_dir().then_some(folder)
    }

    /// Lends the folder with the plans in use, which stays whole until `work`
    /// is done.
    pub fn read<T>(&self, work: impl FnOnce(Option<&Path>) -> T) -> T {
        let _reading = self.in_use.read().unwrap_or_else(PoisonError::into_inner);
        work(self.folder().as_deref())
    }

    /// Waits until nobody reads the plans. A panic elsewhere doesn't matter,
    /// because what is on the disk is always whole.
    fn change(&self) -> RwLockWriteGuard<'_, ()> {
        self.in_use.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Unpacks a gzipped tar archive from GitHub and puts it in use.
    ///
    /// `state` names the archive's commit. The files left out are added to it.
    /// Until the state is saved, the version before this one stays in use.
    pub fn replace(&self, state: State, archive: impl Read) -> Result<(), Problem> {
        self.replace_up_to(MOST_BYTES, state, archive)
    }

    fn replace_up_to(
        &self,
        most_bytes: u64,
        mut state: State,
        archive: impl Read,
    ) -> Result<(), Problem> {
        // It becomes a folder's name, so it must not lead anywhere else.
        let commit = match &state.commit {
            Some(commit)
                if !commit.is_empty() && commit.bytes().all(|b| b.is_ascii_alphanumeric()) =>
            {
                commit
            }
            other => return Err(Problem::GitHub(format!("not a commit: {other:?}"))),
        };
        let before = self.folder();
        fs::create_dir_all(&self.root)?;
        self.remove_folders_except(before.as_deref())?;

        let new = self.root.join(format!("{commit}.new"));
        fs::create_dir(&new)?;
        state.left_out = unpack(archive, &new, most_bytes)?;

        // Only now, because an archive can take long to arrive.
        let _changing = self.change();
        let folder = self.root.join(commit);
        // Another repository can have the same commit, and then the folder in use has
        // this name already. It stays until the new one is in its place.
        let old = self.root.join(format!("{commit}.old"));
        let taken = folder.is_dir();
        if taken {
            fs::rename(&folder, &old)?;
        }
        let put_in_use = fs::rename(&new, &folder).and_then(|()| self.write_state(&state));
        if let Err(error) = put_in_use {
            if taken {
                let _ = fs::remove_dir_all(&folder);
                let _ = fs::rename(&old, &folder);
            }
            return Err(error.into());
        }

        // If this fails, the next update does it.
        let _ = self.remove_folders_except(self.folder().as_deref());
        Ok(())
    }

    fn remove_folders_except(&self, kept: Option<&Path>) -> io::Result<()> {
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() && Some(entry.path().as_path()) != kept {
                fs::remove_dir_all(entry.path())?;
            }
        }
        Ok(())
    }

    /// Deletes the plans and the progress. The account and the products stay.
    pub fn clear_plans(&self, account: u64) -> io::Result<()> {
        let _changing = self.change();
        self.write_state(&State {
            account,
            ..State::default()
        })?;
        match fs::remove_file(self.root.join("progress.json")) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        self.remove_folders_except(None)
    }

    /// Deletes everything.
    pub fn clear(&self) -> io::Result<()> {
        let _changing = self.change();
        match fs::remove_dir_all(&self.root) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

/// Unpacks the files into `folder`, and returns the paths of those left out
/// because a device can't store their names.
fn unpack(archive: impl Read, folder: &Path, most_bytes: u64) -> Result<Vec<String>, Problem> {
    let mut left_out = Vec::new();
    let mut stored = Stored::default();
    let mut bytes_left = most_bytes;
    let mut archive = Archive::new(GzDecoder::new(archive));

    for entry in archive.entries().map_err(broken)? {
        let mut entry = entry.map_err(broken)?;
        let path = entry.path_bytes().into_owned();
        // Split by hand, so that a backslash is a character on every system.
        let parts: Vec<&[u8]> = path.split(|byte| *byte == b'/').collect();
        if path.starts_with(b"/") || parts.contains(&b"..".as_slice()) {
            let path = String::from_utf8_lossy(&path);
            return Err(Problem::Archive(format!("unsafe path: {path}")));
        }
        // GitHub puts everything in one folder of its own.
        let parts = &parts[1..];
        // The folders are made for the files in them. This also passes over
        // links, and the entry with details that GitHub puts first.
        if !entry.header().entry_type().is_file()
            || parts.is_empty()
            || parts.iter().any(|part| part.starts_with(b"."))
        {
            continue;
        }
        let path = parts.join(&b'/');
        let path = match String::from_utf8(path) {
            Ok(path) if path.split('/').all(can_be_stored) && stored.add(&path) => path,
            Ok(path) => {
                left_out.push(path);
                continue;
            }
            Err(error) => {
                left_out.push(String::from_utf8_lossy(error.as_bytes()).into_owned());
                continue;
            }
        };

        let file = folder.join(path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        write_file(&mut entry, &file, &mut bytes_left)?;
    }

    // The checksum comes last, so read on to the end to have it checked.
    let mut rest = archive.into_inner().take(most_bytes);
    io::copy(&mut rest, &mut io::sink()).map_err(broken)?;
    Ok(left_out)
}

/// Copies by hand, because a failure to read means a broken archive and a
/// failure to write means trouble on the device.
fn write_file(from: &mut impl Read, to: &Path, bytes_left: &mut u64) -> Result<(), Problem> {
    let mut file = File::create(to)?;
    let mut buffer = [0; 16 * 1024];
    loop {
        let count = match from.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(broken(error)),
        };
        *bytes_left = bytes_left
            .checked_sub(count as u64)
            .ok_or_else(|| Problem::Archive("too large".into()))?;
        file.write_all(&buffer[..count])?;
    }
}

fn broken(error: io::Error) -> Problem {
    Problem::Archive(error.to_string())
}

/// Whether Windows can store a file or folder with this name.
///
/// The same on every system, so that every device shows the same plans. Windows
/// itself may lose such a file without an error.
fn can_be_stored(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|device| {
            stem.strip_prefix(device)
                .is_some_and(|number| matches!(number.as_bytes(), [b'1'..=b'9']))
        });
    !(reserved
        || name.ends_with([' ', '.'])
        || name.contains(|c: char| c < ' ' || r#"<>:"\|?*"#.contains(c)))
}

/// The paths stored so far, in small letters, because Windows takes names that
/// differ only in capitals for the same one.
#[derive(Default)]
struct Stored {
    files: HashSet<String>,
    folders: HashSet<String>,
}

impl Stored {
    /// Adds a file, unless another file or folder is in its place already.
    fn add(&mut self, path: &str) -> bool {
        let path = path.to_lowercase();
        let folders: Vec<&str> = path.match_indices('/').map(|(at, _)| &path[..at]).collect();
        if self.files.contains(&path)
            || self.folders.contains(&path)
            || folders.iter().any(|folder| self.files.contains(*folder))
        {
            return false;
        }
        self.folders.extend(folders.into_iter().map(String::from));
        self.files.insert(path);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A folder in the system's temporary place, removed when dropped.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!(
                "github-plans-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(name);
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        /// A copy whose folder does not exist at first.
        fn copy(&self) -> Copy {
            Copy::new(self.0.join("app").join("copy"))
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn state(commit: &str) -> State {
        State {
            account: 7,
            repository: Some("someone/tatty-plans".into()),
            commit: Some(commit.into()),
            got: Some(1_700_000_000),
            left_out: Vec::new(),
        }
    }

    #[test]
    fn progress_that_is_not_understood_counts_as_none() {
        let folder = TempFolder::new();
        let copy = folder.copy();
        assert!(copy.progress().is_empty());
        let kept = Kept {
            got: 1_700_000_000,
            etag: None,
            newest: Some("2025-03-14T01:02:03Z".into()),
            pulls: Vec::new(),
        };
        let progress = Progress::from([("acme/demo".into(), kept)]);
        copy.save_progress(&progress).unwrap();
        assert_eq!(copy.progress(), progress);

        let file = copy.root.join("progress.json");
        let text = fs::read_to_string(&file).unwrap();
        for other in [&text.replace("\"format\": 2", "\"format\": 1"), "{", ""] {
            assert_ne!(other, text);
            fs::write(&file, other).unwrap();
            assert!(copy.progress().is_empty());
        }

        copy.save_progress(&progress).unwrap();
        copy.clear().unwrap();
        assert!(copy.progress().is_empty() && !file.exists());
    }

    const OUTER: &str = "owner-tatty-plans-0123456/";

    /// An archive like GitHub's, with paths exactly as given.
    struct Packed(tar::Builder<GzEncoder<Vec<u8>>>);

    impl Packed {
        fn new() -> Self {
            let encoder = GzEncoder::new(Vec::new(), Compression::default());
            let mut packed = Self(tar::Builder::new(encoder));
            let details = b"52 comment=0123456789012345678901234567890123456789\n";
            packed.add(tar::EntryType::XGlobalHeader, b"pax_global_header", details);
            packed.add(tar::EntryType::Directory, OUTER.as_bytes(), b"");
            packed
        }

        /// Writes the path into the header itself, because `tar` refuses to
        /// make unsafe ones.
        fn add(&mut self, kind: tar::EntryType, path: &[u8], contents: &[u8]) {
            let mut header = tar::Header::new_ustar();
            header.as_old_mut().name[..path.len()].copy_from_slice(path);
            header.set_entry_type(kind);
            header.set_mode(0o644);
            header.set_size(contents.len() as u64);
            header.set_cksum();
            self.0.append(&header, contents).unwrap();
        }

        /// Adds a file inside GitHub's outer folder.
        fn file(mut self, path: &str, contents: &str) -> Self {
            let path = format!("{OUTER}{path}");
            self.add(
                tar::EntryType::Regular,
                path.as_bytes(),
                contents.as_bytes(),
            );
            self
        }

        fn finish(self) -> Vec<u8> {
            self.0.into_inner().unwrap().finish().unwrap()
        }
    }

    /// Every file under a folder, with its contents. Folders end in a slash.
    fn contents(folder: &Path) -> BTreeMap<String, String> {
        let mut found = BTreeMap::new();
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            if entry.path().is_dir() {
                for (path, text) in contents(&entry.path()) {
                    found.insert(format!("{name}/{path}"), text);
                }
                found.insert(format!("{name}/"), String::new());
            } else {
                found.insert(name, fs::read_to_string(entry.path()).unwrap());
            }
        }
        found
    }

    /// The files in use, without the folders.
    fn files_in_use(copy: &Copy) -> Vec<(String, String)> {
        let mut found = contents(&copy.folder().unwrap());
        found.retain(|path, _| !path.ends_with('/'));
        found.into_iter().collect()
    }

    fn files(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        let pair = |(path, text): &(&str, &str)| (path.to_string(), text.to_string());
        expected.iter().map(pair).collect()
    }

    /// The names of the folders beside the state file.
    fn versions(copy: &Copy) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&copy.root)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// A copy that has the version `aaa` in use.
    fn copy_in_use(temp: &TempFolder) -> Copy {
        let copy = temp.copy();
        let archive = Packed::new()
            .file("Garden/Notes.md", "old")
            .file("Garden/Gone.md", "old")
            .finish();
        copy.replace(state("aaa"), &archive[..]).unwrap();
        copy
    }

    #[test]
    fn a_state_is_read_back_as_it_was_saved() {
        let temp = TempFolder::new();
        let copy = temp.copy();
        assert_eq!(copy.state(), None);

        let mut saved = state("aaa");
        saved.left_out.push("Garden/What?.md".into());
        for state in [saved, State::default()] {
            copy.save_state(&state).unwrap();
            assert_eq!(copy.state(), Some(state));
        }
        // Nothing is left beside the state file.
        assert_eq!(fs::read_dir(&copy.root).unwrap().count(), 1);

        fs::write(copy.root.join("state.json"), "not JSON").unwrap();
        assert_eq!(copy.state(), None);
    }

    #[test]
    fn the_folder_in_use_has_to_exist() {
        let temp = TempFolder::new();
        let copy = temp.copy();
        assert_eq!(copy.folder(), None);
        copy.save_state(&state("aaa")).unwrap();
        assert_eq!(copy.folder(), None);
        fs::create_dir(copy.root.join("aaa")).unwrap();
        assert_eq!(copy.folder(), Some(copy.root.join("aaa")));
        copy.save_state(&State::default()).unwrap();
        assert_eq!(copy.folder(), None);
    }

    #[test]
    fn clearing_leaves_nothing() {
        let temp = TempFolder::new();
        let copy = temp.copy();
        // There is nothing to clear yet.
        copy.clear().unwrap();

        copy.save_state(&state("aaa")).unwrap();
        for folder in ["aaa", "bbb.new"] {
            let project = copy.root.join(folder).join("Garden");
            fs::create_dir_all(&project).unwrap();
            fs::write(project.join("Notes.md"), "text").unwrap();
        }
        copy.clear().unwrap();
        assert!(!copy.root.exists());
        assert_eq!(copy.state(), None);
        assert_eq!(copy.folder(), None);
    }

    #[test]
    fn a_whole_archive_replaces_the_copy() {
        let temp = TempFolder::new();
        let copy = copy_in_use(&temp);
        let old = [("Garden/Gone.md", "old"), ("Garden/Notes.md", "old")];
        assert_eq!(files_in_use(&copy), files(&old));

        let large = "0123456789".repeat(10_000);
        let mut archive = Packed::new()
            .file("Garden/Notes.md", "new")
            .file("Garden/Watering/Large.md", &large)
            .file("Garden/.drafts/Part.md", "hidden")
            .file(".hidden.md", "hidden")
            .file("Read me.md", "");
        let link = format!("{OUTER}Garden/Link.md");
        archive.add(tar::EntryType::Symlink, link.as_bytes(), b"");
        copy.replace(state("bbb"), &archive.finish()[..]).unwrap();

        assert_eq!(copy.state(), Some(state("bbb")));
        assert_eq!(copy.folder(), Some(copy.root.join("bbb")));
        let new = [
            ("Garden/Notes.md", "new"),
            ("Garden/Watering/Large.md", large.as_str()),
            ("Read me.md", ""),
        ];
        assert_eq!(files_in_use(&copy), files(&new));
    }

    #[test]
    fn a_bad_archive_leaves_the_copy() {
        let temp = TempFolder::new();
        let copy = copy_in_use(&temp);
        let plans = contents(&copy.root.join("aaa"));
        let saved = fs::read(copy.root.join("state.json")).unwrap();
        let refused = |most_bytes: u64, archive: &[u8]| {
            let result = copy.replace_up_to(most_bytes, state("bbb"), archive);
            assert!(matches!(result, Err(Problem::Archive(_))), "{result:?}");
            assert_eq!(fs::read(copy.root.join("state.json")).unwrap(), saved);
            assert_eq!(copy.folder(), Some(copy.root.join("aaa")));
            assert_eq!(contents(&copy.root.join("aaa")), plans);
        };

        // Cut off at every place, also in the checksum at the end.
        let whole = Packed::new().file("Garden/Notes.md", "new").finish();
        for length in 0..whole.len() {
            refused(MOST_BYTES, &whole[..length]);
        }
        refused(MOST_BYTES, b"not an archive");

        for path in [
            "../outside.md",
            "owner-tatty-plans-0123456/../../outside.md",
            "owner-tatty-plans-0123456/.hidden/../outside.md",
            "owner-tatty-plans-0123456/..",
            "/outside.md",
        ] {
            for kind in [tar::EntryType::Regular, tar::EntryType::Symlink] {
                let mut archive = Packed::new().file("Garden/Notes.md", "new");
                archive.add(kind, path.as_bytes(), b"");
                refused(MOST_BYTES, &archive.finish());
            }
        }
        assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 1);

        // The limit is on all files together.
        let two = || {
            Packed::new()
                .file("One.md", "12345")
                .file("Two.md", "12345")
        };
        refused(9, &two().finish());
        copy.replace_up_to(10, state("bbb"), &two().finish()[..])
            .unwrap();
    }

    #[test]
    fn a_commit_that_is_no_folder_name_is_refused() {
        let temp = TempFolder::new();
        let copy = copy_in_use(&temp);
        let archive = Packed::new().file("Garden/Notes.md", "new").finish();
        for commit in [None, Some(""), Some("../bbb"), Some("bbb\n")] {
            let mut new = state("aaa");
            new.commit = commit.map(String::from);
            assert!(copy.replace(new, &archive[..]).is_err());
            assert_eq!(copy.state(), Some(state("aaa")));
            assert_eq!(versions(&copy), ["aaa"]);
        }
    }

    #[test]
    fn an_update_works_after_an_interrupted_one() {
        let archive = Packed::new().file("Garden/Notes.md", "new").finish();
        // Interrupted while unpacking, and just before the state was saved.
        for leftover in ["bbb.new", "bbb"] {
            // During the first download, and during a later one.
            for first in [true, false] {
                let temp = TempFolder::new();
                let copy = if first {
                    temp.copy()
                } else {
                    copy_in_use(&temp)
                };
                let project = copy.root.join(leftover).join("Garden");
                fs::create_dir_all(&project).unwrap();
                fs::write(project.join("Notes.md"), "ha").unwrap();
                fs::write(project.join("Leftover.md"), "half").unwrap();
                fs::write(copy.root.join("state.json.new"), "{").unwrap();

                copy.replace(state("bbb"), &archive[..]).unwrap();
                assert_eq!(copy.state(), Some(state("bbb")));
                assert_eq!(files_in_use(&copy), files(&[("Garden/Notes.md", "new")]));
                assert_eq!(versions(&copy), ["bbb"]);
            }
        }
    }

    #[test]
    fn only_the_newest_version_stays() {
        let temp = TempFolder::new();
        let copy = copy_in_use(&temp);
        assert_eq!(versions(&copy), ["aaa"]);
        for commit in ["bbb", "ccc"] {
            let archive = Packed::new().file("Garden/Notes.md", commit).finish();
            copy.replace(state(commit), &archive[..]).unwrap();
            assert_eq!(versions(&copy), [commit]);
        }
    }

    #[test]
    fn names_windows_cannot_store_are_left_out() {
        let mut bad: Vec<String> = [
            "a<b.md",
            "a>b.md",
            "a:b.md",
            "a\"b.md",
            "a\\b.md",
            "a|b.md",
            "a?b.md",
            "a*b.md",
            "a\tb.md",
            "a\u{1f}b.md",
            "space ",
            "dot.",
            "What?/Notes.md",
            "Garden /Notes.md",
            "nul/Notes.md",
            "CON",
            "con.md",
            "Prn.md",
            "AUX.old.md",
            "NUL",
            "nul .md",
        ]
        .map(String::from)
        .to_vec();
        for number in 1..=9 {
            bad.push(format!("COM{number}"));
            bad.push(format!("lpt{number}.md"));
        }
        let good = [
            "COM0.md",
            "COM10.md",
            "Common.md",
            "Console.md",
            "Garden/Notes.md",
            "Garden/a b.c.md",
            "Garden/caf\u{e9}.md",
        ];

        let mut archive = Packed::new();
        for path in &bad {
            archive = archive.file(path, "bad");
        }
        for path in good {
            archive = archive.file(path, "good");
        }
        // Each is in the place of a file or folder from before.
        for path in [
            "garden/NOTES.md",
            "Garden/CAF\u{c9}.md",
            "garden",
            "common.md/x",
        ] {
            archive = archive.file(path, "second");
            bad.push(path.into());
        }
        let path = [OUTER.as_bytes(), b"caf\xe9.md"].concat();
        archive.add(tar::EntryType::Regular, &path, b"bad");
        bad.push("caf\u{fffd}.md".into());

        let temp = TempFolder::new();
        let copy = temp.copy();
        copy.replace(state("aaa"), &archive.finish()[..]).unwrap();
        assert_eq!(copy.state().unwrap().left_out, bad);
        assert_eq!(files_in_use(&copy), files(&good.map(|path| (path, "good"))));

        // The next version has nothing to leave out.
        let archive = Packed::new().file("Notes.md", "text").finish();
        copy.replace(state("bbb"), &archive[..]).unwrap();
        assert_eq!(copy.state(), Some(state("bbb")));
    }
}
