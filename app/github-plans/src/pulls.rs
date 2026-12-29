//! Gets the pull requests that name a unit, with their checks and conflicts, and
//! joins them with those that the device keeps.

use std::collections::HashSet;

use plan_reader::{read_description, Checks, Conflict, Description, PullRequest, PullState};

use crate::copy::Kept;
use crate::github::{
    every_page, CheckRun, CommitStatus, GitHub, Installation, Keys, Pull, CHANGED_PER_PAGE,
};
use crate::Problem;

/// Why the pull requests of a repository couldn't be read.
#[derive(Debug, Clone)]
pub enum RepositoryProblem {
    /// It is private, and hasn't been chosen for Tatty on GitHub.
    NotChosen,
    /// It has been chosen, but Tatty's newer permissions aren't approved there.
    NotApproved,
    Other(Problem),
}

/// Why a run ends early.
pub(crate) enum Stop {
    /// Another run or something else has taken its place.
    Over,
    Problem(Problem),
}

impl From<Problem> for Stop {
    fn from(problem: Problem) -> Self {
        Self::Problem(problem)
    }
}

/// The permissions that reading pull requests needs, by GitHub's names.
const NEEDED: [&str; 3] = ["pull_requests", "checks", "statuses"];

/// One run through the repositories. Before every request, it asks whether it may
/// go on.
pub(crate) struct Run<'a> {
    github: &'a GitHub,
    /// Gives keys that work, and other ones than those that GitHub refused. Fails
    /// once the run is over.
    keys: &'a dyn Fn(Option<&Keys>) -> Result<Keys, Stop>,
    /// Where Tatty has access, once that has been asked for: each installation with
    /// the names of its repositories.
    access: Option<Vec<(Installation, Vec<String>)>>,
}

impl<'a> Run<'a> {
    pub fn new(github: &'a GitHub, keys: &'a dyn Fn(Option<&Keys>) -> Result<Keys, Stop>) -> Self {
        Self {
            github,
            keys,
            access: None,
        }
    }

    /// Makes a request. If GitHub refuses the keys, it is made once more with new
    /// ones.
    fn ask<T>(&self, request: impl Fn(&Keys) -> Result<T, Problem>) -> Result<T, Stop> {
        let keys = (self.keys)(None)?;
        match request(&keys) {
            Err(Problem::SignInEnded) => Ok(request(&(self.keys)(Some(&keys))?)?),
            other => Ok(other?),
        }
    }

    /// Brings what is kept of a repository up to date, as of the time `got`.
    pub fn read(&self, repository: &str, kept: Option<Kept>, got: u64) -> Result<Kept, Stop> {
        let etag = kept.as_ref().and_then(|kept| kept.etag.as_deref());
        let first = self.ask(|keys| self.github.changed_pulls(keys, repository, 1, etag))?;
        let mut now = match (first, kept) {
            (None, Some(kept)) => Kept { got, ..kept },
            // Without a kept list, nothing can be unchanged.
            (None, None) => return Err(Problem::GitHub("unexpected empty answer".into()).into()),
            (Some(first), kept) => {
                // From this answer alone: what changes while the rest is read is
                // newer than this, so the next run finds it.
                let newest = first.pulls.first().map(|pull| pull.updated_at.clone());
                let (mut pulls, known) = match kept {
                    Some(Kept {
                        newest: Some(known),
                        pulls,
                        ..
                    }) => (self.changed_since(repository, &known, first.pulls)?, pulls),
                    _ => {
                        let all = every_page(|page| {
                            self.ask(|keys| self.github.pulls(keys, repository, page))
                        })?;
                        (all, Vec::new())
                    }
                };
                // One that moves while the pages are read can come twice.
                let mut seen = HashSet::new();
                pulls.retain(|pull| seen.insert(pull.number));
                let mut pulls: Vec<_> = pulls.into_iter().filter_map(pull_request).collect();
                pulls.extend(
                    known
                        .into_iter()
                        .filter(|pull| !seen.contains(&pull.number)),
                );
                pulls.sort_by_key(|pull| pull.number);
                Kept {
                    got,
                    etag: first.etag,
                    newest,
                    pulls,
                }
            }
        };
        self.look_closer(repository, &mut now.pulls)?;
        Ok(now)
    }

    /// The pages of the last changed pull requests, up to the first that holds an
    /// older change than the newest one known. `first` is the first page.
    fn changed_since(
        &self,
        repository: &str,
        known: &str,
        first: Vec<Pull>,
    ) -> Result<Vec<Pull>, Stop> {
        let mut all = Vec::new();
        let mut new = first;
        for page in 2.. {
            // GitHub writes every time in the same way, so they compare as text.
            let last = new.len() < CHANGED_PER_PAGE
                || new.iter().any(|pull| pull.updated_at.as_str() < known);
            all.extend(new);
            if last {
                break;
            }
            let next = self.ask(|keys| self.github.changed_pulls(keys, repository, page, None))?;
            new = next.map_or_else(Vec::new, |next| next.pulls);
        }
        Ok(all)
    }

    /// Gets what changes without the list: the checks of the open pull requests, and
    /// whether the finished ones conflict.
    fn look_closer(&self, repository: &str, pulls: &mut [PullRequest]) -> Result<(), Stop> {
        let merging = |pull: &mut PullRequest| -> Result<(), Stop> {
            let answer = self.ask(|keys| self.github.merging(keys, repository, pull.number))?;
            pull.merges_by_itself = answer.auto_merge.is_some();
            pull.conflict = match answer.mergeable {
                Some(true) => Conflict::No,
                Some(false) => Conflict::Yes,
                None => Conflict::Unknown,
            };
            Ok(())
        };
        let open = |pull: &&mut PullRequest| pull.state == PullState::Open && !pull.from_fork;
        for pull in pulls.iter_mut().filter(open) {
            let head = &pull.head;
            let runs = every_page(|page| {
                self.ask(|keys| self.github.check_runs(keys, repository, head, page))
            })?;
            let status = self.ask(|keys| self.github.commit_status(keys, repository, head))?;
            pull.checks = checks(&runs, &status);
            if !pull.draft {
                merging(pull)?;
            }
        }
        // The first question made GitHub work it out.
        let unknown = |pull: &&mut PullRequest| !pull.draft && pull.conflict == Conflict::Unknown;
        for pull in pulls.iter_mut().filter(open).filter(unknown) {
            merging(pull)?;
        }
        Ok(())
    }

    /// Finds out why GitHub gave no access to a repository, with the page where the
    /// person can change that. Choosing repositories is done on `access_page`.
    pub fn why_no_access(
        &mut self,
        repository: &str,
        access_page: &str,
    ) -> Result<(RepositoryProblem, Option<String>), Stop> {
        if self.access.is_none() {
            let mut access = Vec::new();
            for installation in
                every_page(|page| self.ask(|keys| self.github.installations(keys, page)))?
            {
                let id = installation.id;
                let repositories =
                    every_page(|page| self.ask(|keys| self.github.repositories(keys, id, page)))?;
                let names = repositories.into_iter().map(|found| found.full_name);
                access.push((installation, names.collect()));
            }
            self.access = Some(access);
        }
        let installation = self.access.iter().flatten().find(|(_, names)| {
            names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(repository))
        });
        Ok(match installation {
            None => (RepositoryProblem::NotChosen, Some(access_page.to_owned())),
            Some((installation, _))
                if NEEDED
                    .iter()
                    .any(|needed| !installation.permissions.contains_key(*needed)) =>
            {
                let page = installation.html_url.clone();
                (RepositoryProblem::NotApproved, Some(page))
            }
            Some(_) => (RepositoryProblem::Other(Problem::NoAccess), None),
        })
    }
}

/// What to keep of a pull request, and nothing of one that names no unit.
fn pull_request(pull: Pull) -> Option<PullRequest> {
    let Description {
        claims,
        left,
        thread,
    } = read_description(pull.body.as_deref().unwrap_or(""));
    (!claims.is_empty()).then(|| PullRequest {
        number: pull.number,
        state: match pull.state.as_str() {
            _ if pull.merged_at.is_some() => PullState::Merged,
            "open" => PullState::Open,
            _ => PullState::Closed,
        },
        draft: pull.draft,
        address: pull.html_url,
        from_fork: pull.head.repo != pull.base.repo,
        merges_by_itself: pull.auto_merge.is_some(),
        head: pull.head.sha,
        updated: pull.updated_at,
        claims,
        left,
        thread,
        checks: Checks::None,
        conflict: Conflict::Unknown,
    })
}

/// Takes the checks of a commit together, from both of the ways to report them.
fn checks(runs: &[CheckRun], status: &CommitStatus) -> Checks {
    let has_status = status.total_count > 0;
    if runs.is_empty() && !has_status {
        return Checks::None;
    }
    let completed = |run: &&CheckRun| run.status == "completed";
    let went_well = |run: &&CheckRun| {
        matches!(
            run.conclusion.as_deref(),
            Some("success" | "neutral" | "skipped")
        )
    };
    let bad = |state: &str| matches!(state, "failure" | "error");
    let mut failed: Vec<String> = runs
        .iter()
        .filter(completed)
        .filter(|run| !went_well(run))
        .map(|run| run.name.clone())
        .collect();
    let services = status.statuses.iter().filter(|one| bad(&one.state));
    failed.extend(services.map(|one| one.context.clone()));

    if !failed.is_empty() || (has_status && bad(&status.state)) {
        Checks::Failed(failed)
    } else if !runs.iter().all(|run| completed(&run)) || (has_status && status.state == "pending") {
        Checks::Running
    } else {
        Checks::Passed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::server::{Reply, Server};
    use crate::Addresses;
    use plan_reader::{Claim, Progress, PullRequests, RepositoryPulls, Unit, UnitState};
    use serde_json::{json, Value};
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    const REPOSITORY: &str = "acme/demo";
    const LABEL: &str = "Tatty-Unit: GDN-4 WU1 r1";

    struct Setup {
        server: Server,
        github: GitHub,
    }

    impl Setup {
        fn new() -> Self {
            let server = Server::start();
            let addresses = Addresses {
                web: server.address(),
                api: server.address(),
            };
            let github = GitHub::new(addresses, "the-app");
            Self { server, github }
        }

        /// Reads the repository while GitHub gives these answers.
        fn read(
            &self,
            kept: Option<&Kept>,
            replies: impl IntoIterator<Item = Reply>,
        ) -> Result<Kept, Problem> {
            for reply in replies {
                self.server.prepare(reply);
            }
            let keys = |_: Option<&Keys>| {
                Ok(Keys {
                    access: "the-key".into(),
                    access_ends: u64::MAX,
                    renewal: String::new(),
                    renewal_ends: u64::MAX,
                })
            };
            let run = Run::new(&self.github, &keys);
            run.read(REPOSITORY, kept.cloned(), 1_700_000_000)
                .map_err(|stop| match stop {
                    Stop::Problem(problem) => problem,
                    Stop::Over => panic!("the run was ended"),
                })
        }

        /// The paths asked for since the last call, after the repository's.
        fn asked(&self) -> Vec<String> {
            let start = format!("/repos/{REPOSITORY}/");
            let requests = self.server.requests().into_iter();
            requests
                .map(|asked| asked.path.strip_prefix(&start).unwrap().to_owned())
                .collect()
        }
    }

    /// A merged pull request, changed at this minute.
    fn pull(number: u64, minute: u64, body: &str) -> Value {
        json!({
            "number": number, "state": "closed", "merged_at": "2025-03-01T00:00:00Z",
            "draft": false, "html_url": format!("https://github.example/{number}"),
            "updated_at": time(minute), "body": body, "auto_merge": null,
            "head": {"sha": format!("head{number}"), "repo": {"id": 1}},
            "base": {"sha": "base", "repo": {"id": 1}},
        })
    }

    /// The same with some of its fields changed.
    fn with(mut pull: Value, changes: Value) -> Value {
        for (name, value) in changes.as_object().unwrap() {
            pull[name] = value.clone();
        }
        pull
    }

    fn open(number: u64, minute: u64) -> Value {
        let changes = json!({"state": "open", "merged_at": null});
        with(pull(number, minute, LABEL), changes)
    }

    fn draft(number: u64, minute: u64) -> Value {
        with(open(number, minute), json!({"draft": true}))
    }

    fn time(minute: u64) -> String {
        format!("2025-03-14T{:02}:{:02}:00Z", minute / 60, minute % 60)
    }

    fn list(pulls: &[Value]) -> Reply {
        Reply::new(200, &[("ETag", "\"new\"")], json!(pulls).to_string())
    }

    fn unchanged() -> Reply {
        Reply::new(304, &[], "")
    }

    fn runs(runs: &[(&str, &str, Option<&str>)]) -> Reply {
        let runs: Vec<_> = runs
            .iter()
            .map(|(name, status, conclusion)| {
                json!({"name": name, "status": status, "conclusion": conclusion})
            })
            .collect();
        Reply::ok(json!({"total_count": runs.len(), "check_runs": runs}).to_string())
    }

    fn status(state: &str, services: &[(&str, &str)]) -> Reply {
        let statuses: Vec<_> = services
            .iter()
            .map(|(context, state)| json!({"context": context, "state": state}))
            .collect();
        Reply::ok(
            json!({"state": state, "total_count": statuses.len(), "statuses": statuses})
                .to_string(),
        )
    }

    fn no_checks() -> [Reply; 2] {
        [runs(&[]), status("pending", &[])]
    }

    fn mergeable(answer: Option<bool>) -> Reply {
        Reply::ok(json!({"mergeable": answer, "auto_merge": null}).to_string())
    }

    fn numbers(kept: &Kept) -> Vec<u64> {
        kept.pulls.iter().map(|pull| pull.number).collect()
    }

    /// What is kept after reading these for the first time.
    fn known(setup: &Setup, pulls: &[Value]) -> Kept {
        let first = &pulls[..pulls.len().min(CHANGED_PER_PAGE)];
        let kept = setup.read(None, [list(first), list(pulls)]).unwrap();
        setup.asked();
        kept
    }

    #[test]
    fn the_first_reading_takes_the_whole_list() {
        let setup = Setup::new();
        // A hundred on the first page, of which one moves to the second meanwhile.
        let mut all: Vec<_> = (3..=102).rev().map(|n| pull(n, n, "Text")).collect();
        all[4] = pull(98, 98, LABEL);
        all[99] = pull(3, 3, LABEL);
        let forked = json!({"head": {"sha": "head2", "repo": null}});
        let rest = [
            pull(3, 3, LABEL),
            with(open(2, 2), forked),
            with(pull(1, 1, LABEL), json!({"merged_at": null})),
        ];
        let kept = setup
            .read(None, [list(&all[..10]), list(&all), list(&rest)])
            .unwrap();
        assert_eq!(
            setup.asked(),
            [
                "pulls?state=all&sort=updated&direction=desc&per_page=10&page=1",
                "pulls?state=all&per_page=100&page=1",
                "pulls?state=all&per_page=100&page=2",
            ]
        );
        assert_eq!(numbers(&kept), [1, 2, 3, 98]);
        assert_eq!(kept.got, 1_700_000_000);
        assert_eq!(kept.etag.as_deref(), Some("\"new\""));
        // With or without a label, the newest change counts.
        assert_eq!(kept.newest, Some(time(102)));
        assert_eq!(kept.pulls[0].state, PullState::Closed);
        assert!(kept.pulls[1].state == PullState::Open && kept.pulls[1].from_fork);
        let merged = PullRequest {
            number: 98,
            state: PullState::Merged,
            draft: false,
            address: "https://github.example/98".into(),
            from_fork: false,
            merges_by_itself: false,
            head: "head98".into(),
            updated: time(98),
            claims: vec![Claim {
                feature: "GDN-4".into(),
                unit: "WU1".into(),
                revision: 1,
            }],
            left: Vec::new(),
            thread: None,
            checks: Checks::None,
            conflict: Conflict::Unknown,
        };
        assert_eq!(kept.pulls[3], merged);
    }

    #[test]
    fn a_repository_can_have_no_pull_requests_at_first() {
        let setup = Setup::new();
        let none = setup.read(None, [list(&[]), list(&[])]).unwrap();
        assert!(none.pulls.is_empty() && none.newest.is_none());
        let first = [pull(1, 1, LABEL)];
        let kept = setup.read(Some(&none), [list(&first), list(&first)]);
        assert_eq!(numbers(&kept.unwrap()), [1]);
    }

    #[test]
    fn an_unchanged_list_is_not_downloaded() {
        let setup = Setup::new();
        let before = known(&setup, &[pull(2, 2, LABEL), pull(1, 1, LABEL)]);
        let kept = Kept {
            got: 5,
            ..before.clone()
        };
        assert_eq!(setup.read(Some(&kept), [unchanged()]).unwrap(), before);
        let requests = setup.server.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].header("if-none-match"), Some("\"new\""));

        // The checks change without the list, so they are asked for all the same.
        let kept = Kept {
            pulls: vec![pull_request(serde_json::from_value(draft(3, 3)).unwrap()).unwrap()],
            ..before
        };
        let replies = [
            unchanged(),
            runs(&[("test", "completed", Some("success"))]),
            status("pending", &[]),
        ];
        let now = setup.read(Some(&kept), replies).unwrap();
        assert_eq!(now.pulls[0].checks, Checks::Passed);
        assert_eq!(
            setup.asked()[1..],
            [
                "commits/head3/check-runs?per_page=100&page=1",
                "commits/head3/status?per_page=100",
            ]
        );
    }

    #[test]
    fn only_what_changed_is_read_again() {
        let setup = Setup::new();
        // Thirty, of which only two have a label.
        let mut all: Vec<_> = (1..=30).rev().map(|n| pull(n, n, "Text")).collect();
        all[27] = pull(3, 3, LABEL);
        all[28] = pull(2, 2, LABEL);
        let before = known(&setup, &all);
        assert_eq!(numbers(&before), [2, 3]);

        // One without a label changed, so nine unchanged ones come along.
        let changed = pull(12, 40, "New text");
        let page = [&[changed][..], &all[..9]].concat();
        let kept = setup.read(Some(&before), [list(&page)]).unwrap();
        assert_eq!(setup.asked().len(), 1);
        assert_eq!(numbers(&kept), [2, 3]);
        assert_eq!(kept.newest, Some(time(40)));

        // Twelve changed. One of them got a label, one lost it, and one comes twice.
        let mut page: Vec<_> = (41..=52).rev().map(|n| pull(n, n, "Text")).collect();
        page[1] = pull(20, 51, LABEL);
        page[10] = pull(3, 42, "Text");
        page.insert(10, page[9].clone());
        page.push(pull(12, 40, "New text"));
        page.extend_from_slice(&all[..6]);
        let kept = setup
            .read(Some(&kept), [list(&page[..10]), list(&page[10..20])])
            .unwrap();
        assert_eq!(numbers(&kept), [2, 20]);
        assert_eq!(kept.newest, Some(time(52)));
        assert_eq!(
            setup.asked(),
            [
                "pulls?state=all&sort=updated&direction=desc&per_page=10&page=1",
                "pulls?state=all&sort=updated&direction=desc&per_page=10&page=2",
            ]
        );
    }

    #[test]
    fn takes_both_kinds_of_checks_together() {
        let setup = Setup::new();
        let done = |conclusion| ("test", "completed", Some(conclusion));
        let failed = |names: &[&str]| Checks::Failed(names.iter().map(|n| n.to_string()).collect());
        let check = |found: Reply, service: Reply| {
            let pulls = [draft(1, 1)];
            let replies = [list(&pulls), list(&pulls), found, service];
            setup.read(None, replies).unwrap().pulls.remove(0).checks
        };
        let nothing = || status("pending", &[]);

        assert_eq!(check(runs(&[]), nothing()), Checks::None);
        for good in ["success", "neutral", "skipped"] {
            assert_eq!(check(runs(&[done(good)]), nothing()), Checks::Passed);
        }
        for bad in [
            "failure",
            "cancelled",
            "timed_out",
            "action_required",
            "stale",
        ] {
            assert_eq!(check(runs(&[done(bad)]), nothing()), failed(&["test"]));
        }
        for going_on in ["queued", "in_progress", "waiting"] {
            let found = runs(&[done("success"), ("build", going_on, None)]);
            assert_eq!(check(found, nothing()), Checks::Running);
        }

        for (state, expected) in [
            ("success", Checks::Passed),
            ("pending", Checks::Running),
            ("failure", failed(&["preview"])),
            ("error", failed(&["preview"])),
        ] {
            let service = || status(state, &[("preview", state)]);
            assert_eq!(check(runs(&[]), service()), expected);
            assert_eq!(check(runs(&[done("success")]), service()), expected);
        }
        // A failure counts before one that runs, and all of them are named.
        let found = runs(&[("build", "queued", None), done("failure")]);
        let services = [
            ("preview", "error"),
            ("docs", "pending"),
            ("size", "failure"),
        ];
        assert_eq!(
            check(found, status("failure", &services)),
            failed(&["test", "preview", "size"])
        );
    }

    #[test]
    fn every_page_of_checks_is_read() {
        let setup = Setup::new();
        let pulls = [draft(1, 1)];
        let replies = [
            list(&pulls),
            list(&pulls),
            runs(&[("test", "completed", Some("success")); 100]),
            runs(&[("last", "completed", Some("failure"))]),
            status("pending", &[]),
        ];
        let kept = setup.read(None, replies).unwrap();
        assert_eq!(kept.pulls[0].checks, Checks::Failed(vec!["last".into()]));
        assert_eq!(
            setup.asked()[3],
            "commits/head1/check-runs?per_page=100&page=2"
        );
    }

    #[test]
    fn asks_twice_whether_a_finished_one_conflicts() {
        let setup = Setup::new();
        let pulls = [open(1, 1), open(2, 2), open(3, 3), open(4, 4), draft(5, 5)];
        let mut replies = vec![list(&pulls), list(&pulls)];
        for answer in [None, Some(true), Some(false), None] {
            replies.extend(no_checks());
            replies.push(mergeable(answer));
        }
        replies.extend(no_checks());
        replies.push(Reply::ok(r#"{"mergeable": false, "auto_merge": {"x": 1}}"#));
        replies.push(mergeable(None));
        let kept = setup.read(None, replies).unwrap();
        let conflicts: Vec<_> = kept.pulls.iter().map(|pull| pull.conflict).collect();
        assert_eq!(
            conflicts,
            [
                Conflict::Yes,
                Conflict::No,
                Conflict::Yes,
                Conflict::Unknown,
                Conflict::Unknown
            ]
        );
        assert!(kept.pulls[0].merges_by_itself && !kept.pulls[1].merges_by_itself);
        let asked = setup.asked();
        assert_eq!(asked[asked.len() - 2..], ["pulls/1", "pulls/4"]);
        assert!(!asked.contains(&"pulls/5".to_owned()));
    }

    /// Copies a folder of text files, with these line endings.
    fn copy_text(from: &Path, to: &Path, ending: &str) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let to = to.join(entry.file_name());
            if entry.path().is_dir() {
                copy_text(&entry.path(), &to, ending);
            } else {
                let text = fs::read_to_string(entry.path()).unwrap();
                fs::write(to, text.replace('\r', "").replace('\n', ending)).unwrap();
            }
        }
    }

    /// The states in a folder with plans, as a line for each unit in the form of the
    /// cases, by the identifier of the feature or its "project/folder".
    fn states(plans: &Path, pulls: &PullRequests) -> BTreeMap<String, Vec<String>> {
        let mut states = BTreeMap::new();
        for project in plan_reader::read_plans(plans, pulls).unwrap() {
            for feature in project.features {
                let Some(Progress::Known(progress)) = feature.progress else {
                    continue;
                };
                let name = match feature.name.split_once(' ') {
                    Some((id, _)) if id.contains('-') => id.to_owned(),
                    _ => format!("{}/{}", project.name, feature.name),
                };
                let line = |unit: Unit| {
                    // In the words of the skills' script.
                    let state = match unit.state {
                        UnitState::Waiting => "waiting",
                        UnitState::Ready => "ready",
                        UnitState::Building => "building",
                        UnitState::OutOfDate => "out-of-date",
                        UnitState::NeedsFix
                        | UnitState::WaitsForYou
                        | UnitState::MergesByItself => "in-review",
                        UnitState::Merged => "done",
                    };
                    let address = unit.address.unwrap_or("-".into());
                    let mut cells = vec![name.clone(), unit.id, state.into(), address];
                    if unit.state == UnitState::Merged {
                        cells.extend(unit.left);
                    }
                    cells.join("\t")
                };
                let lines = progress.units.into_iter().map(line).collect();
                states.insert(name.clone(), lines);
            }
        }
        states
    }

    /// The skills' script `units.sh` is tested with the same cases, so this fails when
    /// the app and the script no longer agree.
    #[test]
    fn comes_to_the_same_states_as_the_script_of_the_skills() {
        let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/fixtures/units");
        let copy = std::env::temp_dir().join(format!("shared-cases-{}", std::process::id()));
        let mut count = 0;
        for case in fs::read_dir(cases).unwrap() {
            let case = case.unwrap();
            let mut pulls = PullRequests::new();
            for file in fs::read_dir(case.path()).unwrap() {
                let file = file.unwrap();
                let name = file.file_name().into_string().unwrap();
                let name = name.strip_prefix("pulls-");
                let Some(name) = name.and_then(|name| name.strip_suffix(".json")) else {
                    continue;
                };
                let list = fs::read_to_string(file.path()).unwrap();
                let list: Vec<Pull> = serde_json::from_str(&list).unwrap();
                let read = RepositoryPulls {
                    got: 0,
                    pulls: list.into_iter().filter_map(pull_request).collect(),
                    current: true,
                };
                pulls.insert(format!("acme/{name}"), read);
            }
            let text = fs::read_to_string(case.path().join("expected.tsv")).unwrap();
            let mut expected: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for line in text.lines() {
                let (feature, _) = line.split_once('\t').unwrap();
                let lines = expected.entry(feature.to_owned()).or_default();
                lines.push(line.to_owned());
            }
            for ending in ["\n", "\r\n"] {
                let _ = fs::remove_dir_all(&copy);
                copy_text(&case.path().join("plans"), &copy, ending);
                let name = case.file_name();
                assert_eq!(states(&copy, &pulls), expected, "{name:?} {ending:?}");
            }
            count += 1;
        }
        let _ = fs::remove_dir_all(&copy);
        assert!(count > 0);
    }
}
