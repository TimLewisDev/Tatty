//! Finds the features in a plans folder, which is laid out as
//! `<project>/<feature>/<feature> - Tech Plan.md`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A folder inside a project folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureFolder {
    pub project: String,
    pub name: String,
    pub path: PathBuf,
    /// Whether it holds the feature's plan file.
    pub has_plan: bool,
}

/// Every feature folder under `root`, in no particular order.
///
/// Files are skipped, and so are names that start with a dot. Fails if `root`
/// or a project folder can't be read.
pub fn feature_folders(root: &Path) -> io::Result<Vec<FeatureFolder>> {
    let mut features = Vec::new();
    for (project, project_path) in visible_folders(root)? {
        for (name, path) in visible_folders(&project_path)? {
            let has_plan = path.join(format!("{name} - Tech Plan.md")).is_file();
            features.push(FeatureFolder {
                project: project.clone(),
                name,
                path,
                has_plan,
            });
        }
    }
    Ok(features)
}

/// The name and path of each folder directly inside `parent`.
fn visible_folders(parent: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if !name.starts_with('.') && path.is_dir() {
            folders.push((name, path));
        }
    }
    Ok(folders)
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
                "plan-reader-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(name);
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn folder(&self, path: &str) {
            fs::create_dir_all(self.0.join(path)).unwrap();
        }

        fn file(&self, path: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "text").unwrap();
        }

        /// What `feature_folders` finds, as sorted (project, name, has_plan).
        fn found(&self) -> Vec<(String, String, bool)> {
            let mut found: Vec<_> = feature_folders(&self.0)
                .unwrap()
                .into_iter()
                .map(|f| (f.project, f.name, f.has_plan))
                .collect();
            found.sort();
            found
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn feature(project: &str, name: &str, has_plan: bool) -> (String, String, bool) {
        (project.into(), name.into(), has_plan)
    }

    #[test]
    fn finds_the_features_of_every_project() {
        let root = TempFolder::new();
        root.file("Garden/Watering/Watering - Tech Plan.md");
        root.file("Garden/Seed list/Seed list - Tech Plan.md");
        root.file("Kitchen/Recipes/Recipes - Tech Plan.md");
        assert_eq!(
            root.found(),
            [
                feature("Garden", "Seed list", true),
                feature("Garden", "Watering", true),
                feature("Kitchen", "Recipes", true),
            ]
        );
    }

    #[test]
    fn gives_the_path_of_the_feature_folder() {
        let root = TempFolder::new();
        root.folder("Garden/Watering");
        let features = feature_folders(&root.0).unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(features[0].path, root.0.join("Garden").join("Watering"));
    }

    #[test]
    fn says_when_the_plan_file_is_missing() {
        let root = TempFolder::new();
        root.folder("Garden/Empty");
        root.file("Garden/Other name/Watering - Tech Plan.md");
        // A folder with the plan file's name is not a plan file.
        root.folder("Garden/Folder/Folder - Tech Plan.md");
        assert_eq!(
            root.found(),
            [
                feature("Garden", "Empty", false),
                feature("Garden", "Folder", false),
                feature("Garden", "Other name", false),
            ]
        );
    }

    #[test]
    fn skips_hidden_folders() {
        let root = TempFolder::new();
        root.folder(".git/hooks");
        root.folder("Garden/.drafts");
        root.folder("Garden/Watering");
        assert_eq!(root.found(), [feature("Garden", "Watering", false)]);
    }

    #[test]
    fn skips_files() {
        let root = TempFolder::new();
        root.file("README.md");
        root.file("Garden/notes.md");
        root.folder("Garden/Watering");
        assert_eq!(root.found(), [feature("Garden", "Watering", false)]);
    }

    #[test]
    fn looks_no_deeper_than_the_feature_folders() {
        let root = TempFolder::new();
        root.folder("Garden/Watering/Pictures");
        assert_eq!(root.found(), [feature("Garden", "Watering", false)]);
    }

    #[test]
    fn fails_when_the_root_does_not_exist() {
        let root = TempFolder::new();
        let error = feature_folders(&root.0.join("missing")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
