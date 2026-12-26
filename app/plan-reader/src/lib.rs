//! Finds the features in a plans folder and reads each plan's status. The
//! folder is laid out as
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

/// How far a plan has come, as its status line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// The stage as written, such as "Requirements".
    Draft {
        stage: Option<String>,
    },
    /// The sign-off date as written, YYYY-MM-DD.
    SignedOff {
        date: Option<String>,
    },
    Unknown,
}

impl Status {
    /// Reads the status from the text of a plan file. The first status line
    /// counts, and a part of it that can't be read is `None`.
    pub fn from_plan(text: &str) -> Self {
        let Some(status) = text
            .lines()
            .find_map(|line| line.strip_prefix("- **Status:**"))
        else {
            return Self::Unknown;
        };
        let status = status.trim_start();
        if let Some(rest) = status.strip_prefix("Draft") {
            Self::Draft { stage: stage(rest) }
        } else if let Some(rest) = status.strip_prefix("Signed off") {
            let date = rest.split_whitespace().next().filter(|word| is_date(word));
            Self::SignedOff {
                date: date.map(str::to_owned),
            }
        } else {
            Self::Unknown
        }
    }
}

/// The text after the stage label, up to the next separator.
fn stage(text: &str) -> Option<String> {
    let (_, after) = text.split_once("**Stage:**")?;
    let stage = after.split(" · ").next()?.trim();
    (!stage.is_empty()).then(|| stage.to_owned())
}

/// Whether `word` has the form YYYY-MM-DD.
fn is_date(word: &str) -> bool {
    word.len() == 10
        && word.bytes().enumerate().all(|(i, byte)| match i {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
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

    fn draft(stage: Option<&str>) -> Status {
        Status::Draft {
            stage: stage.map(Into::into),
        }
    }

    fn signed_off(date: Option<&str>) -> Status {
        Status::SignedOff {
            date: date.map(Into::into),
        }
    }

    /// The status of a plan with this status line.
    fn status(line: &str) -> Status {
        Status::from_plan(&format!("# Watering\n\n{line}\n- **Owner:** Sam\n"))
    }

    #[test]
    fn reads_a_draft_with_its_stage() {
        assert_eq!(
            status("- **Status:** Draft (not started) · **Stage:** Tech plan · **Next:** Ask"),
            draft(Some("Tech plan"))
        );
        assert_eq!(
            status("- **Status:** Draft · **Stage:** Requirements"),
            draft(Some("Requirements"))
        );
    }

    #[test]
    fn reads_a_draft_without_a_stage() {
        assert_eq!(status("- **Status:** Draft"), draft(None));
        assert_eq!(
            status("- **Status:** Draft · **Stage:** · **Next:** Ask"),
            draft(None)
        );
    }

    #[test]
    fn reads_a_sign_off_with_its_date() {
        assert_eq!(
            status("- **Status:** Signed off 2025-03-14 · **Revision:** 1"),
            signed_off(Some("2025-03-14"))
        );
    }

    #[test]
    fn reads_a_sign_off_without_a_date() {
        assert_eq!(status("- **Status:** Signed off"), signed_off(None));
        assert_eq!(
            status("- **Status:** Signed off in March"),
            signed_off(None)
        );
        assert_eq!(
            status("- **Status:** Signed off · last amended 2025-04-02"),
            signed_off(None)
        );
    }

    #[test]
    fn keeps_the_sign_off_date_of_an_amended_plan() {
        assert_eq!(
            status(
                "- **Status:** Signed off 2025-03-14 · last amended 2025-04-02 · **Revision:** 2"
            ),
            signed_off(Some("2025-03-14"))
        );
    }

    #[test]
    fn an_unknown_word_or_no_status_line_is_unknown() {
        assert_eq!(status("- **Status:** Paused"), Status::Unknown);
        assert_eq!(status("- **Status:**"), Status::Unknown);
        assert_eq!(status("Status: Draft"), Status::Unknown);
        assert_eq!(Status::from_plan(""), Status::Unknown);
    }

    #[test]
    fn only_the_first_status_line_counts() {
        assert_eq!(
            status("- **Status:** Paused\n- **Status:** Draft"),
            Status::Unknown
        );
    }

    #[test]
    fn reads_windows_line_endings() {
        assert_eq!(
            Status::from_plan("# Watering\r\n- **Status:** Draft · **Stage:** Scope\r\n"),
            draft(Some("Scope"))
        );
        assert_eq!(
            Status::from_plan("# Watering\r\n- **Status:** Signed off 2025-03-14\r\n"),
            signed_off(Some("2025-03-14"))
        );
    }

    /// Fails when the skills start to write a status that isn't understood here.
    #[test]
    fn reads_the_statuses_in_the_plan_template() {
        let template = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.claude/skills/tatty-common/templates/tech-plan.md");
        let template = fs::read_to_string(template).unwrap();
        let statuses: Vec<_> = template
            .lines()
            .filter(|line| line.starts_with("- **Status:**"))
            .map(|line| Status::from_plan(&line.replace("<YYYY-MM-DD>", "2025-03-14")))
            .collect();
        assert!(
            matches!(
                statuses.as_slice(),
                [Status::Draft { stage: Some(_) }, Status::SignedOff { date: Some(date) }]
                    if date == "2025-03-14"
            ),
            "{statuses:?}"
        );
    }
}
