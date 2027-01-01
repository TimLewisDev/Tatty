//! Finds the features in a plans folder, and reads each plan's status, how the
//! features relate, and each feature's documents. The folder is laid out as
//! `<project>/<feature>/<feature> - Tech Plan.md`.
//!
//! Also reads how a feature is split into units, and what the description of a pull
//! request says about them, and works out where each unit stands. It makes no request
//! itself.

mod breakdown;
mod claude;
mod codes;
mod documents;
mod progress;
mod pull_requests;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use breakdown::{code_repositories, Breakdown, PlannedUnit};
pub use claude::ClaudeProject;
pub use codes::{Definition, Says};
pub use documents::{
    is_web_address, read_feature, Content, Document, FeatureDocuments, Inline, Item, Part, Row,
    Target,
};
pub use progress::{FeatureProgress, Progress, Unit, UnitState, Wait};
pub use pull_requests::{
    read_description, Checks, Claim, Conflict, Description, PullRequest, PullRequests, PullState,
    RepositoryPulls,
};

/// The folder of a project that holds its design documents. A feature can have the
/// same name, and then it has a plan.
const DESIGNS: &str = "Design";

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
/// Files are skipped, and so are names that start with a dot and a project's folder
/// with design documents. Fails if `root` or a project folder can't be read.
pub fn feature_folders(root: &Path) -> io::Result<Vec<FeatureFolder>> {
    let mut features = Vec::new();
    for (project, project_path) in visible_folders(root)? {
        for (name, path) in visible_folders(&project_path)? {
            let has_plan = plan_file(&path, &name).is_file();
            if name == DESIGNS && !has_plan {
                continue;
            }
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
    /// What the skills call it: its identifier, or "project/feature" without one.
    pub called: String,
    pub status: Status,
    pub links: Vec<Link>,
    /// How far its build is. Only a signed-off feature has any.
    pub progress: Option<Progress>,
    /// The GitHub login of its owner, as written.
    pub owner: Option<String>,
    /// The Claude Project that it belongs to. Only a draft or a signed-off feature has one.
    pub claude: Option<ClaudeProject>,
    /// Whether a version of the plan waits for its second approval.
    pub waits_for_approval: bool,
}

/// How a feature relates to another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub kind: LinkKind,
    /// The other feature's name, or only its identifier if it isn't there.
    pub feature: String,
    pub other: Other,
}

/// What a link says. Links are listed in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkKind {
    /// This feature needs the other one.
    Needs,
    /// Both change the same files, and this one waits.
    After,
    /// Both change the same files, and the other one waits.
    Before,
    /// Both change the same files, and both go ahead.
    Beside,
    /// Both change the same files, and nobody has decided yet.
    Undecided,
}

/// What has become of the other feature. A shipped one has no links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    Unfinished,
    Dropped,
    Missing,
}

/// A row of a plan's table of other features.
struct LinkRow {
    /// The other feature's identifier.
    other: String,
    /// Never `Before`, which only the other feature's plan can lead to.
    kind: LinkKind,
    files: Vec<String>,
}

/// A feature as its files say, before anything is worked out.
struct Plan {
    project: String,
    name: String,
    /// Whether its plan file is there.
    has_file: bool,
    /// The plan, if it can be read.
    text: Option<String>,
    status: Status,
    rows: Vec<LinkRow>,
    /// `None` if there is no such file, and otherwise why it can't be read.
    breakdown: Option<Result<Breakdown, String>>,
}

impl Plan {
    fn read(folder: FeatureFolder) -> Self {
        let text = fs::read_to_string(plan_file(&folder.path, &folder.name)).ok();
        Self {
            status: text.as_deref().map_or(Status::Unknown, Status::from_plan),
            rows: text.as_deref().map_or_else(Vec::new, link_rows),
            breakdown: breakdown::read(&folder),
            project: folder.project,
            name: folder.name,
            has_file: folder.has_plan,
            text,
        }
    }

    fn called(&self) -> String {
        match identifier(&self.name) {
            Some(identifier) => identifier.to_owned(),
            None => format!("{}/{}", self.project, self.name),
        }
    }

    /// The text of a line in the plan's header.
    fn header(&self, name: &str) -> Option<&str> {
        header_field(self.text.as_deref()?, name)
    }

    fn owner(&self) -> Option<String> {
        let login = self.header("Owner")?.split_whitespace().next()?;
        Some(login.to_owned())
    }

    /// The Claude Project that the plan names, while the feature is unfinished.
    fn claude(&self) -> Option<ClaudeProject> {
        if !matches!(self.status, Status::Draft { .. } | Status::SignedOff { .. }) {
            return None;
        }
        claude::project(self.header("Claude Project")?)
    }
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
///
/// Drafts and signed-off features have links to the features they need or clash
/// with, also in other projects. A clash that only one of the two plans names is a
/// link of both. There are no links to shipped features, and to a dropped one only
/// if it is needed. A row that can't be read is passed over. A wait is left out under
/// both features once it is over, as far as `pulls` tells that.
///
/// A signed-off feature has its progress, as far as `pulls` tells it. It and a draft have
/// the Claude Project that the plan names.
pub fn read_plans(root: &Path, pulls: &PullRequests) -> io::Result<Vec<Project>> {
    let mut projects: BTreeMap<_, Vec<Plan>> = BTreeMap::new();
    for folder in feature_folders(root)? {
        projects
            .entry(name_order(&folder.project))
            .or_default()
            .push(Plan::read(folder));
    }
    for plans in projects.values_mut() {
        plans.sort_by_cached_key(|p| (status_order(&p.status), feature_order(&p.name)));
    }
    let all: Vec<&Plan> = projects.values().flatten().collect();
    Ok(projects
        .iter()
        .map(|((_, name), plans)| Project {
            name: name.clone(),
            features: plans
                .iter()
                .map(|plan| Feature {
                    name: plan.name.clone(),
                    called: plan.called(),
                    status: plan.status.clone(),
                    links: links(plan, &all, pulls),
                    progress: progress::progress(plan, &all, pulls),
                    owner: plan.owner(),
                    claude: plan.claude(),
                    waits_for_approval: plan
                        .header("Waiting for approval")
                        .is_some_and(|line| !line.is_empty()),
                })
                .collect(),
        })
        .collect())
}

/// The text of the first line for this field in the header of a plan file. Below the
/// header, such a line can be an example.
fn header_field<'a>(plan: &'a str, name: &str) -> Option<&'a str> {
    plan.lines()
        .take_while(|line| !line.starts_with("## "))
        .find_map(|line| {
            let line = line.strip_prefix("- **")?.strip_prefix(name)?;
            line.strip_prefix(":**")
        })
        .map(trim)
}

/// The rows under "Other Features" in the text of a plan file. Any line there that
/// isn't such a row is passed over.
fn link_rows(text: &str) -> Vec<LinkRow> {
    text.lines()
        .skip_while(|line| line.trim_end() != "## Other Features")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter_map(link_row)
        .collect()
}

fn link_row(line: &str) -> Option<LinkRow> {
    let mut cells = line.trim().strip_prefix('|')?.splitn(3, '|').map(str::trim);
    let other = cells.next().filter(|cell| is_identifier(cell))?;
    let kind = match cells.next()? {
        "needs" => LinkKind::Needs,
        "after" => LinkKind::After,
        "beside" => LinkKind::Beside,
        "undecided" => LinkKind::Undecided,
        _ => return None,
    };
    // Every second piece is between backticks.
    let files = cells.next().unwrap_or("").split('`').skip(1).step_by(2);
    Some(LinkRow {
        other: other.to_owned(),
        kind,
        files: files.map(str::to_owned).collect(),
    })
}

/// The links of one feature, from its own rows and from those that name it. A wait that
/// is over has none.
fn links(plan: &Plan, all: &[&Plan], pulls: &PullRequests) -> Vec<Link> {
    if !matches!(plan.status, Status::Draft { .. } | Status::SignedOff { .. }) {
        return Vec::new();
    }
    let mut links = Vec::new();
    for row in &plan.rows {
        match all.iter().find(|other| row.names(other)) {
            Some(other) if row.is_settled(plan, other) => {}
            Some(other) => {
                let link = link(row.kind, other);
                // One that was dropped is still needed.
                let can_end = |link: &Link| link.other == Other::Unfinished;
                links.extend(link.filter(|link| !(can_end(link) && row.is_over(plan, all, pulls))));
            }
            // Whoever isn't there can't clash, but can still be waited for.
            None if matches!(row.kind, LinkKind::Needs | LinkKind::After) => links.push(Link {
                kind: row.kind,
                feature: row.other.clone(),
                other: Other::Missing,
            }),
            None => {}
        }
    }
    for other in all {
        for row in other.rows.iter().filter(|row| row.names(plan)) {
            let kind = match row.kind {
                LinkKind::Needs => continue,
                LinkKind::After => LinkKind::Before,
                kind => kind,
            };
            if !row.is_settled(other, plan) && !row.is_over(other, all, pulls) {
                links.extend(link(kind, other));
            }
        }
    }
    links.sort_by_cached_key(|link| (link.kind, feature_order(&link.feature)));
    links.dedup();
    links
}

/// The link to a feature that is there, unless its status leaves nothing to say.
fn link(kind: LinkKind, other: &Plan) -> Option<Link> {
    let state = match other.status {
        Status::Shipped { .. } => return None,
        Status::Dropped { .. } if kind == LinkKind::Needs => Other::Dropped,
        Status::Dropped { .. } => return None,
        _ => Other::Unfinished,
    };
    Some(Link {
        kind,
        feature: other.name.clone(),
        other: state,
    })
}

impl LinkRow {
    fn names(&self, plan: &Plan) -> bool {
        identifier(&plan.name) == Some(self.other.as_str())
    }

    /// Whether this is a row of `plan` about a wait, and that is over.
    fn is_over(&self, plan: &Plan, all: &[&Plan], pulls: &PullRequests) -> bool {
        matches!(self.kind, LinkKind::Needs | LinkKind::After)
            && progress::no_longer_waits(plan, &self.other, all, pulls)
    }

    /// Whether this is an undecided row of `plan` about `other`, and the two plans
    /// have decided about all its files since. A row without files stays undecided.
    fn is_settled(&self, plan: &Plan, other: &Plan) -> bool {
        let decided = |file: &String| {
            let here = plan.rows.iter().filter(|row| row.names(other));
            let there = other.rows.iter().filter(|row| row.names(plan));
            here.chain(there).any(|row| {
                matches!(row.kind, LinkKind::After | LinkKind::Beside) && row.files.contains(file)
            })
        };
        self.kind == LinkKind::Undecided && !self.files.is_empty() && self.files.iter().all(decided)
    }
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

/// The number in a name that starts with an identifier.
fn feature_number(name: &str) -> Option<u64> {
    let (_, digits) = identifier(name)?.split_once('-')?;
    digits.parse().ok()
}

/// The identifier in a name that starts with one and a space, like "GDN-4 ".
fn identifier(name: &str) -> Option<&str> {
    let (word, _) = name.split_once(' ')?;
    is_identifier(word).then_some(word)
}

/// Whether `word` is two to five capital letters, a hyphen and digits.
fn is_identifier(word: &str) -> bool {
    word.split_once('-').is_some_and(|(letters, digits)| {
        (2..=5).contains(&letters.len())
            && letters.bytes().all(|byte| byte.is_ascii_uppercase())
            && !digits.is_empty()
            && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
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

/// Without the spaces and tabs around it. The skills' scripts leave any other kind
/// of space, so it stays here too.
fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t'])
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

        /// Adds a feature to "Garden" whose plan has this status and these rows.
        fn linked(&self, name: &str, status: &str, rows: &[&str]) {
            let table = [
                &["| Feature | Link | Files or reason |", "|---|---|---|"],
                rows,
            ]
            .concat();
            let status = format!("{status}\n\n## Other Features\n{}", table.join("\n"));
            self.plan("Garden", name, &status);
        }

        /// The links of the feature `name`.
        fn links(&self, name: &str) -> Vec<Link> {
            let projects = read_plans(&self.0, &PullRequests::new()).unwrap();
            let mut features = projects.into_iter().flat_map(|p| p.features);
            features.find(|f| f.name == name).unwrap().links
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
    fn skips_the_design_documents() {
        let root = TempFolder::new();
        root.file("Garden/Design/Vision.md");
        root.folder("Garden/Designs");
        root.file("Kitchen/Design/Design - Tech Plan.md");
        root.file("Shed/Design/Vision.md");
        assert_eq!(
            root.found(),
            [
                feature("Garden", "Designs", false),
                feature("Kitchen", "Design", true),
            ]
        );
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

    /// The path of one of the skills' templates.
    pub(crate) fn template(file: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.claude/skills/tatty-common/templates")
            .join(file)
    }

    /// Every status in one of the skills' templates, dated 2025-03-14.
    fn template_statuses(file: &str) -> Vec<Status> {
        fs::read_to_string(template(file))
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
                called: format!("{project}/{name}"),
                progress: matches!(status, Status::SignedOff { .. }).then_some(Progress::NotSplit),
                status,
                links: Vec::new(),
                owner: None,
                claude: None,
                waits_for_approval: false,
            }],
        };
        assert_eq!(
            read_plans(&root.0, &PullRequests::new()).unwrap(),
            [
                one("Attic", "Boxes", signed_off(Some("2025-03-14"))),
                one("garden", "Watering", draft(Some("Scope"))),
                one("Kitchen", "Recipes", draft(None)),
            ]
        );
    }

    #[test]
    fn says_what_a_feature_is_called_whose_it_is_and_whether_it_waits() {
        let root = TempFolder::new();
        let waits =
            "- **Waiting for approval:** [#7](https://example.com) · revision 2 · holds WU3";
        root.plan(
            "Garden",
            "GDN-1 Beds",
            &format!("Draft\n- **Owner:** Sam (before: robin until 2025-03-02)\n{waits}"),
        );
        root.plan("Garden", "GDN-2 Seeds", "Draft\n- **Owner:**\t sam");
        // Below the header, the lines are examples.
        root.plan(
            "Garden",
            "Watering",
            &format!("Draft\n- **Owner:**\n\n## Notes\n- **Owner:** sam\n{waits}"),
        );
        let garden = read_plans(&root.0, &PullRequests::new()).unwrap().remove(0);
        let found: Vec<_> = garden
            .features
            .iter()
            .map(|f| (f.called.as_str(), f.owner.as_deref(), f.waits_for_approval))
            .collect();
        assert_eq!(
            found,
            [
                ("GDN-1", Some("Sam"), true),
                ("GDN-2", Some("sam"), false),
                ("Garden/Watering", None, false),
            ]
        );
    }

    #[test]
    fn leaves_out_a_project_with_no_features() {
        let root = TempFolder::new();
        root.folder("Attic");
        root.file("Cellar/notes.md");
        root.plan("Garden", "Watering", "Draft");
        let projects = read_plans(&root.0, &PullRequests::new()).unwrap();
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
        let projects = read_plans(&root.0, &PullRequests::new()).unwrap();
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
        let projects = read_plans(&root.0, &PullRequests::new()).unwrap();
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
        let projects = read_plans(&root.0, &PullRequests::new()).unwrap();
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
        let projects = read_plans(&root.0, &PullRequests::new()).unwrap();
        assert_eq!(names(&projects[0]), ["Empty", "Folder", "Garbled"]);
        assert!(projects[0]
            .features
            .iter()
            .all(|f| f.status == Status::Unknown));
    }

    /// A link to a feature that is unfinished.
    fn to(kind: LinkKind, feature: &str) -> Link {
        Link {
            kind,
            feature: feature.into(),
            other: Other::Unfinished,
        }
    }

    #[test]
    fn reads_each_kind_of_link_in_order() {
        let root = TempFolder::new();
        for name in ["GDN-2 Pond", "GDN-3 Beds", "GDN-4 Paths", "GDN-10 Shed"] {
            root.linked(name, "Draft", &[]);
        }
        root.linked(
            "GDN-5 Watering",
            "Signed off 2025-03-14",
            &[
                "| GDN-4 | undecided | `map.txt` · asked: GDN-4 goes after this one |",
                "| GDN-3 | beside | `map.txt` |",
                "| GDN-2 | after | `map.txt`, `tap.txt` |",
                "| GDN-10 | needs | a place for the hose |",
                "| GDN-2 | needs | water |",
            ],
        );
        assert_eq!(
            root.links("GDN-5 Watering"),
            [
                to(LinkKind::Needs, "GDN-2 Pond"),
                to(LinkKind::Needs, "GDN-10 Shed"),
                to(LinkKind::After, "GDN-2 Pond"),
                to(LinkKind::Beside, "GDN-3 Beds"),
                to(LinkKind::Undecided, "GDN-4 Paths"),
            ]
        );
    }

    #[test]
    fn shows_a_clash_from_the_other_side_too() {
        let root = TempFolder::new();
        for name in ["GDN-2 Pond", "GDN-3 Beds", "GDN-4 Paths", "GDN-6 Shed"] {
            root.linked(name, "Draft", &[]);
        }
        root.linked(
            "GDN-5 Watering",
            "Draft",
            &[
                "| GDN-2 | after | `map.txt` |",
                "| GDN-3 | beside | `map.txt` |",
                "| GDN-4 | undecided | `map.txt` |",
                "| GDN-6 | needs | a place for the hose |",
            ],
        );
        let watering = |kind| [to(kind, "GDN-5 Watering")];
        assert_eq!(root.links("GDN-2 Pond"), watering(LinkKind::Before));
        assert_eq!(root.links("GDN-3 Beds"), watering(LinkKind::Beside));
        assert_eq!(root.links("GDN-4 Paths"), watering(LinkKind::Undecided));
        assert_eq!(root.links("GDN-6 Shed"), []);
    }

    #[test]
    fn links_features_of_different_projects() {
        let root = TempFolder::new();
        root.plan("Kitchen", "KIT-1 Herbs", "Draft");
        root.linked("GDN-1 Beds", "Draft", &["| KIT-1 | after | `map.txt` |"]);
        assert_eq!(
            root.links("KIT-1 Herbs"),
            [to(LinkKind::Before, "GDN-1 Beds")]
        );
        assert_eq!(
            root.links("GDN-1 Beds"),
            [to(LinkKind::After, "KIT-1 Herbs")]
        );
    }

    #[test]
    fn says_the_same_link_once() {
        let root = TempFolder::new();
        root.linked(
            "GDN-1 Beds",
            "Draft",
            &[
                "| GDN-2 | beside | `map.txt` |",
                "| GDN-2 | beside | `tap.txt` |",
            ],
        );
        root.linked("GDN-2 Pond", "Draft", &["| GDN-1 | beside | `map.txt` |"]);
        assert_eq!(
            root.links("GDN-1 Beds"),
            [to(LinkKind::Beside, "GDN-2 Pond")]
        );
        assert_eq!(
            root.links("GDN-2 Pond"),
            [to(LinkKind::Beside, "GDN-1 Beds")]
        );
    }

    #[test]
    fn an_answer_for_all_files_wins_over_an_undecided_row() {
        let root = TempFolder::new();
        root.linked(
            "GDN-1 Beds",
            "Draft",
            &[
                "| GDN-2 | undecided | `map.txt`, `tap.txt` |",
                "| GDN-2 | beside | `map.txt` |",
            ],
        );
        root.linked("GDN-2 Pond", "Draft", &["| GDN-1 | after | `tap.txt` |"]);
        assert_eq!(
            root.links("GDN-1 Beds"),
            [
                to(LinkKind::Before, "GDN-2 Pond"),
                to(LinkKind::Beside, "GDN-2 Pond"),
            ]
        );
        assert_eq!(
            root.links("GDN-2 Pond"),
            [
                to(LinkKind::After, "GDN-1 Beds"),
                to(LinkKind::Beside, "GDN-1 Beds"),
            ]
        );
    }

    #[test]
    fn a_row_stays_undecided_until_all_its_files_are_answered() {
        let root = TempFolder::new();
        root.linked(
            "GDN-1 Beds",
            "Draft",
            &[
                "| GDN-2 | undecided | `map.txt`, `tap.txt` |",
                "| GDN-2 | needs | `tap.txt` |",
                "| GDN-3 | after | `tap.txt` |",
                "| GDN-3 | undecided | no file is named |",
            ],
        );
        root.linked("GDN-2 Pond", "Draft", &["| GDN-1 | after | `map.txt` |"]);
        root.linked("GDN-3 Shed", "Draft", &[]);
        assert_eq!(
            root.links("GDN-2 Pond"),
            [
                to(LinkKind::After, "GDN-1 Beds"),
                to(LinkKind::Undecided, "GDN-1 Beds"),
            ]
        );
        assert_eq!(
            root.links("GDN-3 Shed"),
            [
                to(LinkKind::Before, "GDN-1 Beds"),
                to(LinkKind::Undecided, "GDN-1 Beds"),
            ]
        );
    }

    /// One row of each kind about the feature with this identifier.
    fn rows_about(identifier: &str) -> [String; 4] {
        ["needs", "after", "beside", "undecided"]
            .map(|word| format!("| {identifier} | {word} | `{word}.txt` |"))
    }

    #[test]
    fn leaves_out_links_to_a_shipped_feature() {
        let root = TempFolder::new();
        let about_pond = rows_about("GDN-2");
        root.linked("GDN-1 Beds", "Draft", &about_pond.each_ref().map(|r| &**r));
        root.linked(
            "GDN-2 Pond",
            "Shipped 2025-03-14",
            &["| GDN-1 | after | `map.txt` |"],
        );
        assert_eq!(root.links("GDN-1 Beds"), []);
        assert_eq!(root.links("GDN-2 Pond"), []);
    }

    #[test]
    fn keeps_only_a_need_for_a_dropped_feature() {
        let root = TempFolder::new();
        let about_pond = rows_about("GDN-2");
        root.linked("GDN-1 Beds", "Draft", &about_pond.each_ref().map(|r| &**r));
        root.linked(
            "GDN-2 Pond",
            "Dropped 2025-03-14",
            &["| GDN-1 | after | `map.txt` |"],
        );
        assert_eq!(
            root.links("GDN-1 Beds"),
            [Link {
                kind: LinkKind::Needs,
                feature: "GDN-2 Pond".into(),
                other: Other::Dropped,
            }]
        );
        assert_eq!(root.links("GDN-2 Pond"), []);
    }

    #[test]
    fn names_a_missing_feature_that_is_waited_for() {
        let root = TempFolder::new();
        let about_pond = rows_about("GDN-2");
        root.linked("GDN-1 Beds", "Draft", &about_pond.each_ref().map(|r| &**r));
        // It starts with other digits, so it is another feature.
        root.linked("GDN-20 Fence", "Draft", &[]);
        let missing = |kind| Link {
            kind,
            feature: "GDN-2".into(),
            other: Other::Missing,
        };
        assert_eq!(
            root.links("GDN-1 Beds"),
            [missing(LinkKind::Needs), missing(LinkKind::After)]
        );
    }

    #[test]
    fn a_feature_with_an_unknown_status_counts_as_unfinished() {
        let root = TempFolder::new();
        root.linked("GDN-1 Beds", "Draft", &["| GDN-2 | needs | water |"]);
        root.linked("GDN-2 Pond", "Paused", &["| GDN-1 | after | `map.txt` |"]);
        assert_eq!(
            root.links("GDN-1 Beds"),
            [
                to(LinkKind::Needs, "GDN-2 Pond"),
                to(LinkKind::Before, "GDN-2 Pond"),
            ]
        );
        assert_eq!(root.links("GDN-2 Pond"), []);
    }

    #[test]
    fn a_table_that_cannot_be_read_hides_no_feature() {
        let root = TempFolder::new();
        root.linked("GDN-2 Pond", "Draft", &[]);
        root.linked(
            "GDN-1 Beds",
            "Draft",
            &[
                "| GDN-2 | maybe | `map.txt` |",
                "| the pond | needs | water |",
                "| GDN- | needs | water |",
                "| GDN-2",
                "GDN-2 | needs | water |",
                "|",
                "",
                "## Constraints",
                "| GDN-2 | needs | water |",
            ],
        );
        let projects = read_plans(&root.0, &PullRequests::new()).unwrap();
        assert_eq!(names(&projects[0]), ["GDN-1 Beds", "GDN-2 Pond"]);
        assert!(projects[0].features.iter().all(|f| f.links.is_empty()));
    }

    #[test]
    fn reads_links_with_windows_line_endings() {
        let rows = link_rows(
            "# Beds\r\n\r\n## Other Features\r\n| GDN-2 | after | `map.txt` |\r\n\r\n## Scope\r\n",
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].other, "GDN-2");
        assert_eq!(rows[0].kind, LinkKind::After);
        assert_eq!(rows[0].files, ["map.txt"]);
    }

    /// Fails when the skills start to write a row that isn't understood here.
    #[test]
    fn reads_the_links_in_the_plan_template() {
        let rows = link_rows(&fs::read_to_string(template("tech-plan.md")).unwrap());
        let kinds: Vec<_> = rows.iter().map(|row| row.kind).collect();
        assert_eq!(
            kinds,
            [
                LinkKind::Needs,
                LinkKind::After,
                LinkKind::Beside,
                LinkKind::Undecided,
            ]
        );
        let files: Vec<_> = rows.iter().map(|row| row.files.len()).collect();
        assert_eq!(files, [0, 2, 1, 1]);
    }
}
