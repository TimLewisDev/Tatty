//! Finds the short codes in a feature's documents, such as R12: what each one
//! says, and where it is used. What counts as a code, and which document defines
//! it, is the same as in the skills' `ids.sh`.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use serde::Serialize;

use crate::documents::{plain, Content, Document, Inline, Item, Part, Row};

/// How a code can start, and the document that says what such a code means. The
/// same code in another document only refers to it.
const KINDS: [(&str, &str); 11] = [
    ("R", "Tech Plan"),
    ("A", "Tech Plan"),
    ("S", "Tech Plan"),
    ("C", "Tech Plan"),
    ("CD", "Tech Plan"),
    ("NB", "Tech Plan"),
    ("§", "Tech Plan"),
    ("P", "Tech Proposals"),
    ("CH", "Challenges"),
    ("WU", "Task Breakdown"),
    ("T", "Task Breakdown"),
];

/// What a code stands for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Definition {
    /// The title of the document it is in.
    pub document: String,
    /// The anchor of the heading, or the `place` of the item or row.
    pub place: String,
    pub says: Says,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Says {
    Text {
        text: Vec<Inline>,
    },
    /// The row's other cells, each with the heading of its column.
    Row {
        cells: Vec<(String, Vec<Inline>)>,
    },
    /// The title of the section, with the code if it starts with it.
    Section {
        title: Vec<Inline>,
    },
}

/// Finds what each code says, and marks the codes in the documents that lead
/// there.
pub(crate) fn find_codes(documents: &mut [Document]) -> BTreeMap<String, Definition> {
    let mut codes = BTreeMap::new();
    // The rows wait, because a heading or an item goes before any of them.
    for look in [define_by_heading_or_item, define_by_row] {
        for document in documents.iter_mut() {
            if let Content::Parts { parts } = &mut document.content {
                look(parts, &document.title, &mut codes);
            }
        }
    }
    let defined: BTreeSet<String> = codes.keys().cloned().collect();
    for document in documents {
        if let Content::Parts { parts } = &mut document.content {
            cite_in_parts(parts, &document.title, &codes, &defined);
        }
    }
    for definition in codes.values_mut() {
        match &mut definition.says {
            Says::Text { text } => cite(text, &defined, false),
            Says::Row { cells } => {
                for (_, cell) in cells {
                    cite(cell, &defined, false);
                }
            }
            Says::Section { title } => cite(title, &defined, true),
        }
    }
    codes
}

/// Adds a definition if its document may define the code and nothing did so
/// before. Says whether it was added.
fn define(
    codes: &mut BTreeMap<String, Definition>,
    code: &str,
    document: &str,
    place: &str,
    says: impl FnOnce() -> Says,
) -> bool {
    let kind = code
        .trim_end_matches(|letter: char| letter.is_ascii_digit() || letter.is_ascii_lowercase());
    if !KINDS.contains(&(kind, document)) {
        return false;
    }
    match codes.entry(code.to_owned()) {
        Entry::Occupied(_) => false,
        Entry::Vacant(entry) => {
            entry.insert(Definition {
                document: document.to_owned(),
                place: place.to_owned(),
                says: says(),
            });
            true
        }
    }
}

fn define_by_heading_or_item(
    parts: &mut [Part],
    document: &str,
    codes: &mut BTreeMap<String, Definition>,
) {
    for part in parts {
        match part {
            Part::Heading { anchor, text, .. } => {
                if let Some(code) = code_of_heading(text) {
                    define(codes, &code, document, anchor, || Says::Section {
                        title: text.clone(),
                    });
                }
            }
            Part::List { items, .. } => {
                for item in items {
                    if let Some((code, text)) = code_of_item(item) {
                        if define(codes, &code, document, &code, || Says::Text { text }) {
                            item.place = Some(code);
                        }
                    }
                    define_by_heading_or_item(&mut item.parts, document, codes);
                }
            }
            Part::Quote { parts } => define_by_heading_or_item(parts, document, codes),
            _ => {}
        }
    }
}

fn define_by_row(parts: &mut [Part], document: &str, codes: &mut BTreeMap<String, Definition>) {
    for part in parts {
        match part {
            Part::Table { head, rows } => {
                for row in rows {
                    let Some(code) = code_of_row(row) else {
                        continue;
                    };
                    let says = || Says::Row {
                        cells: head
                            .iter()
                            .map(|heading| plain(heading))
                            .zip(row.cells.iter().cloned())
                            .skip(1)
                            .collect(),
                    };
                    if define(codes, &code, document, &code, says) {
                        row.place = Some(code);
                    }
                }
            }
            Part::List { items, .. } => {
                for item in items {
                    define_by_row(&mut item.parts, document, codes);
                }
            }
            Part::Quote { parts } => define_by_row(parts, document, codes),
            _ => {}
        }
    }
}

/// The code that a heading starts with, as in "§2. The pump".
fn code_of_heading(heading: &[Inline]) -> Option<String> {
    let words = plain(heading);
    let (code, rest) = words.split_at(code_at_start(&words)?);
    let ends = rest.is_empty() || rest.starts_with(['.', ':']) || starts_with_space(rest);
    ends.then(|| code.to_owned())
}

/// The code that an item starts with in bold, and its first paragraph without
/// that code. The bold text can go on after a colon or with a bracket, but not
/// with more codes, as in "**R1–R3**".
fn code_of_item(item: &Item) -> Option<(String, Vec<Inline>)> {
    let Some(Part::Paragraph { text }) = item.parts.first() else {
        return None;
    };
    let (Inline::Strong { of: bold }, after) = text.split_first()? else {
        return None;
    };
    let (Inline::Text { text: words }, more_bold) = bold.split_first()? else {
        return None;
    };
    let (code, rest) = words.split_at(code_at_start(words)?);
    let ends = if rest.is_empty() && more_bold.is_empty() {
        match after.first() {
            Some(Inline::Text { text }) => text.starts_with([':', ',']) || starts_with_space(text),
            Some(Inline::Break) | None => true,
            Some(_) => false,
        }
    } else {
        rest.starts_with(':') || rest.starts_with(" (")
    };
    // The skills write a step of the plan only as a heading.
    if !ends || code.starts_with('§') {
        return None;
    }
    let mut bold = bold.clone();
    bold[0] = Inline::Text { text: rest.into() };
    trim_start(&mut bold);
    let mut says = after.to_vec();
    if bold.is_empty() {
        trim_start(&mut says);
    } else {
        says.insert(0, Inline::Strong { of: bold });
    }
    Some((code.to_owned(), says))
}

/// The code that is all of a row's first cell.
fn code_of_row(row: &Row) -> Option<String> {
    let words = only_text(row.cells.first()?)?;
    // As for an item.
    (code_at_start(words) == Some(words.len()) && !words.starts_with('§')).then(|| words.to_owned())
}

/// Takes away what stood between a code and what it says.
fn trim_start(line: &mut Vec<Inline>) {
    while let Some(first) = line.first_mut() {
        match first {
            Inline::Text { text } => {
                let rest = text.trim_start_matches(|letter: char| {
                    letter.is_whitespace() || matches!(letter, ':' | ',')
                });
                if !rest.is_empty() {
                    *text = rest.to_owned();
                    return;
                }
            }
            Inline::Break => {}
            _ => return,
        }
        line.remove(0);
    }
}

fn starts_with_space(text: &str) -> bool {
    text.starts_with(char::is_whitespace)
}

/// Marks the codes in the parts of the document called `title`.
fn cite_in_parts(
    parts: &mut [Part],
    title: &str,
    codes: &BTreeMap<String, Definition>,
    defined: &BTreeSet<String>,
) {
    for part in parts {
        match part {
            Part::Heading { anchor, text, .. } => {
                let defines = code_of_heading(text)
                    .and_then(|code| codes.get(&code))
                    .is_some_and(|found| found.document == title && found.place == *anchor);
                cite(text, defined, defines);
            }
            Part::Paragraph { text } => cite(text, defined, false),
            Part::List { items, .. } => {
                for item in items {
                    // The paragraph that defines the item's own code comes first.
                    let mut done = 0;
                    if let (Some(_), Some(Part::Paragraph { text })) =
                        (&item.place, item.parts.first_mut())
                    {
                        cite(text, defined, true);
                        done = 1;
                    }
                    cite_in_parts(&mut item.parts[done..], title, codes, defined);
                }
            }
            Part::Table { head, rows } => {
                for cell in head {
                    cite(cell, defined, false);
                }
                for row in rows {
                    let defines = row.place.is_some();
                    for (column, cell) in row.cells.iter_mut().enumerate() {
                        cite(cell, defined, defines && column == 0);
                    }
                }
            }
            Part::Quote { parts } => cite_in_parts(parts, title, codes, defined),
            Part::Code { .. } | Part::Line => {}
        }
    }
}

/// Marks the codes in a line. If the line `defines` the code that it starts
/// with, that one is left alone.
fn cite(line: &mut Vec<Inline>, defined: &BTreeSet<String>, mut defines: bool) {
    cite_after_own(line, defined, &mut defines);
}

/// `own` is whether the code that the line defines is still to come.
fn cite_after_own(line: &mut Vec<Inline>, defined: &BTreeSet<String>, own: &mut bool) {
    for inline in std::mem::take(line) {
        // The first piece that isn't a wrapping holds the line's own code.
        let is_own = match &inline {
            Inline::Text { .. } | Inline::Code { .. } | Inline::Link { .. } => std::mem::take(own),
            _ => false,
        };
        match inline {
            Inline::Text { text } => cite_in_text(&text, defined, is_own, line),
            Inline::Code { text } if !is_own && defined.contains(text.trim()) => {
                line.push(Inline::Cite {
                    code: text.trim().to_owned(),
                    set_as_code: true,
                });
            }
            Inline::Link { of, .. } if !is_own && is_defined_code(&of, defined) => {
                let mut of = of;
                cite(&mut of, defined, false);
                line.append(&mut of);
            }
            Inline::Strong { mut of } => {
                cite_after_own(&mut of, defined, own);
                line.push(Inline::Strong { of });
            }
            Inline::Emphasis { mut of } => {
                cite_after_own(&mut of, defined, own);
                line.push(Inline::Emphasis { of });
            }
            Inline::Struck { mut of } => {
                cite_after_own(&mut of, defined, own);
                line.push(Inline::Struck { of });
            }
            other => line.push(other),
        }
    }
}

/// Whether a link's text is one code that is defined, and nothing else.
fn is_defined_code(line: &[Inline], defined: &BTreeSet<String>) -> bool {
    only_text(line).is_some_and(|words| defined.contains(words))
}

/// Cuts a text into the codes in it and the text around them, and adds them to
/// `line`.
fn cite_in_text(text: &str, defined: &BTreeSet<String>, own: bool, line: &mut Vec<Inline>) {
    // What is before `done` is in `line` already.
    let mut done = 0;
    for found in codes_in(text) {
        let code = &text[found.clone()];
        if (own && found.start == 0) || !defined.contains(code) {
            continue;
        }
        if done < found.start {
            line.push(Inline::Text {
                text: text[done..found.start].into(),
            });
        }
        line.push(Inline::Cite {
            code: code.into(),
            set_as_code: false,
        });
        done = found.end;
    }
    if done < text.len() {
        line.push(Inline::Text {
            text: text[done..].into(),
        });
    }
}

/// The text of a line that is a single piece, whatever it looks like.
fn only_text(line: &[Inline]) -> Option<&str> {
    match line {
        [Inline::Text { text } | Inline::Code { text }] => Some(text.trim()),
        [Inline::Strong { of } | Inline::Emphasis { of } | Inline::Struck { of }] => only_text(of),
        _ => None,
    }
}

/// Where the codes in a text are, whether something defines them or not.
fn codes_in(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut before = None;
    for (at, letter) in text.char_indices() {
        if letter == '§' || !before.is_some_and(is_in_word) {
            if let Some(length) = code_at_start(&text[at..]) {
                found.push(at..at + length);
            }
        }
        before = Some(letter);
    }
    found
}

/// How long the code is that a text starts with: how its kind is written, a
/// number, and at most one small letter.
fn code_at_start(text: &str) -> Option<usize> {
    let after_digits = KINDS.iter().find_map(|(kind, _)| {
        let number = text.strip_prefix(kind)?;
        let rest = number.trim_start_matches(|letter: char| letter.is_ascii_digit());
        (rest.len() < number.len()).then_some(rest)
    })?;
    let rest = after_digits
        .strip_prefix(|letter: char| letter.is_ascii_lowercase())
        .unwrap_or(after_digits);
    (!rest.starts_with(is_in_word)).then(|| text.len() - rest.len())
}

fn is_in_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::documents::{read_feature, FeatureDocuments, Target};
    use crate::tests::TempFolder;

    /// Reads the documents of a feature, each given as its title and its text.
    fn read(documents: &[(&str, &str)]) -> FeatureDocuments {
        let root = TempFolder::new();
        for (title, text) in documents {
            let file = format!("Garden/Watering/Watering - {title}.md");
            root.write(&file, text.as_bytes());
        }
        read_feature(&root.0, "Garden", "Watering")
            .unwrap()
            .unwrap()
    }

    fn parts(document: &Document) -> &[Part] {
        match &document.content {
            Content::Parts { parts } => parts,
            Content::Unreadable { reason } => panic!("{reason}"),
        }
    }

    fn text(text: &str) -> Inline {
        Inline::Text { text: text.into() }
    }

    fn code(text: &str) -> Inline {
        Inline::Code { text: text.into() }
    }

    fn strong(of: Vec<Inline>) -> Inline {
        Inline::Strong { of }
    }

    fn cited(code: &str) -> Inline {
        Inline::Cite {
            code: code.into(),
            set_as_code: false,
        }
    }

    fn cited_as_code(code: &str) -> Inline {
        Inline::Cite {
            code: code.into(),
            set_as_code: true,
        }
    }

    fn definition(document: &str, place: &str, says: Says) -> Definition {
        Definition {
            document: document.into(),
            place: place.into(),
            says,
        }
    }

    fn says_text(of: &str) -> Says {
        Says::Text {
            text: vec![text(of)],
        }
    }

    /// A line of a document beside a plan that defines R1, R2, R3 and §1.
    fn line(markdown: &str) -> Vec<Inline> {
        let plan = "- **R1:** dry\n- **R2:** wet\n- **R3:** cold\n\n## §1. Dig\n";
        let read = read(&[("Tech Plan", plan), ("Notes", markdown)]);
        match parts(&read.documents[1]) {
            [Part::Paragraph { text }] => text.clone(),
            other => panic!("not one paragraph: {other:?}"),
        }
    }

    #[test]
    fn an_item_defines_a_code() {
        let read = read(&[(
            "Tech Plan",
            "- **R1:** Water *daily*. ^r1\n  - Why: heat\n- [ ] **A2** Use a pump\n- **S3 (later):** Rain\n- **C4b**: Quiet\n",
        )]);
        let expected = [
            ("A2", says_text("Use a pump")),
            ("C4b", says_text("Quiet")),
            (
                "R1",
                Says::Text {
                    text: vec![
                        text("Water "),
                        Inline::Emphasis {
                            of: vec![text("daily")],
                        },
                        text("."),
                    ],
                },
            ),
            (
                "S3",
                Says::Text {
                    text: vec![strong(vec![text("(later):")]), text(" Rain")],
                },
            ),
        ]
        .map(|(code, says)| (code.to_owned(), definition("Tech Plan", code, says)));
        assert_eq!(read.codes, BTreeMap::from(expected));
        let Part::List { items, .. } = &parts(&read.documents[0])[0] else {
            panic!("the plan is a list");
        };
        let places: Vec<_> = items.iter().map(|item| item.place.as_deref()).collect();
        assert_eq!(places, [Some("R1"), Some("A2"), Some("S3"), Some("C4b")]);
        // The code at the start of its own definition isn't a cite.
        assert_eq!(
            items[0].parts[0],
            Part::Paragraph {
                text: vec![
                    strong(vec![text("R1:")]),
                    text(" Water "),
                    Inline::Emphasis {
                        of: vec![text("daily")]
                    },
                    text("."),
                ]
            }
        );
    }

    #[test]
    fn a_row_defines_a_code() {
        let table = "| # | Item | |\n|---|---|---|\n| CD1 | Which *pump* | small |\n| **NB2** | Hose | |\n| NB3, NB4 | Tap | |\n";
        let read = read(&[("Tech Plan", table)]);
        let expected = [
            (
                "CD1",
                vec![
                    text("Which "),
                    Inline::Emphasis {
                        of: vec![text("pump")],
                    },
                ],
                vec![text("small")],
            ),
            ("NB2", vec![text("Hose")], vec![]),
        ]
        .map(|(code, item, last)| {
            let cells = vec![("Item".to_owned(), item), (String::new(), last)];
            (
                code.to_owned(),
                definition("Tech Plan", code, Says::Row { cells }),
            )
        });
        assert_eq!(read.codes, BTreeMap::from(expected));
        let Part::Table { rows, .. } = &parts(&read.documents[0])[0] else {
            panic!("the plan is a table");
        };
        let places: Vec<_> = rows.iter().map(|row| row.place.as_deref()).collect();
        assert_eq!(places, [Some("CD1"), Some("NB2"), None]);
        assert_eq!(rows[0].cells[0], [text("CD1")]);
    }

    #[test]
    fn a_section_defines_a_code() {
        let read = read(&[
            ("Tech Plan", "### §2. The pump\n"),
            ("Tech Proposals", "## P1 — Which pump?\n"),
            ("Challenges", "### CH3: Frost\n"),
            ("Task Breakdown", "## WU4 — Dig\n\n### T05\n"),
        ]);
        let expected = [
            ("§2", "Tech Plan", "2-the-pump", "§2. The pump"),
            ("P1", "Tech Proposals", "p1--which-pump", "P1 — Which pump?"),
            ("CH3", "Challenges", "ch3-frost", "CH3: Frost"),
            ("WU4", "Task Breakdown", "wu4--dig", "WU4 — Dig"),
            ("T05", "Task Breakdown", "t05", "T05"),
        ]
        .map(|(code, document, place, title)| {
            let title = vec![text(title)];
            (
                code.to_owned(),
                definition(document, place, Says::Section { title }),
            )
        });
        assert_eq!(read.codes, BTreeMap::from(expected));
    }

    #[test]
    fn a_heading_or_an_item_goes_before_a_row() {
        let table = "| ID | Task |\n|---|---|\n| T1 | row |\n| T2 | row |\n\n";
        let read = read(&[(
            "Task Breakdown",
            &format!("{table}## T1 — Dig\n\n- **T2:** Plant\n"),
        )]);
        assert_eq!(read.codes["T1"].place, "t1--dig");
        assert_eq!(read.codes["T2"].says, says_text("Plant"));
        // So the codes in the table lead to what goes before them.
        let Part::Table { rows, .. } = &parts(&read.documents[0])[0] else {
            panic!("a table comes first");
        };
        assert_eq!(rows[0].cells[0], [cited("T1")]);
        assert_eq!(rows[1].cells[0], [cited("T2")]);
        assert!(rows.iter().all(|row| row.place.is_none()));
    }

    #[test]
    fn otherwise_the_first_definition_counts() {
        let read = read(&[("Tech Plan", "- **R1:** dry\n- **R1:** wet\n\n## R1 again\n")]);
        assert_eq!(read.codes["R1"].says, says_text("dry"));
        let [Part::List { items, .. }, Part::Heading { text: heading, .. }] =
            parts(&read.documents[0])
        else {
            panic!("a list and a heading");
        };
        assert_eq!(items[1].place, None);
        assert_eq!(heading, &[cited("R1"), text(" again")]);
    }

    #[test]
    fn a_code_counts_only_in_the_document_that_owns_its_kind() {
        let every_kind = "R1 A1 S1 C1 CD1 NB1 P1 CH1 WU1 T1 §1"
            .split(' ')
            .map(|code| format!("# {code}\n\n"))
            .collect::<String>();
        for (title, codes) in [
            ("Tech Plan", "A1 C1 CD1 NB1 R1 S1 §1"),
            ("Tech Proposals", "P1"),
            ("Challenges", "CH1"),
            ("Task Breakdown", "T1 WU1"),
            ("Notes", ""),
        ] {
            let read = read(&[(title, &every_kind)]);
            let found: Vec<_> = read.codes.into_keys().collect();
            assert_eq!(found.join(" "), codes, "{title}");
        }
    }

    #[test]
    fn what_only_starts_like_a_definition_is_none() {
        let read = read(&[(
            "Tech Plan",
            "- **R1–R3** are agreed\n- **R4 and R5:** rain\n- **R6**–**R8** too\n- R9: not bold\n- See **R10:** there\n- **§1:** the first step\n\n## R11–R13\n\n## About R14\n",
        )]);
        assert_eq!(read.codes, BTreeMap::new());
    }

    #[test]
    fn finds_definitions_and_cites_inside_other_blocks() {
        let read = read(&[(
            "Tech Plan",
            "> - x\n>   - **R1:** dry\n>\n> | # | a R1 |\n> |---|---|\n> | CD1 | **R1** |\n",
        )]);
        assert_eq!(read.codes["R1"].says, says_text("dry"));
        assert_eq!(
            read.codes["CD1"].says,
            Says::Row {
                cells: vec![("a R1".into(), vec![strong(vec![cited("R1")])])]
            }
        );
        let Part::Quote { parts } = &parts(&read.documents[0])[0] else {
            panic!("the plan is a quote");
        };
        assert!(
            matches!(&parts[1], Part::Table { head, .. } if head[1] == [text("a "), cited("R1")])
        );
    }

    #[test]
    fn what_a_definition_says_has_cites_too() {
        let read = read(&[(
            "Tech Plan",
            "- **R1:** as R2, not R9\n- **R2:** wet\n\n## §1. For R1\n",
        )]);
        assert_eq!(
            read.codes["R1"].says,
            Says::Text {
                text: vec![text("as "), cited("R2"), text(", not R9")]
            }
        );
        assert_eq!(
            read.codes["§1"].says,
            Says::Section {
                title: vec![text("§1. For "), cited("R1")]
            }
        );
    }

    #[test]
    fn cites_codes_in_the_text() {
        assert_eq!(
            line("(R1, *R2*) and x§1."),
            [
                text("("),
                cited("R1"),
                text(", "),
                Inline::Emphasis {
                    of: vec![cited("R2")]
                },
                text(") and x"),
                cited("§1"),
                text("."),
            ]
        );
    }

    #[test]
    fn cites_both_ends_of_a_range() {
        assert_eq!(line("R1–R3"), [cited("R1"), text("–"), cited("R3")]);
        assert_eq!(line("R1-R3"), [cited("R1"), text("-"), cited("R3")]);
        assert_eq!(line("R1–3"), [cited("R1"), text("–3")]);
    }

    #[test]
    fn a_link_that_is_only_a_code_becomes_a_cite() {
        assert_eq!(line("[R1](x.md)"), [cited("R1")]);
        assert_eq!(line("[`R1`](x.md)"), [cited_as_code("R1")]);
        assert_eq!(line("[**R1**](x.md)"), [strong(vec![cited("R1")])]);
    }

    #[test]
    fn any_other_link_stays_a_link_without_cites() {
        for (markdown, of) in [
            ("[R1 and R2](x.md)", "R1 and R2"),
            ("[§1. Dig](x.md)", "§1. Dig"),
            ("[R9](x.md)", "R9"),
        ] {
            let link = Inline::Link {
                to: Target::Nowhere,
                of: vec![text(of)],
            };
            assert_eq!(line(markdown), [link], "{markdown}");
        }
    }

    #[test]
    fn cites_a_code_that_is_set_as_code() {
        assert_eq!(line("`R1`"), [cited_as_code("R1")]);
        assert_eq!(line("`R1 = 2`"), [code("R1 = 2")]);
        assert_eq!(line("`R9`"), [code("R9")]);
    }

    #[test]
    fn leaves_everything_else_alone() {
        for other in [
            "R9 is not defined",
            "R1ab xR1 R1_ _R1 éR1 R1é r1 R 1 R1b §x",
        ] {
            assert_eq!(line(other), [text(other)]);
        }
        let read = read(&[("Tech Plan", "- **R1:** dry\n\n```\nR1\n```\n")]);
        assert_eq!(
            parts(&read.documents[0])[1],
            Part::Code { text: "R1".into() }
        );
    }

    /// What is inside the outer code fence of one of the skills' templates that
    /// holds a whole document.
    fn template(file: &str, fence: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.claude/skills/tatty-common/templates")
            .join(file);
        let template = fs::read_to_string(path).unwrap();
        let opening = format!("{fence}markdown");
        let mut documents = Vec::new();
        let mut lines = template.lines();
        while lines.any(|line| line == opening) {
            let inside: Vec<_> = lines.by_ref().take_while(|line| *line != fence).collect();
            documents.push(inside.join("\n"));
        }
        documents
            .into_iter()
            .find(|document| document.contains("\n# "))
            .expect("the template holds a document")
    }

    /// Fails when the skills start to write a code in a way that isn't
    /// understood here.
    #[test]
    fn finds_the_codes_in_the_templates() {
        let read = read(&[
            ("Tech Plan", &template("tech-plan.md", "```")),
            ("Tech Proposals", &template("proposals.md", "````")),
        ]);
        for (code, document) in [
            ("R1", "Tech Plan"),
            ("A1", "Tech Plan"),
            ("S1", "Tech Plan"),
            ("C1", "Tech Plan"),
            ("§1", "Tech Plan"),
            ("P1", "Tech Proposals"),
        ] {
            let found = read.codes.get(code);
            assert_eq!(
                found.map(|found| &*found.document),
                Some(document),
                "{code}"
            );
        }
        assert_eq!(read.codes["R1"].says, says_text("<agreed statement>"));
        assert!(matches!(read.codes["P1"].says, Says::Section { .. }));
    }
}
