//! Finds the pages of Claude Projects that a text links. Only addresses in exactly the
//! form of Claude's own links count, because other people write such texts too. This is
//! the only place that knows the form.

const PROJECTS: &str = "https://claude.ai/code/project/";

/// The Claude Project that a plan names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeProject {
    pub name: String,
    pub address: String,
    /// The page of the thread that plans the feature.
    pub planning_thread: Option<String>,
}

/// From the text after "Claude Project:" in a plan's header.
pub(crate) fn project(line: &str) -> Option<ClaudeProject> {
    let (name, rest) = line.strip_prefix('[')?.split_once("](")?;
    let (address, rest) = rest.split_once(')')?;
    let own = Page::whole(address).filter(|page| !page.is_thread)?;
    let thread = rest
        .split_once("](")
        .and_then(|(_, rest)| rest.split_once(')'))
        .and_then(|(address, _)| Page::whole(address))
        .filter(|page| page.is_thread && page.project == own.project);
    Some(ClaudeProject {
        name: name.to_owned(),
        address: own.address.to_owned(),
        planning_thread: thread.map(|page| page.address.to_owned()),
    })
}

/// The first address of a thread in a text.
pub(crate) fn thread_in(text: &str) -> Option<String> {
    text.match_indices(PROJECTS)
        .filter_map(|(at, _)| Page::at_start(&text[at..]))
        .find(|page| page.is_thread)
        .map(|page| page.address.to_owned())
}

/// The page of a project, or of a thread in it.
struct Page<'a> {
    address: &'a str,
    /// The ID of the project.
    project: &'a str,
    is_thread: bool,
}

impl<'a> Page<'a> {
    /// The page whose address this is, with nothing before or after it.
    fn whole(address: &'a str) -> Option<Self> {
        Self::at_start(address).filter(|page| page.address == address)
    }

    /// The page whose address the text starts with. That ends at the first character
    /// that can't belong to it.
    fn at_start(text: &'a str) -> Option<Self> {
        let (project, after) = id(text.strip_prefix(PROJECTS)?)?;
        let thread = after.strip_prefix("?thread=").and_then(id);
        let after = thread.map_or(after, |(_, after)| after);
        Some(Self {
            address: &text[..text.len() - after.len()],
            project,
            is_thread: thread.is_some(),
        })
    }
}

/// The ID that a text starts with, and the text after it.
fn id(text: &str) -> Option<(&str, &str)> {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-')))
        .unwrap_or(text.len());
    (end > 0).then(|| text.split_at(end))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{template, TempFolder};
    use crate::{read_plans, PullRequests};

    const PROJECT: &str = "https://claude.ai/code/project/chan_1";
    const THREAD: &str = "https://claude.ai/code/project/chan_1?thread=cmsg_1";

    fn garden(planning_thread: Option<&str>) -> Option<ClaudeProject> {
        Some(ClaudeProject {
            name: "Garden".into(),
            address: PROJECT.into(),
            planning_thread: planning_thread.map(str::to_owned),
        })
    }

    /// What is read from a plan with this status and these lines after it.
    fn in_plan(status: &str, more: &str) -> Option<ClaudeProject> {
        let root = TempFolder::new();
        let text = format!("# Beds\n\n- **Status:** {status}\n{more}\n");
        root.write("Garden/Beds/Beds - Tech Plan.md", text.as_bytes());
        let mut projects = read_plans(&root.0, &PullRequests::new()).unwrap();
        projects.remove(0).features.remove(0).claude
    }

    /// Fails when the skills start to write the line in a form that isn't understood here.
    #[test]
    fn reads_the_line_in_the_plan_template() {
        let text = std::fs::read_to_string(template("tech-plan.md")).unwrap();
        let lines: Vec<String> = text
            .lines()
            .filter(|line| line.starts_with("- **Claude Project:**"))
            .map(|line| {
                line.replace("<name>", "Garden")
                    .replace("?thread=<id>", "?thread=cmsg_1")
                    .replace("<id>", "chan_1")
            })
            .collect();
        assert_eq!(lines.len(), 2);
        for line in lines {
            for status in ["Draft · **Stage:** Scope", "Signed off 2025-03-14"] {
                assert_eq!(in_plan(status, &line), garden(Some(THREAD)), "{line}");
            }
        }
    }

    #[test]
    fn only_the_header_of_an_unfinished_plan_names_a_project() {
        let line = format!("- **Claude Project:** [Garden]({PROJECT})");
        assert_eq!(in_plan("Draft", &line), garden(None));
        assert_eq!(in_plan("Draft", ""), None);
        assert_eq!(in_plan("Draft", &format!("\n## Notes\n{line}")), None);
        for status in ["Shipped 2025-03-14", "Dropped 2025-03-14", "Paused"] {
            assert_eq!(in_plan(status, &line), None, "{status}");
        }
    }

    #[test]
    fn refuses_a_project_whose_address_has_another_form() {
        for address in [
            "",
            "http://claude.ai/code/project/chan_1",
            "https://claude.example/code/project/chan_1",
            "https://claude.ai.example/code/project/chan_1",
            "https://claude.ai/code/chan_1",
            "https://claude.ai/code/project/",
            "https://claude.ai/code/project/chan_1/",
            "https://claude.ai/code/project/chan_1#top",
            "https://claude.ai/code/project/chan_1?tab=2",
            "https://claude.ai/code/project/chan_1?thread=",
            "https://claude.ai/code/project/chän",
            " https://claude.ai/code/project/chan_1",
            THREAD,
        ] {
            assert_eq!(project(&format!("[Garden]({address})")), None, "{address}");
        }
        for line in [
            "",
            PROJECT,
            "Garden",
            "[Garden]",
            "[Garden](https://claude.ai",
        ] {
            assert_eq!(project(line), None, "{line}");
        }
    }

    #[test]
    fn leaves_out_only_a_planning_thread_that_does_not_fit() {
        let line = |thread: &str| {
            project(&format!(
                "[Garden]({PROJECT}) · [planning thread]({thread})"
            ))
        };
        assert_eq!(line(THREAD), garden(Some(THREAD)));
        for thread in [
            PROJECT,
            "https://claude.ai/code/project/chan_2?thread=cmsg_1",
            "http://claude.ai/code/project/chan_1?thread=cmsg_1",
            "https://claude.ai/code/project/chan_1?thread=cmsg_1&more=1",
            "https://claude.ai/code/project/chan_1?thread=cmsg_1/2",
        ] {
            assert_eq!(line(thread), garden(None), "{thread}");
        }
    }

    #[test]
    fn finds_the_first_thread_in_a_text() {
        let text = format!("See {PROJECT}, {THREAD}. And {PROJECT}?thread=cmsg_2");
        assert_eq!(thread_in(&text).as_deref(), Some(THREAD));
        for text in [
            "",
            "No link",
            PROJECT,
            "http://claude.ai/code/project/chan_1?thread=cmsg_1",
            "https://claude.example/code/project/chan_1?thread=cmsg_1",
            "https://claude.ai/code/project/chan_1/?thread=cmsg_1",
        ] {
            assert_eq!(thread_in(text), None, "{text}");
        }
    }
}
