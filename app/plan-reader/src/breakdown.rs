//! Reads how a feature is split into units. The skills own the format of the
//! breakdown, and their script `units.sh` reads it in the same way.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{
    feature_folders, header_field, identifier, is_date, is_identifier, link_rows, plan_file, trim,
    FeatureFolder, LinkKind, Status,
};

/// A feature's units, and where they are built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breakdown {
    /// As "owner/name".
    pub repository: String,
    /// Whether the build has been approved.
    pub go_ahead: bool,
    /// In the order of the table.
    pub units: Vec<PlannedUnit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedUnit {
    pub id: String,
    pub name: String,
    /// The oldest revision of the plan that it may be built from.
    pub needs_revision: u32,
    /// What it waits for: a unit of its own feature such as `WU1`, another feature
    /// such as `GDN-2`, or a unit of that, `GDN-2/WU1`.
    pub waits: Vec<String>,
}

impl Breakdown {
    /// Reads the text of a breakdown. Fails with the reason if something is missing
    /// without which the units can't be told apart or put in order.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let text = text.replace('\r', "");
        let mut repository = None;
        let mut go_ahead = false;
        // Each unit in the table, with what it depends on.
        let mut listed: Vec<(String, String)> = Vec::new();
        let mut names: HashMap<&str, &str> = HashMap::new();
        let mut revisions: HashMap<&str, u32> = HashMap::new();

        let mut in_code = false;
        let mut section = "";
        let mut unit = "";
        let mut table = Table::Heading;
        for line in text.split('\n') {
            let start = line.trim_start_matches([' ', '\t']);
            if start.starts_with("```") || start.starts_with("~~~") {
                in_code = !in_code;
                continue;
            }
            if in_code {
                continue;
            }
            if let Some(heading) = line.strip_prefix("## ") {
                section = trim(heading);
                let (id, rest) = section.split_once([' ', '\t']).unwrap_or((section, ""));
                unit = id;
                names
                    .entry(unit)
                    .or_insert_with(|| trim(rest.trim_start_matches([' ', '\t', '—', '–', '-'])));
                table = Table::Heading;
                continue;
            }
            if section.is_empty() {
                if let Some(found) = line.strip_prefix("- **Repo:**").and_then(repository_in) {
                    repository = Some(found);
                }
                if let Some(rest) = line.strip_prefix("- **Go-ahead:**") {
                    go_ahead |= trim(rest).get(..10).is_some_and(is_date);
                }
            }
            if !start.starts_with('|') {
                continue;
            }
            let cells = cells(start);
            if cells[0] == "Needs revision" && !revisions.contains_key(unit) {
                if let Some(revision) = cells.get(1).and_then(|cell| number(cell)) {
                    revisions.insert(unit, revision);
                }
            }
            if section == "Work Units" {
                table = match table {
                    Table::Heading => {
                        let column = |name: &str| {
                            let same = |cell: &String| cell.eq_ignore_ascii_case(name);
                            cells.iter().rposition(same)
                        };
                        Table::Line(column("ID").zip(column("Depends on")))
                    }
                    Table::Line(columns) => Table::Rows(columns),
                    Table::Rows(columns) => {
                        if let Some((id, waits)) = columns {
                            let cell = |at: usize| cells.get(at).cloned().unwrap_or_default();
                            if !cell(id).is_empty() {
                                listed.push((cell(id), cell(waits)));
                            }
                        }
                        table
                    }
                };
            }
        }

        let repository = repository.ok_or("has no Repo line with <owner>/<name>")?;
        if listed.is_empty() {
            return Err("has no Work Units table with ID and Depends on".into());
        }
        let is_unit = |name: &str| listed.iter().any(|(id, _)| id == name);
        let mut units = Vec::new();
        for (id, depends_on) in &listed {
            let needs_revision = *revisions
                .get(id.as_str())
                .ok_or_else(|| format!("has no Needs revision for {id}"))?;
            let waits: Vec<String> = depends_on
                .split(',')
                .map(trim)
                .filter(|wait| !matches!(*wait, "" | "—" | "-"))
                .map(str::to_owned)
                .collect();
            if let Some(unknown) = waits
                .iter()
                .find(|wait| !is_unit(wait) && other_feature(wait).is_none())
            {
                return Err(format!(
                    "says {id} depends on {unknown}, which is not one of its units"
                ));
            }
            units.push(PlannedUnit {
                name: names.get(id.as_str()).copied().unwrap_or("").to_owned(),
                id: id.clone(),
                needs_revision,
                waits,
            });
        }
        Ok(Self {
            repository: repository.to_owned(),
            go_ahead,
            units,
        })
    }
}

/// Where a table is being read. The columns are those of the ID and of what the
/// unit depends on, if it has both.
#[derive(Clone, Copy)]
enum Table {
    Heading,
    /// The line under the heading.
    Line(Option<(usize, usize)>),
    Rows(Option<(usize, usize)>),
}

/// The cells of a row that starts with `|`, without backticks and asterisks. There
/// is always at least one.
fn cells(row: &str) -> Vec<String> {
    // Stands for a `|` that belongs to the text.
    let row = row.replace("\\|", "\u{1}");
    let row = trim(&row);
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    row.split('|')
        .map(|cell| trim(&cell.replace(['`', '*'], "")).to_owned())
        .collect()
}

fn number(text: &str) -> Option<u32> {
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

/// The identifier of the other feature that a unit waits for.
fn other_feature(wait: &str) -> Option<&str> {
    let (feature, unit) = wait
        .split_once('/')
        .map_or((wait, None), |(feature, unit)| (feature, Some(unit)));
    let is_feature = is_identifier(feature) && !feature.contains("-0");
    let is_unit =
        |unit: &str| !unit.is_empty() && unit.bytes().all(|byte| byte.is_ascii_alphanumeric());
    (is_feature && unit.is_none_or(is_unit)).then_some(feature)
}

fn in_a_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_.-".contains(c)
}

/// The first "owner/name" in a text.
fn repository_in(text: &str) -> Option<&str> {
    text.match_indices('/').find_map(|(slash, _)| {
        let owner = text[..slash].trim_end_matches(in_a_name).len();
        let name = &text[slash + 1..];
        let end = text.len() - name.trim_start_matches(in_a_name).len();
        (owner < slash && end > slash + 1).then(|| &text[owner..end])
    })
}

/// The repository of the first pull request that a text links to.
fn linked_repository(text: &str) -> Option<&str> {
    text.match_indices("github.com/").find_map(|(at, found)| {
        let path = &text[at + found.len()..];
        let (owner, rest) = path.split_once('/')?;
        let (name, rest) = rest.split_once('/')?;
        let is_name = |part: &str| !part.is_empty() && part.chars().all(in_a_name);
        (is_name(owner) && is_name(name) && rest.starts_with("pull/"))
            .then(|| &path[..owner.len() + 1 + name.len()])
    })
}

/// Where the breakdown of a feature is.
fn breakdown_file(folder: &FeatureFolder) -> PathBuf {
    let name = &folder.name;
    folder.path.join(format!("{name} - Task Breakdown.md"))
}

/// Reads the breakdown of a feature. `None` if it has none, and an error with the
/// reason if it can't be used.
pub(crate) fn read(folder: &FeatureFolder) -> Option<Result<Breakdown, String>> {
    match fs::read_to_string(breakdown_file(folder)) {
        Ok(text) => {
            Some(Breakdown::from_text(&text).map_err(|reason| format!("the breakdown {reason}")))
        }
        Err(reason) if reason.kind() == io::ErrorKind::NotFound => None,
        Err(reason) => Some(Err(reason.to_string())),
    }
}

/// The code repository of a dropped feature of which only the record is left.
pub(crate) fn repository_in_record(plan: &str) -> Option<&str> {
    header_field(plan, "Pull requests").and_then(linked_repository)
}

/// The code repositories whose pull requests tell how far the build of the features
/// under `root` is, as "owner/name" in small letters.
///
/// Those are the repositories of the signed-off features, and of the features that
/// an unfinished one waits for. A plan or breakdown that can't be read is passed
/// over. Fails when [`feature_folders`] does.
pub fn code_repositories(root: &Path) -> io::Result<BTreeSet<String>> {
    let features: Vec<_> = feature_folders(root)?
        .into_iter()
        .filter_map(|folder| {
            let plan = fs::read_to_string(plan_file(&folder.path, &folder.name)).ok()?;
            let breakdown = read(&folder);
            Some((folder.name, Status::from_plan(&plan), plan, breakdown))
        })
        .collect();

    let mut repositories = BTreeSet::new();
    let mut waited_for = BTreeSet::new();
    for (_, status, plan, breakdown) in &features {
        if !matches!(status, Status::Draft { .. } | Status::SignedOff { .. }) {
            continue;
        }
        waited_for.extend(
            link_rows(plan)
                .into_iter()
                .filter(|row| matches!(row.kind, LinkKind::Needs | LinkKind::After))
                .map(|row| row.other),
        );
        if let (Status::SignedOff { .. }, Some(Ok(breakdown))) = (status, breakdown) {
            repositories.insert(breakdown.repository.to_ascii_lowercase());
            let waits = breakdown.units.iter().flat_map(|unit| &unit.waits);
            waited_for.extend(waits.filter_map(|wait| other_feature(wait).map(str::to_owned)));
        }
    }
    for (name, status, plan, breakdown) in &features {
        if !identifier(name).is_some_and(|id| waited_for.contains(id)) {
            continue;
        }
        let repository = match (status, breakdown) {
            // Nobody waits for it any more.
            (Status::Shipped { .. }, _) => None,
            (_, Some(breakdown)) => breakdown.as_ref().ok().map(|b| b.repository.as_str()),
            // Only its record is left, which links its pull requests.
            (Status::Dropped { .. }, None) => repository_in_record(plan),
            _ => None,
        };
        repositories.extend(repository.map(str::to_ascii_lowercase));
    }
    Ok(repositories)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{template, TempFolder};

    /// A breakdown with the rows of its table, and a section for each unit.
    fn text(repository: &str, rows: &[(&str, &str)]) -> String {
        let mut text = format!(
            "# Watering: Task Breakdown\n\n- **Repo:** `{repository}` · base `main`\n\
             - **Go-ahead:** 2025-03-14, sam: \"go\"\n\n## Work Units\n\n\
             | ID | After this unit you can… | Tasks | Validated by | Depends on |\n\
             |---|---|---|---|---|\n"
        );
        for (id, waits) in rows {
            text += &format!("| {id} | turn \\| it on | T01 | Agent | {waits} |\n");
        }
        for (id, _) in rows {
            text += &format!(
                "\n## {id} — The tap of {id}\n\n| | |\n|---|---|\n| **Needs revision** | 2 |\n"
            );
        }
        text
    }

    fn unit(id: &str, waits: &[&str]) -> PlannedUnit {
        PlannedUnit {
            id: id.into(),
            name: format!("The tap of {id}"),
            needs_revision: 2,
            waits: waits.iter().map(|wait| wait.to_string()).collect(),
        }
    }

    #[test]
    fn reads_the_units_and_what_they_wait_for() {
        let rows = [
            ("WU1", "—"),
            ("WU2", "WU1"),
            ("WU3", "`WU1`, WU2, GDN-2, HSE-12/WU4"),
            ("WU4", "-"),
        ];
        let text = text("acme/demo", &rows);
        let expected = Breakdown {
            repository: "acme/demo".into(),
            go_ahead: true,
            units: vec![
                unit("WU1", &[]),
                unit("WU2", &["WU1"]),
                unit("WU3", &["WU1", "WU2", "GDN-2", "HSE-12/WU4"]),
                unit("WU4", &[]),
            ],
        };
        assert_eq!(Breakdown::from_text(&text).as_ref(), Ok(&expected));
        let windows = text.replace('\n', "\r\n");
        assert_eq!(Breakdown::from_text(&windows), Ok(expected));
    }

    #[test]
    fn a_go_ahead_needs_a_date() {
        let text = text("acme/demo", &[("WU1", "—")]);
        for (line, expected) in [
            ("- **Go-ahead:** not yet", false),
            ("- **Go-ahead:**", false),
            ("- **Go-ahead:** soon, on 2025-03-14", false),
            ("- **Go-ahead:** 2025-03-14", true),
        ] {
            let text = text.replace("- **Go-ahead:** 2025-03-14, sam: \"go\"", line);
            assert_eq!(Breakdown::from_text(&text).unwrap().go_ahead, expected);
        }
        // Only the header counts.
        let text = text.replace("- **Go-ahead:** 2025-03-14, sam: \"go\"\n", "")
            + "\n- **Go-ahead:** 2025-03-14\n";
        assert!(!Breakdown::from_text(&text).unwrap().go_ahead);
    }

    #[test]
    fn code_blocks_are_passed_over() {
        let mut text = text("acme/demo", &[("WU1", "—")]);
        text.insert_str(0, "```\n- **Repo:** `other/one`\n## Work Units\n```\n");
        let breakdown = Breakdown::from_text(&text).unwrap();
        assert_eq!(breakdown.repository, "acme/demo");
        assert_eq!(breakdown.units, [unit("WU1", &[])]);
    }

    #[test]
    fn says_why_a_breakdown_is_refused() {
        let good = text("acme/demo", &[("WU1", "—"), ("WU2", "WU1")]);
        let refused = |from: &str, to: &str| {
            assert!(good.contains(from), "{from}");
            Breakdown::from_text(&good.replace(from, to)).unwrap_err()
        };
        assert_eq!(
            refused("`acme/demo`", "`demo`"),
            "has no Repo line with <owner>/<name>"
        );
        for (from, to) in [
            ("## Work Units", "## Units"),
            ("| ID |", "| Name |"),
            ("| Depends on |", "| Waits |"),
        ] {
            assert_eq!(
                refused(from, to),
                "has no Work Units table with ID and Depends on"
            );
        }
        for to in ["| Needs revision | - |", ""] {
            assert_eq!(
                refused("| **Needs revision** | 2 |", to),
                "has no Needs revision for WU1"
            );
        }
        for unknown in ["WU9", "WU1-WU2", "GDN-0", "GDN-2/", "gdn-2", "GDN-2/WU 1"] {
            assert_eq!(
                refused("| WU1 |\n", &format!("| {unknown} |\n")),
                format!("says WU2 depends on {unknown}, which is not one of its units")
            );
        }
    }

    /// Fails when the skills start to write a breakdown that isn't understood here.
    #[test]
    fn reads_a_breakdown_made_from_the_templates() {
        let read = |file: &str| fs::read_to_string(template(file)).unwrap();
        // The text of the fenced block after this place.
        let block = |text: &str, after: &str, fence: &str| {
            let rest = &text[text.find(after).unwrap()..];
            let start = rest.find(fence).unwrap();
            let start = start + rest[start..].find('\n').unwrap() + 1;
            let end = rest[start..].find(&format!("\n{fence}")).unwrap();
            rest[start..start + end + 1].to_owned()
        };
        let breakdown = read("task-breakdown.md");
        let header = block(&breakdown, "## `parts/00-header.md`", "```");
        let units = block(&breakdown, "## `parts/10-work-units.md`", "```");
        let row = "| WU1 | water | T01 | Agent | GDN-2/WU3 |\n";
        let section = block(&read("work-unit.md"), "# Template", "````")
            .replace("<WU ID>", "WU1")
            .replace("<outcome-style name>", "The tap opens");
        // Its cell holds an explanation up to the end of the line.
        let at = section.find("| **Needs revision** | ").unwrap();
        let end = at + section[at..].find('\n').unwrap();
        let section = format!(
            "{}| **Needs revision** | 1 |{}",
            &section[..at],
            &section[end..]
        );
        let text = format!("{header}\n{units}{row}\n{section}")
            .replace("<owner>", "acme")
            .replace("<name>", "demo");

        let expected = Breakdown {
            repository: "acme/demo".into(),
            go_ahead: false,
            units: vec![PlannedUnit {
                id: "WU1".into(),
                name: "The tap opens".into(),
                needs_revision: 1,
                waits: vec!["GDN-2/WU3".into()],
            }],
        };
        assert_eq!(Breakdown::from_text(&text).as_ref(), Ok(&expected));
        let approved = text.replace("not yet", "2025-03-14, sam: \"go\"");
        assert!(Breakdown::from_text(&approved).unwrap().go_ahead);
    }

    #[test]
    fn lists_the_repositories_in_use() {
        let root = TempFolder::new();
        let add = |name: &str, status: &str, rows: &str, breakdown: Option<String>| {
            let folder = format!("Garden/{name}/{name}");
            let plan = format!("- **Status:** {status}\n\n## Other Features\n\n{rows}\n");
            root.write(&format!("{folder} - Tech Plan.md"), plan.as_bytes());
            if let Some(text) = breakdown {
                root.write(&format!("{folder} - Task Breakdown.md"), text.as_bytes());
            }
        };
        let split = |repository: &str, waits: &str| Some(text(repository, &[("WU1", waits)]));
        let repositories = || code_repositories(&root.0).unwrap();
        assert!(repositories().is_empty());

        // Signed off, with and without a breakdown that can be read.
        add("Seeds", "Signed off", "", split("Acme/Seeds", "—"));
        add("GDN-1 Beds", "Signed off", "", None);
        add("GDN-2 Paths", "Signed off", "", Some("nothing".into()));
        // Nobody waits for these.
        add("GDN-3 Shed", "Draft", "", split("acme/shed", "—"));
        add("GDN-4 Fence", "Dropped", "", split("acme/fence", "—"));
        assert_eq!(repositories(), ["acme/seeds".to_owned()].into());

        // A unit waits for one, and rows of plans for others.
        add("GDN-5 Pond", "Draft", "", split("acme/pond", "—"));
        add(
            "GDN-6 Frogs",
            "Signed off",
            "",
            split("acme/seeds", "GDN-5/WU1"),
        );
        add(
            "GDN-7 Tools",
            "Dropped 2025-03-14",
            "",
            split("acme/tools", "—"),
        );
        add("GDN-8 Lamps", "Unclear", "", split("acme/lamps", "—"));
        add(
            "GDN-9 Bench",
            "Shipped 2025-03-14",
            "",
            split("acme/bench", "—"),
        );
        let rows = "| GDN-3 | beside | `a.md` |\n| GDN-7 | needs | x |\n\
                    | GDN-8 | after | `b.md` |\n| GDN-9 | needs | x |";
        add("GDN-10 Party", "Draft", rows, None);
        // What a finished feature waited for doesn't count.
        add("GDN-11 Lawn", "Shipped", "| GDN-4 | needs | x |", None);
        let expected = ["acme/lamps", "acme/pond", "acme/seeds", "acme/tools"];
        assert_eq!(repositories(), expected.map(str::to_owned).into());
    }

    #[test]
    fn a_record_of_a_dropped_feature_names_its_repository() {
        let root = TempFolder::new();
        let plan = "- **Status:** Draft\n\n## Other Features\n| GDN-2 | needs | x |\n";
        root.write(
            "Garden/GDN-1 Beds/GDN-1 Beds - Tech Plan.md",
            plan.as_bytes(),
        );
        let with_links = |links: &str| {
            let record = format!("- **Status:** Dropped 2025-03-14\n\n{links}\n");
            root.write(
                "Garden/GDN-2 Paths/GDN-2 Paths - Tech Plan.md",
                record.as_bytes(),
            );
            code_repositories(&root.0).unwrap()
        };
        let links = "- **Pull requests:** [the docs](https://github.com/acme/docs), \
                     [#4](https://github.com/Acme/Paths/pull/4), \
                     [#5](https://github.com/acme/other/pull/5)";
        assert_eq!(with_links(links), ["acme/paths".to_owned()].into());
        for none in [
            "- **Pull requests:** none",
            "",
            "## Old\n- **Pull requests:** https://github.com/acme/paths/pull/4",
        ] {
            assert!(with_links(none).is_empty(), "{none}");
        }
    }
}
