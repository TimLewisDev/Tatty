//! What the app knows about a pull request, and what its description says about
//! the unit it builds. The skills own the format of the description, and their
//! script `units.sh` reads it in the same way.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{claude, trim};

/// The pull requests of each repository, by its name as "owner/name" in small
/// letters.
pub type PullRequests = BTreeMap<String, RepositoryPulls>;

/// The pull requests of one repository that name a unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryPulls {
    /// When they were got, in seconds since 1970.
    pub got: u64,
    pub pulls: Vec<PullRequest>,
    /// Whether the last try to get them went well.
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub number: u64,
    pub state: PullState,
    pub draft: bool,
    /// Its page on GitHub.
    pub address: String,
    pub from_fork: bool,
    /// Whether GitHub merges it once its checks pass.
    pub merges_by_itself: bool,
    /// Its last commit.
    pub head: String,
    /// When it last changed, as GitHub writes it.
    pub updated: String,
    pub claims: Vec<Claim>,
    /// The boxes under "For you to check" that aren't ticked.
    pub left: Vec<String>,
    /// The page of the thread that builds it.
    pub thread: Option<String>,
    /// Only known while it is open.
    pub checks: Checks,
    /// Only known while it is open and no draft.
    pub conflict: Conflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PullState {
    Open,
    Merged,
    Closed,
}

/// The unit that a pull request says it builds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Claim {
    /// Its identifier, or "project/folder" for one without.
    pub feature: String,
    pub unit: String,
    /// The revision of the plan that it is built from.
    pub revision: u32,
}

/// How GitHub's checks of the last commit went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Checks {
    None,
    Running,
    Passed,
    /// With the names of the failed ones.
    Failed(Vec<String>),
}

/// Whether the pull request conflicts with its base branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Conflict {
    No,
    Yes,
    Unknown,
}

/// What the description of a pull request says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    /// The units that it names.
    pub claims: Vec<Claim>,
    /// The text of each box under "For you to check" that isn't ticked.
    pub left: Vec<String>,
    /// The first thread of a Claude Project that it links.
    pub thread: Option<String>,
}

pub fn read_description(text: &str) -> Description {
    let mut claims: Vec<Claim> = Vec::new();
    let mut left = Vec::new();
    let mut to_check = false;
    for line in text.replace('\r', "").split('\n').map(trim) {
        if line.starts_with("# ") || line.starts_with("## ") {
            to_check = line
                .strip_prefix("## For you to check")
                .is_some_and(|rest| rest.chars().all(|c| " \t#".contains(c)));
        } else if let Some(text) = line.strip_prefix("- [ ]").filter(|_| to_check) {
            left.push(trim(text).replace('\t', " "));
        }
        // The first of two labels for the same unit counts.
        claims.extend(claim(line).filter(|new| {
            !claims
                .iter()
                .any(|claim| (&claim.feature, &claim.unit) == (&new.feature, &new.unit))
        }));
    }
    Description {
        claims,
        left,
        thread: claude::thread_in(text),
    }
}

fn claim(line: &str) -> Option<Claim> {
    // The name of a feature may hold spaces, so the last two words are the unit
    // and the revision.
    let (rest, revision) = line.strip_prefix("Tatty-Unit: ")?.rsplit_once(' ')?;
    let revision = revision.strip_prefix('r')?;
    if revision.is_empty() || !revision.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let (feature, unit) = rest.rsplit_once(' ')?;
    let feature = trim(feature);
    (!feature.is_empty() && !unit.is_empty()).then(|| Claim {
        feature: feature.to_owned(),
        unit: unit.to_owned(),
        // Only a number that is too large fails.
        revision: revision.parse().unwrap_or(u32::MAX),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(feature: &str, unit: &str, revision: u32) -> Claim {
        Claim {
            feature: feature.into(),
            unit: unit.into(),
            revision,
        }
    }

    fn claims(text: &str) -> Vec<Claim> {
        read_description(text).claims
    }

    #[test]
    fn reads_labels_by_identifier_and_by_folder() {
        assert_eq!(
            claims("Text.\n\nTatty-Unit: GDN-4 WU2 r3\n  Tatty-Unit: Garden/Seed list WU1 r1 \n"),
            [
                claim("GDN-4", "WU2", 3),
                claim("Garden/Seed list", "WU1", 1)
            ]
        );
    }

    #[test]
    fn the_first_label_for_a_unit_counts() {
        assert_eq!(
            claims("Tatty-Unit: GDN-4 WU2 r3\nTatty-Unit: GDN-4 WU2 r4\nTatty-Unit: GDN-4 WU3 r4"),
            [claim("GDN-4", "WU2", 3), claim("GDN-4", "WU3", 4)]
        );
    }

    #[test]
    fn passes_over_what_is_no_label() {
        for text in [
            "",
            "It says Tatty-Unit: GDN-4 WU2 r1",
            "- Tatty-Unit: GDN-4 WU2 r1",
            "`Tatty-Unit: GDN-4 WU2 r1`",
            "Tatty-Unit: GDN-4 WU2",
            "Tatty-Unit: GDN-4 WU2 1",
            "Tatty-Unit: GDN-4 WU2 r",
            "Tatty-Unit: GDN-4 WU2 r1.",
            "Tatty-Unit: GDN-4 WU2  r1",
            "Tatty-Unit: WU2 r1",
        ] {
            assert_eq!(claims(text), [], "{text}");
        }
    }

    #[test]
    fn reads_the_boxes_left_under_the_heading() {
        let text = "\
            ## Checked by Claude\n\
            - [ ] Not one of yours\n\
            ## For you to check ##\n\
            - [x] The gate opens\n\
            - [ ] The gate closes → it\tclicks\n  1. Push it\n  - [ ] The lamp is on\n\
            ### More\n\
            - [ ] The tap drips\n\
            ## For you to check later\n\
            - [ ] Not this one\n\
            ## For you to check\n\
            - [ ] The hose fits\n\
            # Notes\n\
            - [ ] Not a check\n";
        let left = [
            "The gate closes → it clicks",
            "The lamp is on",
            "The tap drips",
            "The hose fits",
        ];
        assert_eq!(read_description(text).left, left);
    }

    #[test]
    fn reads_windows_line_endings() {
        let text = "Tatty-Unit: GDN-4 WU2 r3\r\n\r\n## For you to check\r\n\r\n- [ ] It rains\r\n";
        assert_eq!(
            read_description(text),
            Description {
                claims: vec![claim("GDN-4", "WU2", 3)],
                left: vec!["It rains".into()],
                thread: None,
            }
        );
    }

    #[test]
    fn reads_the_thread_in_the_line_of_claude_projects() {
        let thread = "https://claude.ai/code/project/chan_1?thread=cmsg_1";
        let label = "Tatty-Unit: GDN-4 WU2 r3";
        let text = format!("_Requested by **Sam** · [project thread]({thread})_\n\n{label}\n");
        let description = read_description(&text);
        assert_eq!(description.thread.as_deref(), Some(thread));
        assert_eq!(description.claims, [claim("GDN-4", "WU2", 3)]);
        assert_eq!(read_description(label).thread, None);
    }
}
