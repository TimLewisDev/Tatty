//! The copy of the plans on the device.
//!
//! Everything is in one folder. Each version of the plans has a folder there,
//! named after its commit, and `state.json` says which one is in use.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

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

pub(crate) struct Copy {
    root: PathBuf,
}

impl Copy {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// A state file that is absent or can't be read counts as none.
    pub fn state(&self) -> Option<State> {
        let text = fs::read(self.root.join("state.json")).ok()?;
        serde_json::from_slice(&text).ok()
    }

    /// Writes a new file and renames it over the old one, so that a failure
    /// halfway leaves the old state whole.
    pub fn save_state(&self, state: &State) -> io::Result<()> {
        let text = serde_json::to_vec_pretty(state)?;
        fs::create_dir_all(&self.root)?;
        let new = self.root.join("state.json.new");
        fs::write(&new, text)?;
        fs::rename(&new, self.root.join("state.json"))
    }

    /// The folder with the plans in use.
    pub fn folder(&self) -> Option<PathBuf> {
        let folder = self.root.join(self.state()?.commit?);
        folder.is_dir().then_some(folder)
    }

    /// Deletes the plans and the state.
    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_dir_all(&self.root) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
