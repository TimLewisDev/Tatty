//! Works out how far each unit of a feature is, and what it still waits for. The
//! skills' script `units.sh` owns the rules, and the cases in
//! `tools/fixtures/units` test that both come to the same states.

use crate::breakdown::repository_in_record;
use crate::{
    header_field, identifier, trim, Breakdown, Checks, Conflict, LinkKind, Plan, PlannedUnit,
    PullRequest, PullRequests, PullState, RepositoryPulls, Status,
};

/// How far a signed-off feature is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// It has no breakdown yet.
    NotSplit,
    /// Its breakdown can't be read, for this reason.
    Unreadable(String),
    /// The pull requests of its repository have never been read.
    Unknown {
        /// As in [`FeatureProgress`].
        repository: String,
    },
    Known(FeatureProgress),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureProgress {
    /// Where it is built, as "owner/name" in small letters.
    pub repository: String,
    /// In the order of the breakdown. There is at least one.
    pub units: Vec<Unit>,
    /// Whether the build has been approved.
    pub go_ahead: bool,
    /// The address of a change to the plan that waits for its approval.
    pub approval: Option<String>,
    /// When the pull requests were got, in seconds since 1970.
    pub got: u64,
    /// Whether the last try to get them went well. `false` before the first one.
    pub current: bool,
}

impl FeatureProgress {
    /// How many units are merged.
    pub fn merged(&self) -> usize {
        self.count(UnitState::Merged)
    }

    /// How many units can start now.
    pub fn ready(&self) -> usize {
        self.count(UnitState::Ready)
    }

    /// How many units wait for the person to merge them. One that needs a fix, or that
    /// merges by itself, doesn't.
    pub fn waiting_for_you(&self) -> usize {
        self.count(UnitState::WaitsForYou)
    }

    fn count(&self, state: UnitState) -> usize {
        self.units.iter().filter(|unit| unit.state == state).count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub id: String,
    pub name: String,
    pub state: UnitState,
    /// What it still waits for. A unit that is already being built can have some too,
    /// and a merged one has none.
    pub waits: Vec<Wait>,
    /// The page of its pull request.
    pub address: Option<String>,
    /// The page of the thread that builds it.
    pub thread: Option<String>,
    /// Only while its pull request is open.
    pub checks: Option<Checks>,
    /// Only while its pull request is open and no draft.
    pub conflict: Option<Conflict>,
    /// The boxes for the person that aren't ticked in its pull request.
    pub left: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitState {
    Waiting,
    Ready,
    Building,
    /// Being built from an older revision of the plan than it needs.
    OutOfDate,
    /// Finished, but a check failed or it conflicts with its base branch.
    NeedsFix,
    WaitsForYou,
    /// GitHub merges it once its checks pass.
    MergesByItself,
    Merged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wait {
    /// A unit of the same feature.
    Unit(String),
    /// Another feature, or one unit of it.
    Feature {
        /// Only its identifier if it isn't there, or if several have that.
        name: String,
        unit: Option<String>,
    },
    GoAhead,
    /// The address of a change to the plan that holds the unit.
    Approval(String),
}

/// How far `plan` is, if it is signed off. `all` holds every feature.
pub(crate) fn progress(plan: &Plan, all: &[&Plan], pulls: &PullRequests) -> Option<Progress> {
    if !matches!(plan.status, Status::SignedOff { .. }) {
        return None;
    }
    let breakdown = match &plan.breakdown {
        None => return Some(Progress::NotSplit),
        Some(Err(reason)) => return Some(Progress::Unreadable(reason.clone())),
        Some(Ok(breakdown)) => breakdown,
    };
    let name = breakdown.repository.to_ascii_lowercase();
    let Some(repository) = pulls.get(&name) else {
        return Some(Progress::Unknown { repository: name });
    };
    let approval = plan.text.as_deref().and_then(Approval::from_plan);
    let units = breakdown.units.iter().map(|planned| {
        let pull = stands_for(plan, &planned.id, repository);
        let waits = match pull {
            Some((pull, _)) if pull.state == PullState::Merged => Vec::new(),
            _ => waits(planned, plan, breakdown, repository, &approval, all, pulls),
        };
        unit(planned, pull, waits)
    });
    Some(Progress::Known(FeatureProgress {
        repository: name,
        units: units.collect(),
        go_ahead: breakdown.go_ahead,
        approval: approval.map(|approval| approval.address),
        got: repository.got,
        current: repository.current,
    }))
}

fn pulls_of<'a>(repository: &str, pulls: &'a PullRequests) -> Option<&'a RepositoryPulls> {
    pulls.get(&repository.to_ascii_lowercase())
}

/// A unit from its pull request, with the revision that names, and its waits.
fn unit(planned: &PlannedUnit, pull: Option<(&PullRequest, u32)>, waits: Vec<Wait>) -> Unit {
    let held = waits.iter().any(|wait| matches!(wait, Wait::Approval(_)));
    let state = match pull {
        Some((pull, _)) if pull.state == PullState::Merged => UnitState::Merged,
        _ if held => UnitState::Waiting,
        Some((_, revision)) if revision < planned.needs_revision => UnitState::OutOfDate,
        Some((pull, _)) if pull.draft => UnitState::Building,
        Some((pull, _)) => finished(pull),
        None if waits.is_empty() => UnitState::Ready,
        None => UnitState::Waiting,
    };
    let pull = pull.map(|(pull, _)| pull);
    let open = pull.filter(|pull| pull.state == PullState::Open);
    Unit {
        id: planned.id.clone(),
        name: planned.name.clone(),
        state,
        waits,
        address: pull.map(|pull| pull.address.clone()),
        thread: pull.and_then(|pull| pull.thread.clone()),
        checks: open.map(|pull| pull.checks.clone()),
        conflict: open.filter(|pull| !pull.draft).map(|pull| pull.conflict),
        left: pull.map_or_else(Vec::new, |pull| pull.left.clone()),
    }
}

/// The state of a unit whose pull request is open and no draft.
fn finished(pull: &PullRequest) -> UnitState {
    if matches!(pull.checks, Checks::Failed(_)) || pull.conflict == Conflict::Yes {
        UnitState::NeedsFix
    } else if pull.merges_by_itself {
        UnitState::MergesByItself
    } else {
        UnitState::WaitsForYou
    }
}

/// The pull request that stands for a unit of `plan`, with the revision it names. A
/// merged one comes before an open one, and then the lower number.
fn stands_for<'a>(
    plan: &Plan,
    unit: &str,
    repository: &'a RepositoryPulls,
) -> Option<(&'a PullRequest, u32)> {
    let names = label_names(plan);
    repository
        .pulls
        .iter()
        .filter(|pull| match pull.state {
            PullState::Merged => true,
            // Anyone can open one from a fork.
            PullState::Open => !pull.from_fork,
            PullState::Closed => false,
        })
        .filter_map(|pull| {
            let mut claims = pull.claims.iter();
            let claim = claims.find(|c| c.unit == unit && names.contains(&c.feature))?;
            Some((pull, claim.revision))
        })
        .min_by_key(|(pull, _)| (pull.state != PullState::Merged, pull.number))
}

/// What the label of a pull request can call the feature: its identifier, and its
/// folder if the name of that has none.
fn label_names(plan: &Plan) -> Vec<String> {
    if let Some(id) = identifier(&plan.name) {
        return vec![id.to_owned()];
    }
    let id = plan
        .text
        .as_deref()
        .and_then(|text| header_field(text, "ID"));
    let id = id.filter(|id| !id.is_empty()).map(str::to_owned);
    let folder = format!("{}/{}", plan.project, plan.name);
    id.into_iter().chain([folder]).collect()
}

/// A change to a plan that waits for its approval, or a draft that does.
struct Approval {
    address: String,
    /// The units that it holds.
    holds: Vec<String>,
}

impl Approval {
    fn from_plan(text: &str) -> Option<Self> {
        let line = header_field(text, "Waiting for approval").filter(|line| !line.is_empty())?;
        let link = line
            .split_once(']')
            .and_then(|(_, rest)| rest.strip_prefix('(')?.split_once(')'));
        let holds = line.rsplit_once(" holds ").map_or("", |(_, units)| units);
        Some(Self {
            address: link.map_or(line, |(address, _)| address).to_owned(),
            holds: holds.split(',').map(|unit| trim(unit).to_owned()).collect(),
        })
    }
}

/// Everything that a unit of `plan` still waits for.
fn waits(
    unit: &PlannedUnit,
    plan: &Plan,
    breakdown: &Breakdown,
    repository: &RepositoryPulls,
    approval: &Option<Approval>,
    all: &[&Plan],
    pulls: &PullRequests,
) -> Vec<Wait> {
    let own = |name: &str| breakdown.units.iter().any(|unit| unit.id == name);
    let mut waits: Vec<Wait> = unit
        .waits
        .iter()
        .filter_map(|wait| {
            if own(wait) {
                return (!is_merged(plan, wait, repository)).then(|| Wait::Unit(wait.clone()));
            }
            let (id, unit) = split_wait(wait);
            let other = the_one_named(id, all);
            let over = other.is_some_and(|other| is_over(plan, id, other, unit, pulls));
            (!over).then(|| Wait::Feature {
                name: other.map_or(id, |other| &other.name).to_owned(),
                unit: unit.map(str::to_owned),
            })
        })
        .collect();
    if !breakdown.go_ahead {
        waits.push(Wait::GoAhead);
    }
    if let Some(approval) = approval.as_ref().filter(|a| a.holds.contains(&unit.id)) {
        waits.push(Wait::Approval(approval.address.clone()));
    }
    waits
}

/// The feature with this identifier. If several have it, nobody can tell which one is
/// meant.
fn the_one_named<'a>(id: &str, all: &[&'a Plan]) -> Option<&'a Plan> {
    let mut named = all
        .iter()
        .copied()
        .filter(|other| other.has_file && identifier(&other.name) == Some(id));
    named.next().filter(|_| named.next().is_none())
}

/// Whether nothing of `plan` waits any more for the feature with this identifier, which
/// its table of other features names. That is so once each unit that names the other
/// feature is merged or has nothing left to wait for there. If no unit does, all of the
/// other feature has to be merged. What isn't known isn't over.
pub(crate) fn no_longer_waits(plan: &Plan, id: &str, all: &[&Plan], pulls: &PullRequests) -> bool {
    let Some(other) = the_one_named(id, all) else {
        return false;
    };
    let is_known = match &other.breakdown {
        Some(Ok(breakdown)) => pulls_of(&breakdown.repository, pulls).is_some(),
        _ => false,
    };
    if !is_known {
        return false;
    }
    let breakdown = match &plan.breakdown {
        None => return is_over(plan, id, other, None, pulls),
        Some(Err(_)) => return false,
        Some(Ok(breakdown)) => breakdown,
    };
    let repository = pulls_of(&breakdown.repository, pulls);
    let mut names_it = false;
    for unit in &breakdown.units {
        let is_unit_merged = repository.is_some_and(|pulls| is_merged(plan, &unit.id, pulls));
        for wait in &unit.waits {
            let (named, part) = split_wait(wait);
            if named != id {
                continue;
            }
            names_it = true;
            if !is_unit_merged && !is_over(plan, id, other, part, pulls) {
                return false;
            }
        }
    }
    names_it || is_over(plan, id, other, None, pulls)
}

/// The identifier in a wait for another feature, and the unit if it names one.
fn split_wait(wait: &str) -> (&str, Option<&str>) {
    match wait.split_once('/') {
        Some((id, unit)) => (id, Some(unit)),
        None => (wait, None),
    }
}

/// Whether `plan` no longer has to wait for `other`, which has the identifier `id`, or
/// for one unit of it. What can't be read isn't over.
fn is_over(plan: &Plan, id: &str, other: &Plan, unit: Option<&str>, pulls: &PullRequests) -> bool {
    let Some(text) = &other.text else {
        return false;
    };
    let dropped = match other.status {
        Status::Shipped { .. } => return true,
        Status::Dropped { .. } => true,
        // A draft whose approval is still to come has no units that count yet.
        Status::Draft { .. } if Approval::from_plan(text).is_some() => return false,
        _ => false,
    };
    if dropped && only_clashes(plan, id) {
        return true;
    }
    match (&other.breakdown, unit) {
        // Only its record is left, which links its pull requests.
        (None, Some(unit)) if dropped => repository_in_record(text)
            .and_then(|repository| pulls_of(repository, pulls))
            .is_some_and(|repository| is_merged(other, unit, repository)),
        (Some(Ok(breakdown)), unit) => {
            let Some(repository) = pulls_of(&breakdown.repository, pulls) else {
                return false;
            };
            let mut units = breakdown.units.iter();
            match unit {
                Some(unit) => units.any(|one| one.id == unit) && is_merged(other, unit, repository),
                // The rest of a dropped feature never comes.
                None => !dropped && units.all(|one| is_merged(other, &one.id, repository)),
            }
        }
        _ => false,
    }
}

fn is_merged(plan: &Plan, unit: &str, repository: &RepositoryPulls) -> bool {
    stands_for(plan, unit, repository).is_some_and(|(pull, _)| pull.state == PullState::Merged)
}

/// Whether `plan` waits for the feature with this identifier only because both change
/// the same files.
fn only_clashes(plan: &Plan, id: &str) -> bool {
    let has = |kind| {
        plan.rows
            .iter()
            .any(|row| row.other == id && row.kind == kind)
    };
    has(LinkKind::After) && !has(LinkKind::Needs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TempFolder;
    use crate::{read_plans, Claim};

    const SIGNED_OFF: &str = "Signed off 2025-03-14";
    const DROPPED: &str = "Dropped 2025-03-14";

    /// Plans, and the pull requests that go with them.
    struct Garden {
        root: TempFolder,
        pulls: PullRequests,
    }

    impl Garden {
        /// The repository "acme/demo" has been read, and has no pull requests.
        fn new() -> Self {
            let mut garden = Self {
                root: TempFolder::new(),
                pulls: PullRequests::new(),
            };
            garden.pulls("acme/demo", []);
            garden
        }

        fn pulls<const N: usize>(&mut self, repository: &str, pulls: [PullRequest; N]) {
            let read = RepositoryPulls {
                got: 1_700_000_000,
                pulls: pulls.into(),
                current: true,
            };
            self.pulls.insert(repository.into(), read);
        }

        /// Adds a plan. `more` follows its status line.
        fn plan(&self, name: &str, status: &str, more: &str) {
            let text = format!("# {name}\n\n- **Status:** {status}\n{more}\n");
            let path = format!("Garden/{name}/{name} - Tech Plan.md");
            self.root.write(&path, text.as_bytes());
        }

        /// Adds a breakdown into a unit for each of `waits`, built in "acme/demo".
        fn breakdown(&self, name: &str, waits: &[&str]) {
            self.breakdown_in("Acme/Demo", name, waits);
        }

        fn breakdown_in(&self, repository: &str, name: &str, waits: &[&str]) {
            let mut text = format!(
                "- **Repo:** `{repository}`\n- **Go-ahead:** 2025-03-14\n\n\
                 ## Work Units\n| ID | Depends on |\n|---|---|\n"
            );
            for (i, waits) in waits.iter().enumerate() {
                text += &format!("| WU{} | {waits} |\n", i + 1);
            }
            for i in 1..=waits.len() {
                text += &format!("\n## WU{i} — Part {i}\n| Needs revision | 2 |\n");
            }
            self.write_breakdown(name, &text);
        }

        fn write_breakdown(&self, name: &str, text: &str) {
            let path = format!("Garden/{name}/{name} - Task Breakdown.md");
            self.root.write(&path, text.as_bytes());
        }

        fn progress(&self, name: &str) -> Option<Progress> {
            let projects = read_plans(&self.root.0, &self.pulls).unwrap();
            let mut features = projects.into_iter().flat_map(|project| project.features);
            features.find(|f| f.name == name).unwrap().progress
        }

        fn known(&self, name: &str) -> FeatureProgress {
            match self.progress(name) {
                Some(Progress::Known(progress)) => progress,
                other => panic!("{other:?}"),
            }
        }

        /// The waits of the first unit.
        fn waits(&self, name: &str) -> Vec<Wait> {
            self.known(name).units.remove(0).waits
        }
    }

    /// A finished pull request for a unit, built from revision 2.
    fn pull(number: u64, feature: &str, unit: &str) -> PullRequest {
        PullRequest {
            number,
            state: PullState::Open,
            draft: false,
            address: format!("https://github.example/{number}"),
            from_fork: false,
            merges_by_itself: false,
            head: "head".into(),
            updated: "2025-03-14T00:00:00Z".into(),
            claims: vec![Claim {
                feature: feature.into(),
                unit: unit.into(),
                revision: 2,
            }],
            left: Vec::new(),
            thread: None,
            checks: Checks::Passed,
            conflict: Conflict::No,
        }
    }

    fn merged(number: u64, feature: &str, unit: &str) -> PullRequest {
        PullRequest {
            state: PullState::Merged,
            checks: Checks::None,
            conflict: Conflict::Unknown,
            ..pull(number, feature, unit)
        }
    }

    /// The only unit of a feature with this pull request.
    fn unit_with(pull: PullRequest) -> Unit {
        let mut garden = Garden::new();
        garden.plan("GDN-1 Beds", SIGNED_OFF, "");
        garden.breakdown("GDN-1 Beds", &["—"]);
        garden.pulls("acme/demo", [pull]);
        garden.known("GDN-1 Beds").units.remove(0)
    }

    fn whole(name: &str) -> Wait {
        Wait::Feature {
            name: name.into(),
            unit: None,
        }
    }

    fn part(name: &str, unit: &str) -> Wait {
        Wait::Feature {
            name: name.into(),
            unit: Some(unit.into()),
        }
    }

    #[test]
    fn a_unit_without_a_pull_request_is_ready_or_waits() {
        let garden = Garden::new();
        garden.plan("GDN-1 Beds", SIGNED_OFF, "");
        garden.breakdown("GDN-1 Beds", &["—", "WU1"]);
        let unit = |id: &str, name: &str, state, waits| Unit {
            id: id.into(),
            name: name.into(),
            state,
            waits,
            address: None,
            thread: None,
            checks: None,
            conflict: None,
            left: Vec::new(),
        };
        let expected = FeatureProgress {
            repository: "acme/demo".into(),
            units: vec![
                unit("WU1", "Part 1", UnitState::Ready, vec![]),
                unit(
                    "WU2",
                    "Part 2",
                    UnitState::Waiting,
                    vec![Wait::Unit("WU1".into())],
                ),
            ],
            go_ahead: true,
            approval: None,
            got: 1_700_000_000,
            current: true,
        };
        assert_eq!(garden.known("GDN-1 Beds"), expected);
    }

    #[test]
    fn a_draft_is_being_built_and_says_nothing_about_conflicts() {
        let draft = PullRequest {
            draft: true,
            checks: Checks::Running,
            conflict: Conflict::Unknown,
            ..pull(1, "GDN-1", "WU1")
        };
        let unit = unit_with(draft.clone());
        assert_eq!(unit.state, UnitState::Building);
        assert_eq!(unit.address.as_deref(), Some("https://github.example/1"));
        assert_eq!(unit.checks, Some(Checks::Running));
        assert_eq!(unit.conflict, None);
        // What fails in a draft is still being worked on.
        let failed = PullRequest {
            checks: Checks::Failed(vec!["test".into()]),
            ..draft
        };
        assert_eq!(unit_with(failed).state, UnitState::Building);
    }

    #[test]
    fn an_older_revision_is_out_of_date_unless_it_is_merged() {
        for (pull, state) in [
            (pull(1, "GDN-1", "WU1"), UnitState::OutOfDate),
            (merged(1, "GDN-1", "WU1"), UnitState::Merged),
        ] {
            for draft in [false, true] {
                let mut pull = pull.clone();
                pull.draft = draft;
                pull.claims[0].revision = 1;
                assert_eq!(unit_with(pull).state, state);
            }
        }
    }

    #[test]
    fn a_failed_check_or_a_conflict_needs_a_fix() {
        let failed = Checks::Failed(vec!["test".into()]);
        for (checks, conflict, state) in [
            (Checks::Passed, Conflict::No, None),
            (Checks::Running, Conflict::No, None),
            (Checks::None, Conflict::No, None),
            (Checks::Passed, Conflict::Unknown, None),
            (failed.clone(), Conflict::No, Some(UnitState::NeedsFix)),
            (failed, Conflict::Unknown, Some(UnitState::NeedsFix)),
            (Checks::Passed, Conflict::Yes, Some(UnitState::NeedsFix)),
        ] {
            for (merges_by_itself, otherwise) in [
                (false, UnitState::WaitsForYou),
                (true, UnitState::MergesByItself),
            ] {
                let unit = unit_with(PullRequest {
                    merges_by_itself,
                    checks: checks.clone(),
                    conflict,
                    ..pull(1, "GDN-1", "WU1")
                });
                assert_eq!(unit.state, state.unwrap_or(otherwise));
                assert_eq!(unit.checks.as_ref(), Some(&checks));
                assert_eq!(unit.conflict, Some(conflict));
            }
        }
    }

    #[test]
    fn holds_the_text_of_each_box_that_is_left() {
        let left = vec!["The gate opens".to_owned(), "The tap drips".to_owned()];
        let unit = unit_with(PullRequest {
            left: left.clone(),
            ..pull(1, "GDN-1", "WU1")
        });
        assert_eq!(unit.state, UnitState::WaitsForYou);
        assert_eq!(unit.left, left);
    }

    #[test]
    fn a_unit_has_the_thread_of_its_pull_request_also_once_it_is_merged() {
        let thread = Some("https://claude.ai/code/project/chan_1?thread=cmsg_1".to_owned());
        for pull in [pull(1, "GDN-1", "WU1"), merged(1, "GDN-1", "WU1")] {
            assert_eq!(unit_with(pull.clone()).thread, None);
            let thread = thread.clone();
            let linked = PullRequest { thread, ..pull };
            assert_eq!(unit_with(linked.clone()).thread, linked.thread);
        }
    }

    #[test]
    fn a_merged_unit_waits_for_nothing() {
        let mut garden = Garden::new();
        garden.plan("GDN-1 Beds", SIGNED_OFF, "");
        garden.breakdown("GDN-1 Beds", &["GDN-9", "WU1"]);
        garden.pulls("acme/demo", [merged(1, "GDN-1", "WU1")]);
        let units = garden.known("GDN-1 Beds").units;
        assert_eq!(units[0].state, UnitState::Merged);
        assert_eq!((&units[0].checks, units[0].conflict), (&None, None));
        assert!(units[0].waits.is_empty());
        assert_eq!(units[1].state, UnitState::Ready);
    }

    #[test]
    fn names_everything_that_a_unit_waits_for() {
        let mut garden = Garden::new();
        let line = "- **Waiting for approval:** [#9](https://github.example/9) · revision 3 · holds WU2, WU1";
        garden.plan("GDN-1 Beds", SIGNED_OFF, line);
        garden.breakdown("GDN-1 Beds", &["WU2, GDN-2, GDN-2/WU1, GDN-3/WU4", "—"]);
        let path = garden
            .root
            .0
            .join("Garden/GDN-1 Beds/GDN-1 Beds - Task Breakdown.md");
        let text = std::fs::read_to_string(path).unwrap();
        garden.write_breakdown("GDN-1 Beds", &text.replace("2025-03-14", "not yet"));
        garden.plan("GDN-2 Pond", SIGNED_OFF, "");
        garden.breakdown("GDN-2 Pond", &["—"]);
        let approval = || Wait::Approval("https://github.example/9".into());

        let progress = garden.known("GDN-1 Beds");
        assert!(!progress.go_ahead);
        assert_eq!(
            progress.approval.as_deref(),
            Some("https://github.example/9")
        );
        assert_eq!(
            progress.units[0].waits,
            [
                Wait::Unit("WU2".into()),
                whole("GDN-2 Pond"),
                part("GDN-2 Pond", "WU1"),
                part("GDN-3", "WU4"),
                Wait::GoAhead,
                approval(),
            ]
        );
        assert_eq!(progress.units[1].waits, [Wait::GoAhead, approval()]);

        // A change that waits holds a finished pull request too, but no merged one.
        garden.pulls(
            "acme/demo",
            [pull(1, "GDN-1", "WU1"), merged(2, "GDN-1", "WU2")],
        );
        let units = garden.known("GDN-1 Beds").units;
        assert_eq!(units[0].state, UnitState::Waiting);
        assert!(units[0].address.is_some() && units[0].waits.contains(&approval()));
        assert_eq!(units[1].state, UnitState::Merged);
    }

    #[test]
    fn a_wait_for_a_merged_unit_of_a_dropped_feature_is_over() {
        let mut garden = Garden::new();
        garden.pulls("acme/demo", [merged(1, "GDN-2", "WU1")]);
        garden.plan("GDN-1 Beds", SIGNED_OFF, "");
        garden.breakdown("GDN-1 Beds", &["GDN-2, GDN-2/WU1, GDN-2/WU2"]);
        let left = [whole("GDN-2 Pond"), part("GDN-2 Pond", "WU2")];
        // Only its record is left, and then its breakdown is still there.
        let links = "- **Pull requests:** [#1](https://github.com/Acme/Demo/pull/1)";
        garden.plan("GDN-2 Pond", DROPPED, links);
        assert_eq!(garden.waits("GDN-1 Beds"), left);
        garden.breakdown("GDN-2 Pond", &["—", "—"]);
        assert_eq!(garden.waits("GDN-1 Beds"), left);
    }

    #[test]
    fn a_wait_for_what_is_not_known_is_not_over() {
        let mut garden = Garden::new();
        garden.plan("GDN-1 Beds", SIGNED_OFF, "");
        garden.breakdown("GDN-1 Beds", &["GDN-2, GDN-2/WU1"]);
        garden.plan("GDN-2 Pond", SIGNED_OFF, "");
        garden.breakdown_in("acme/pond", "GDN-2 Pond", &["—"]);
        let both = [whole("GDN-2 Pond"), part("GDN-2 Pond", "WU1")];
        assert_eq!(garden.waits("GDN-1 Beds"), both);
        garden.pulls("acme/pond", [merged(1, "GDN-2", "WU1")]);
        assert_eq!(garden.waits("GDN-1 Beds"), []);
        garden.write_breakdown("GDN-2 Pond", "nothing");
        assert_eq!(garden.waits("GDN-1 Beds"), both);

        // Its status can't be read, so neither can it have shipped.
        let path = "Garden/GDN-2 Pond/GDN-2 Pond - Tech Plan.md";
        garden.root.write(path, b"\xff\xfe");
        assert_eq!(garden.waits("GDN-1 Beds"), both);
        // A second one with the identifier.
        garden.plan("GDN-2 Pond", "Shipped 2025-03-14", "");
        assert_eq!(garden.waits("GDN-1 Beds"), []);
        garden.plan("GDN-2 Lake", "Shipped 2025-03-14", "");
        assert_eq!(
            garden.waits("GDN-1 Beds"),
            [whole("GDN-2"), part("GDN-2", "WU1")]
        );
    }

    #[test]
    fn counts_what_is_merged_can_start_and_waits_for_you() {
        let mut garden = Garden::new();
        garden.plan("GDN-1 Beds", SIGNED_OFF, "");
        garden.breakdown("GDN-1 Beds", &["—", "—", "—", "—", "—", "—", "—", "WU7"]);
        let conflicting = |conflict, unit: &str, number| PullRequest {
            conflict,
            ..pull(number, "GDN-1", unit)
        };
        garden.pulls(
            "acme/demo",
            [
                merged(1, "GDN-1", "WU1"),
                pull(2, "GDN-1", "WU2"),
                // GitHub is still working it out.
                conflicting(Conflict::Unknown, "WU3", 3),
                conflicting(Conflict::Yes, "WU4", 4),
                PullRequest {
                    merges_by_itself: true,
                    ..pull(5, "GDN-1", "WU5")
                },
                PullRequest {
                    draft: true,
                    ..pull(6, "GDN-1", "WU6")
                },
            ],
        );
        let progress = garden.known("GDN-1 Beds");
        assert_eq!(progress.merged(), 1);
        assert_eq!(progress.ready(), 1);
        assert_eq!(progress.waiting_for_you(), 2);
    }

    /// Two features that are built, of which "GDN-1 Beds" has these rows about
    /// "GDN-2 Pond", which has two units.
    fn waiting_for_the_pond(rows: &str) -> Garden {
        let garden = Garden::new();
        let rows = format!("\n## Other Features\n{rows}");
        garden.plan("GDN-1 Beds", SIGNED_OFF, &rows);
        garden.plan("GDN-2 Pond", SIGNED_OFF, "");
        garden.breakdown("GDN-2 Pond", &["—", "—"]);
        garden
    }

    const NEEDS: &str = "| GDN-2 | needs | water |";
    const AFTER: &str = "| GDN-2 | after | `map.txt` |";

    impl Garden {
        /// The kinds of the links of the two features.
        fn links(&self) -> (Vec<LinkKind>, Vec<LinkKind>) {
            let projects = read_plans(&self.root.0, &self.pulls).unwrap();
            let kinds = |name: &str| {
                let mut features = projects.iter().flat_map(|project| &project.features);
                let feature = features.find(|f| f.name == name).unwrap();
                feature.links.iter().map(|link| link.kind).collect()
            };
            (kinds("GDN-1 Beds"), kinds("GDN-2 Pond"))
        }

        fn assert_waits(&self) {
            let both = vec![LinkKind::Needs, LinkKind::After];
            assert_eq!(self.links(), (both, vec![LinkKind::Before]));
        }

        fn assert_waits_no_more(&self) {
            assert_eq!(self.links(), (vec![], vec![]));
        }
    }

    #[test]
    fn a_wait_ends_under_both_features_once_the_needed_unit_is_merged() {
        for (rows, kinds) in [
            (NEEDS, (vec![LinkKind::Needs], vec![])),
            (AFTER, (vec![LinkKind::After], vec![LinkKind::Before])),
        ] {
            let mut garden = waiting_for_the_pond(rows);
            garden.breakdown("GDN-1 Beds", &["GDN-2/WU1", "—"]);
            assert_eq!(garden.links(), kinds);
            garden.pulls("acme/demo", [merged(1, "GDN-2", "WU2")]);
            assert_eq!(garden.links(), kinds);
            garden.pulls("acme/demo", [merged(1, "GDN-2", "WU1")]);
            garden.assert_waits_no_more();
        }
    }

    #[test]
    fn a_wait_stays_until_every_unit_that_has_it_is_done_with_it() {
        let mut garden = waiting_for_the_pond(&format!("{NEEDS}\n{AFTER}"));
        garden.breakdown("GDN-1 Beds", &["GDN-2/WU1", "WU1, GDN-2"]);
        let first = merged(1, "GDN-2", "WU1");
        garden.pulls("acme/demo", [first.clone()]);
        garden.assert_waits();
        // The unit that still waited is merged itself.
        garden.pulls("acme/demo", [first.clone(), merged(2, "GDN-1", "WU2")]);
        garden.assert_waits_no_more();
        garden.pulls("acme/demo", [first, merged(2, "GDN-2", "WU2")]);
        garden.assert_waits_no_more();
    }

    #[test]
    fn a_wait_that_no_unit_has_ends_with_the_whole_feature() {
        let mut garden = waiting_for_the_pond(&format!("{NEEDS}\n{AFTER}"));
        let one = merged(1, "GDN-2", "WU1");
        let both = [one.clone(), merged(2, "GDN-2", "WU2")];
        // First it isn't split, and then no unit names the other one.
        for _ in 0..2 {
            garden.pulls("acme/demo", [one.clone()]);
            garden.assert_waits();
            garden.pulls("acme/demo", both.clone());
            garden.assert_waits_no_more();
            garden.breakdown("GDN-1 Beds", &["—", "WU1"]);
        }
        garden.write_breakdown("GDN-1 Beds", "nothing");
        garden.assert_waits();
    }

    #[test]
    fn a_wait_stays_while_the_progress_of_the_other_feature_is_not_known() {
        let mut garden = waiting_for_the_pond(&format!("{NEEDS}\n{AFTER}"));
        garden.breakdown("GDN-1 Beds", &["GDN-2/WU1"]);
        garden.breakdown_in("acme/pond", "GDN-2 Pond", &["—"]);
        // Also if the unit that waited is merged itself.
        garden.pulls("acme/demo", [merged(1, "GDN-1", "WU1")]);
        garden.assert_waits();
        garden.pulls("acme/pond", []);
        garden.assert_waits_no_more();
        garden.write_breakdown("GDN-2 Pond", "nothing");
        garden.assert_waits();
    }

    #[test]
    fn nothing_is_known_without_the_pull_requests() {
        let mut garden = Garden::new();
        garden.plan("GDN-1 Beds", SIGNED_OFF, "");
        assert_eq!(garden.progress("GDN-1 Beds"), Some(Progress::NotSplit));
        garden.write_breakdown("GDN-1 Beds", "nothing");
        let reason = "the breakdown has no Repo line with <owner>/<name>";
        assert_eq!(
            garden.progress("GDN-1 Beds"),
            Some(Progress::Unreadable(reason.into()))
        );
        garden.breakdown("GDN-1 Beds", &["—"]);
        garden.pulls.get_mut("acme/demo").unwrap().current = false;
        assert!(!garden.known("GDN-1 Beds").current);
        garden.pulls.clear();
        let repository = "acme/demo".into();
        assert_eq!(
            garden.progress("GDN-1 Beds"),
            Some(Progress::Unknown { repository })
        );
    }

    #[test]
    fn only_a_signed_off_feature_has_progress() {
        let garden = Garden::new();
        for status in ["Draft", "Paused", "Shipped 2025-03-14", DROPPED] {
            garden.plan("GDN-1 Beds", status, "");
            garden.breakdown("GDN-1 Beds", &["—"]);
            assert_eq!(garden.progress("GDN-1 Beds"), None, "{status}");
        }
    }
}
