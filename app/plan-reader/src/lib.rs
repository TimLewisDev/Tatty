//! Finds the features in a plans folder, and reads each plan's status and each
//! feature's documents. The folder is laid out as
//! `<project>/<feature>/<feature> - Tech Plan.md`.

mod codes;
mod documents;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use codes::{Definition, Says};
pub use documents::{
    is_web_address, read_feature, Content, Document, FeatureDocuments, Inline, Item, Part, Row,
    Target,
};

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
            let has_plan = plan_file(&path, &name).is_file();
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

/// Where the plan of the feature `name` is, in that feature's folder.
fn plan_file(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name} - Tech Plan.md"))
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
    /// The date the feature shipped as written, YYYY-MM-DD.
    Shipped {
        date: Option<String>,
    },
    /// The date the feature was dropped as written, YYYY-MM-DD.
    Dropped {
        date: Option<String>,
    },
    Unknown,
}

impl Status {
    /// Reads the status from the text of a plan file. The first status line
    /// counts, and a part of it that can't be read is `None`.
    fn from_plan(text: &str) -> Self {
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
            Self::SignedOff { date: date(rest) }
        } else if let Some(rest) = status.strip_prefix("Shipped") {
            Self::Shipped { date: date(rest) }
        } else if let Some(rest) = status.strip_prefix("Dropped") {
            Self::Dropped { date: date(rest) }
        } else {
            Self::Unknown
        }
    }
}

/// A feature and how far its plan has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    pub name: String,
    pub status: Status,
}

/// A project and its features, of which there is at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub features: Vec<Feature>,
}

/// The projects under `root` that have features, by name.
///
/// In a project, drafts come first, then features with an unknown status, then
/// signed-off, shipped and dropped ones. Among those with the same status,
/// features with a number, such as 4 in "GDN-4 Watering", come first, by that
/// number, and then the others by name. Capitals make no difference to the order
/// of names. A plan that is missing or can't be read has an unknown status. Fails
/// when [`feature_folders`] does.
pub fn read_plans(root: &Path) -> io::Result<Vec<Project>> {
    let mut projects: BTreeMap<_, Vec<Feature>> = BTreeMap::new();
    for folder in feature_folders(root)? {
        let status = fs::read_to_string(plan_file(&folder.path, &folder.name))
            .map_or(Status::Unknown, |text| Status::from_plan(&text));
        projects
            .entry(name_order(&folder.project))
            .or_default()
            .push(Feature {
                name: folder.name,
                status,
            });
    }
    Ok(projects
        .into_iter()
        .map(|((_, name), mut features)| {
            features.sort_by_cached_key(|f| (status_order(&f.status), feature_order(&f.name)));
            Project { name, features }
        })
        .collect())
}

/// Sorts by name, ignoring capitals. The name itself settles a tie, so that two
/// names that differ only in capitals stay apart.
fn name_order(name: &str) -> (String, String) {
    (name.to_lowercase(), name.to_owned())
}

/// Sorts by number, with the names that have none last. The name settles a tie.
fn feature_order(name: &str) -> (bool, Option<u64>, (String, String)) {
    let number = feature_number(name);
    (number.is_none(), number, name_order(name))
}

/// The number in a name that starts like "GDN-4 ": two to five capital letters,
/// a hyphen, digits and a space.
fn feature_number(name: &str) -> Option<u64> {
    let (identifier, _) = name.split_once(' ')?;
    let (letters, digits) = identifier.split_once('-')?;
    let is_identifier = (2..=5).contains(&letters.len())
        && letters.bytes().all(|byte| byte.is_ascii_uppercase())
        && digits.bytes().all(|byte| byte.is_ascii_digit());
    if !is_identifier {
        return None;
    }
    digits.parse().ok()
}

fn status_order(status: &Status) -> u8 {
    match status {
        Status::Draft { .. } => 0,
        Status::Unknown => 1,
        Status::SignedOff { .. } => 2,
        Status::Shipped { .. } => 3,
        Status::Dropped { .. } => 4,
    }
}

/// The text after the stage label, up to the next separator.
fn stage(text: &str) -> Option<String> {
    let (_, after) = text.split_once("**Stage:**")?;
    let stage = after.split(" · ").next()?.trim();
    (!stage.is_empty()).then(|| stage.to_owned())
}

/// The word right after the status, if it is a date.
fn date(text: &str) -> Option<String> {
    let word = text.split_whitespace().next()?;
    is_date(word).then(|| word.to_owned())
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
    pub(crate) struct TempFolder(pub(crate) PathBuf);

    impl TempFolder {
        pub(crate) fn new() -> Self {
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

        pub(crate) fn folder(&self, path: &str) {
            fs::create_dir_all(self.0.join(path)).unwrap();
        }

        fn file(&self, path: &str) {
            self.write(path, b"text");
        }

        pub(crate) fn write(&self, path: &str, contents: &[u8]) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }

        /// Adds a feature whose plan has this status.
        fn plan(&self, project: &str, name: &str, status: &str) {
            self.write(
                &format!("{project}/{name}/{name} - Tech Plan.md"),
                format!("# {name}\n\n- **Status:** {status}\n").as_bytes(),
            );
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

    fn shipped(date: Option<&str>) -> Status {
        Status::Shipped {
            date: date.map(Into::into),
        }
    }

    fn dropped(date: Option<&str>) -> Status {
        Status::Dropped {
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
    fn reads_shipped_with_and_without_a_date() {
        assert_eq!(
            status("- **Status:** Shipped 2025-03-14"),
            shipped(Some("2025-03-14"))
        );
        assert_eq!(status("- **Status:** Shipped"), shipped(None));
        assert_eq!(status("- **Status:** Shipped in March"), shipped(None));
    }

    #[test]
    fn reads_dropped_with_and_without_a_date() {
        assert_eq!(
            status("- **Status:** Dropped 2025-03-14"),
            dropped(Some("2025-03-14"))
        );
        assert_eq!(status("- **Status:** Dropped"), dropped(None));
    }

    #[test]
    fn ignores_the_reason_a_feature_was_dropped() {
        assert_eq!(
            status("- **Status:** Dropped 2025-03-14 · **Reason:** Too much rain"),
            dropped(Some("2025-03-14"))
        );
        assert_eq!(
            status("- **Status:** Dropped · **Reason:** Too wet since 2025-04-02"),
            dropped(None)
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

    /// Every status in one of the skills' templates, dated 2025-03-14.
    fn template_statuses(file: &str) -> Vec<Status> {
        let template = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.claude/skills/tatty-common/templates")
            .join(file);
        fs::read_to_string(template)
            .unwrap()
            .lines()
            .filter(|line| line.starts_with("- **Status:**"))
            .map(|line| Status::from_plan(&line.replace("<YYYY-MM-DD>", "2025-03-14")))
            .collect()
    }

    /// Fails when the skills start to write a status that isn't understood here.
    #[test]
    fn reads_the_statuses_in_the_plan_template() {
        let statuses = template_statuses("tech-plan.md");
        assert!(
            matches!(
                statuses.as_slice(),
                [
                    Status::Draft { stage: Some(_) },
                    Status::Draft { stage: Some(waiting) },
                    Status::SignedOff { date: Some(date) },
                ] if waiting == "Second approval" && date == "2025-03-14"
            ),
            "{statuses:?}"
        );
    }

    /// Fails when the skills start to write a status that isn't understood here.
    #[test]
    fn reads_the_statuses_in_the_record_template() {
        assert_eq!(
            template_statuses("record.md"),
            [shipped(Some("2025-03-14")), dropped(Some("2025-03-14"))]
        );
    }

    /// The names in a project, in the order they are listed.
    fn names(project: &Project) -> Vec<&str> {
        project.features.iter().map(|f| f.name.as_str()).collect()
    }

    #[test]
    fn lists_the_projects_by_name_ignoring_capitals() {
        let root = TempFolder::new();
        root.plan("Kitchen", "Recipes", "Draft");
        root.plan("garden", "Watering", "Draft · **Stage:** Scope");
        root.plan("Attic", "Boxes", "Signed off 2025-03-14");
        let one = |project: &str, name: &str, status| Project {
            name: project.into(),
            features: vec![Feature {
                name: name.into(),
                status,
            }],
        };
        assert_eq!(
            read_plans(&root.0).unwrap(),
            [
                one("Attic", "Boxes", signed_off(Some("2025-03-14"))),
                one("garden", "Watering", draft(Some("Scope"))),
                one("Kitchen", "Recipes", draft(None)),
            ]
        );
    }

    #[test]
    fn leaves_out_a_project_with_no_features() {
        let root = TempFolder::new();
        root.folder("Attic");
        root.file("Cellar/notes.md");
        root.plan("Garden", "Watering", "Draft");
        let projects = read_plans(&root.0).unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "Garden");
    }

    #[test]
    fn lists_drafts_then_unknown_then_signed_off_plans() {
        let root = TempFolder::new();
        root.plan("Garden", "Bulbs", "Signed off 2025-03-14");
        root.plan("Garden", "apples", "Signed off 2025-04-02");
        root.plan("Garden", "Cherries", "Signed off");
        root.plan("Garden", "Edging", "Paused");
        root.plan("Garden", "digging", "Paused");
        root.folder("Garden/Fences");
        root.plan("Garden", "Hedges", "Draft · **Stage:** Scope");
        root.plan("Garden", "gates", "Draft · **Stage:** Tech plan");
        root.plan("Garden", "Ivy", "Draft");
        let projects = read_plans(&root.0).unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(
            names(&projects[0]),
            [
                "gates", "Hedges", "Ivy", "digging", "Edging", "Fences", "apples", "Bulbs",
                "Cherries",
            ]
        );
    }

    #[test]
    fn lists_shipped_and_dropped_features_last_and_each_status_by_number() {
        let root = TempFolder::new();
        for (word, status) in [
            ("dropped", "Dropped 2025-03-14"),
            ("shipped", "Shipped 2025-03-14"),
            ("signed", "Signed off 2025-03-14"),
            ("unknown", "Paused"),
            ("draft", "Draft"),
        ] {
            root.plan("Garden", &format!("Arbour {word}"), status);
            root.plan("Garden", &format!("GDN-10 {word}"), status);
            root.plan("Garden", &format!("GDN-9 {word}"), status);
        }
        let projects = read_plans(&root.0).unwrap();
        assert_eq!(
            names(&projects[0]),
            [
                "GDN-9 draft",
                "GDN-10 draft",
                "Arbour draft",
                "GDN-9 unknown",
                "GDN-10 unknown",
                "Arbour unknown",
                "GDN-9 signed",
                "GDN-10 signed",
                "Arbour signed",
                "GDN-9 shipped",
                "GDN-10 shipped",
                "Arbour shipped",
                "GDN-9 dropped",
                "GDN-10 dropped",
                "Arbour dropped",
            ]
        );
    }

    #[test]
    fn the_name_settles_equal_numbers() {
        let root = TempFolder::new();
        root.plan("Garden", "GDN-4 watering", "Draft");
        root.plan("Garden", "GDN-4 Bulbs", "Draft");
        let projects = read_plans(&root.0).unwrap();
        assert_eq!(names(&projects[0]), ["GDN-4 Bulbs", "GDN-4 watering"]);
    }

    #[test]
    fn only_a_whole_identifier_gives_a_number() {
        assert_eq!(feature_number("GD-4 Watering"), Some(4));
        assert_eq!(feature_number("GARDN-12 Watering"), Some(12));
        for name in [
            "Watering",
            "G-4 Watering",
            "GARDEN-4 Watering",
            "Gdn-4 Watering",
            "GDN-4",
            "GDN-4b Watering",
            "GDN-+4 Watering",
            "GDN- Watering",
            "GDN 4 Watering",
        ] {
            assert_eq!(feature_number(name), None, "{name}");
        }
    }

    #[test]
    fn a_plan_that_is_missing_or_unreadable_is_unknown() {
        let root = TempFolder::new();
        root.folder("Garden/Empty");
        root.folder("Garden/Folder/Folder - Tech Plan.md");
        // Not valid UTF-8.
        root.write("Garden/Garbled/Garbled - Tech Plan.md", b"\xff\xfe");
        let projects = read_plans(&root.0).unwrap();
        assert_eq!(names(&projects[0]), ["Empty", "Folder", "Garbled"]);
        assert!(projects[0]
            .features
            .iter()
            .all(|f| f.status == Status::Unknown));
    }
}
