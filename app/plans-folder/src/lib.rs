//! Decides which folder can be the plans folder, and remembers the one chosen
//! in a settings file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use plan_reader::feature_folders;
use serde::{Deserialize, Serialize};

/// The state of the remembered folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Folder {
    NotChosen,
    /// It is gone, or can't be read.
    Missing(PathBuf),
    /// It can be read, but no feature in it has a plan file.
    NoPlans(PathBuf),
    Ready(PathBuf),
}

/// What came of choosing a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Cancelled,
    /// No feature in the folder has a plan file.
    Refused(PathBuf),
    /// The folder is now the remembered one.
    Accepted(PathBuf),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    plans_folder: PathBuf,
}

/// The folder remembered in the `settings` file, as it is on disk now.
///
/// A settings file that is absent or can't be read counts as no choice yet.
pub fn remembered(settings: &Path) -> Folder {
    let Some(folder) = load(settings) else {
        return Folder::NotChosen;
    };
    match has_plans(&folder) {
        Ok(true) => Folder::Ready(folder),
        Ok(false) => Folder::NoPlans(folder),
        Err(_) => Folder::Missing(folder),
    }
}

/// Remembers the `chosen` folder in the `settings` file if it holds plans.
///
/// `None` means that the person cancelled. Unless the folder is accepted, the
/// settings file stays as it was. Fails if the folder can't be read or the
/// settings can't be saved.
pub fn choose(settings: &Path, chosen: Option<PathBuf>) -> io::Result<Choice> {
    let Some(folder) = chosen else {
        return Ok(Choice::Cancelled);
    };
    if !has_plans(&folder)? {
        return Ok(Choice::Refused(folder));
    }
    save(settings, &folder)?;
    Ok(Choice::Accepted(folder))
}

fn has_plans(folder: &Path) -> io::Result<bool> {
    Ok(feature_folders(folder)?.iter().any(|f| f.has_plan))
}

fn load(settings: &Path) -> Option<PathBuf> {
    let text = fs::read(settings).ok()?;
    let settings: Settings = serde_json::from_slice(&text).ok()?;
    Some(settings.plans_folder)
}

/// Writes a new file and renames it over the old one, so that a failure
/// halfway leaves the old settings whole.
fn save(settings: &Path, folder: &Path) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(&Settings {
        plans_folder: folder.to_path_buf(),
    })?;
    if let Some(parent) = settings.parent() {
        fs::create_dir_all(parent)?;
    }
    let new = settings.with_extension("json.new");
    fs::write(&new, text)?;
    fs::rename(&new, settings)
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
                "plans-folder-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(name);
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        /// Where the settings go. Their folder does not exist at first.
        fn settings(&self) -> PathBuf {
            self.0.join("config").join("settings.json")
        }

        /// Makes a folder that holds one plan.
        fn with_plan(&self, name: &str) -> PathBuf {
            let root = self.0.join(name);
            let feature = root.join("Garden").join("Watering");
            fs::create_dir_all(&feature).unwrap();
            fs::write(feature.join("Watering - Tech Plan.md"), "text").unwrap();
            root
        }

        /// Makes a folder that has the right shape but holds no plan.
        fn without_plan(&self, name: &str) -> PathBuf {
            let root = self.0.join(name);
            fs::create_dir_all(root.join("Garden").join("Watering")).unwrap();
            root
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn nothing_is_chosen_on_a_first_start() {
        let temp = TempFolder::new();
        assert_eq!(remembered(&temp.settings()), Folder::NotChosen);
    }

    #[test]
    fn remembers_an_accepted_folder() {
        let temp = TempFolder::new();
        let plans = temp.with_plan("plans");
        assert_eq!(
            choose(&temp.settings(), Some(plans.clone())).unwrap(),
            Choice::Accepted(plans.clone())
        );
        assert_eq!(remembered(&temp.settings()), Folder::Ready(plans));
    }

    #[test]
    fn a_new_choice_replaces_the_remembered_folder() {
        let temp = TempFolder::new();
        let (first, second) = (temp.with_plan("first"), temp.with_plan("second"));
        choose(&temp.settings(), Some(first)).unwrap();
        choose(&temp.settings(), Some(second.clone())).unwrap();
        assert_eq!(remembered(&temp.settings()), Folder::Ready(second));
        // Nothing is left beside the settings file.
        let files = fs::read_dir(temp.settings().parent().unwrap()).unwrap();
        assert_eq!(files.count(), 1);
    }

    #[test]
    fn keeps_the_folder_under_its_own_key() {
        let temp = TempFolder::new();
        let plans = temp.with_plan("plans");
        choose(&temp.settings(), Some(plans.clone())).unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(temp.settings()).unwrap()).unwrap();
        assert_eq!(saved, serde_json::json!({ "plansFolder": plans }));
    }

    #[test]
    fn says_when_the_remembered_folder_is_gone() {
        let temp = TempFolder::new();
        let plans = temp.with_plan("plans");
        choose(&temp.settings(), Some(plans.clone())).unwrap();
        fs::rename(&plans, temp.0.join("renamed")).unwrap();
        assert_eq!(remembered(&temp.settings()), Folder::Missing(plans));
    }

    #[test]
    fn says_when_the_remembered_folder_lost_its_plans() {
        let temp = TempFolder::new();
        let plans = temp.with_plan("plans");
        choose(&temp.settings(), Some(plans.clone())).unwrap();
        fs::remove_dir_all(plans.join("Garden")).unwrap();
        assert_eq!(remembered(&temp.settings()), Folder::NoPlans(plans));
    }

    #[test]
    fn refuses_a_folder_without_plans() {
        let temp = TempFolder::new();
        let other = temp.without_plan("other");
        assert_eq!(
            choose(&temp.settings(), Some(other.clone())).unwrap(),
            Choice::Refused(other)
        );
        assert_eq!(remembered(&temp.settings()), Folder::NotChosen);
    }

    #[test]
    fn cancelling_saves_nothing() {
        let temp = TempFolder::new();
        assert_eq!(choose(&temp.settings(), None).unwrap(), Choice::Cancelled);
        assert!(!temp.settings().exists());
    }

    #[test]
    fn keeps_the_remembered_folder_unless_another_is_accepted() {
        let temp = TempFolder::new();
        let plans = temp.with_plan("plans");
        choose(&temp.settings(), Some(plans.clone())).unwrap();
        let before = fs::read(temp.settings()).unwrap();

        choose(&temp.settings(), Some(temp.without_plan("other"))).unwrap();
        choose(&temp.settings(), None).unwrap();
        choose(&temp.settings(), Some(temp.0.join("missing"))).unwrap_err();

        assert_eq!(fs::read(temp.settings()).unwrap(), before);
        assert_eq!(remembered(&temp.settings()), Folder::Ready(plans));
    }

    #[test]
    fn unreadable_settings_count_as_a_first_start() {
        let temp = TempFolder::new();
        let plans = temp.with_plan("plans");
        choose(&temp.settings(), Some(plans.clone())).unwrap();
        for text in ["not JSON", "{}", r#"{ "plansFolder": 3 }"#] {
            fs::write(temp.settings(), text).unwrap();
            assert_eq!(remembered(&temp.settings()), Folder::NotChosen);
        }
        // Choosing again puts it right.
        choose(&temp.settings(), Some(plans.clone())).unwrap();
        assert_eq!(remembered(&temp.settings()), Folder::Ready(plans));
    }

    #[test]
    fn fails_when_the_settings_cannot_be_saved() {
        let temp = TempFolder::new();
        // A file stands where the settings folder should go.
        fs::write(temp.0.join("config"), "text").unwrap();
        assert!(choose(&temp.settings(), Some(temp.with_plan("plans"))).is_err());
    }
}
