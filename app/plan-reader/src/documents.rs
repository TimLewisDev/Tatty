//! Reads the documents of a feature into parts that an app can draw, so that no
//! app has to understand Markdown.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use serde::Serialize;

use crate::{feature_folders, name_order};

/// The documents that come first, in this order.
const FIRST: [&str; 5] = [
    "Tech Plan",
    "Task Breakdown",
    "Challenges",
    "Tech Proposals",
    "Decisions",
];

/// How many lists, quotes, links and kinds of emphasis can be inside one
/// another. Whoever draws the parts can call a function for each level.
const DEEPEST: usize = 32;

/// Everything there is to read about a feature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureDocuments {
    /// The plan first, then the others in the order they are shown.
    pub documents: Vec<Document>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Document {
    /// The file's name, without the feature and the ending.
    pub title: String,
    pub content: Content,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Content {
    Parts {
        parts: Vec<Part>,
    },
    /// The file can't be read, or isn't text.
    Unreadable {
        reason: String,
    },
}

/// A block of a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Part {
    Heading {
        level: u8,
        /// The heading's name in a link.
        anchor: String,
        text: Vec<Inline>,
    },
    Paragraph {
        text: Vec<Inline>,
    },
    List {
        /// The first number, if the list is numbered.
        first: Option<u64>,
        items: Vec<Item>,
    },
    Table {
        head: Vec<Vec<Inline>>,
        rows: Vec<Row>,
    },
    Code {
        text: String,
    },
    Quote {
        parts: Vec<Part>,
    },
    Line,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// Whether its checkbox is ticked, if it has one.
    pub checked: Option<bool>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub cells: Vec<Vec<Inline>>,
}

/// A piece of a line of text. The text is never HTML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Inline {
    Text { text: String },
    Code { text: String },
    Strong { of: Vec<Inline> },
    Emphasis { of: Vec<Inline> },
    Struck { of: Vec<Inline> },
    Link { to: Target, of: Vec<Inline> },
    Break,
}

/// Where a link leads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    Web {
        address: String,
    },
    /// A document of the same feature, and the heading in it.
    Document {
        title: String,
        anchor: Option<String>,
    },
    /// Something that isn't among the feature's documents.
    Nowhere,
}

/// Reads every document of a feature. `None` if there is no such feature.
///
/// A document is a file directly in the feature's folder that ends in `.md` and
/// doesn't start with a dot. One that can't be read doesn't stop the others.
/// Fails if the feature's folder can't be read, or when [`feature_folders`] does.
pub fn read_feature(
    root: &Path,
    project: &str,
    feature: &str,
) -> io::Result<Option<FeatureDocuments>> {
    // The names only choose among the folders that are there, so that a name
    // such as ".." can't lead out of them.
    let Some(folder) = feature_folders(root)?
        .into_iter()
        .find(|folder| folder.project == project && folder.name == feature)
    else {
        return Ok(None);
    };
    let documents = document_files(&folder.path, feature)?
        .into_iter()
        .map(|(title, path)| Document {
            title,
            content: match fs::read_to_string(path) {
                Ok(text) => Content::Parts {
                    parts: read_parts(&text),
                },
                Err(error) => Content::Unreadable {
                    reason: error.to_string(),
                },
            },
        })
        .collect();
    Ok(Some(FeatureDocuments { documents }))
}

/// The title and path of each document in a feature's folder, in order.
fn document_files(folder: &Path, feature: &str) -> io::Result<Vec<(String, PathBuf)>> {
    let prefix = format!("{feature} - ");
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let Some(title) = name.strip_suffix(".md") else {
            continue;
        };
        if !name.starts_with('.') && !path.is_dir() {
            let title = title.strip_prefix(&prefix).unwrap_or(title).to_owned();
            files.push((title, path));
        }
    }
    files.sort_by_cached_key(|(title, _)| {
        let place = FIRST.iter().position(|first| first == title);
        (place.unwrap_or(FIRST.len()), name_order(title))
    });
    Ok(files)
}

/// Takes a document's Markdown apart.
fn read_parts(text: &str) -> Vec<Part> {
    // Some editors start a file with this invisible character, which would hide
    // a heading on the first line.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::new();
    for event in Parser::new_ext(text, options) {
        builder.add(event);
    }
    builder.finish()
}

/// Something whose end hasn't been read yet, with what it holds so far.
struct Level {
    open: Open,
    parts: Vec<Part>,
    text: Vec<Inline>,
}

enum Open {
    Document,
    Quote,
    List {
        first: Option<u64>,
        items: Vec<Item>,
    },
    Item {
        checked: Option<bool>,
    },
    Heading {
        level: u8,
    },
    Paragraph,
    /// Text that stands in an item without a paragraph of its own. It ends where
    /// the next block starts.
    Loose,
    Code,
    Table {
        head: Vec<Vec<Inline>>,
        rows: Vec<Row>,
    },
    Row {
        cells: Vec<Vec<Inline>>,
    },
    Cell,
    Strong,
    Emphasis,
    Struck,
    Link,
}

/// Puts the parts together from the events of the Markdown library. It keeps
/// its own stack, so text that is nested very deeply can't use up the memory for
/// calls.
struct Builder {
    /// The document is always the first level.
    stack: Vec<Level>,
    /// How many of the open levels count towards `DEEPEST`.
    depth: usize,
    /// How many levels are open that were left out for being too deep. They are
    /// always the innermost ones that count.
    left_out: usize,
}

impl Builder {
    fn new() -> Self {
        let mut builder = Self {
            stack: Vec::new(),
            depth: 0,
            left_out: 0,
        };
        builder.open(Open::Document);
        builder
    }

    fn finish(mut self) -> Vec<Part> {
        self.end_loose();
        self.stack.swap_remove(0).parts
    }

    fn add(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.add_text(&text),
            Event::Html(text) | Event::InlineHtml(text) => {
                self.add_text(&text.replace(['\r', '\n'], " "));
            }
            Event::Code(text) => self.add_inline(Inline::Code {
                text: text.into_string(),
            }),
            Event::SoftBreak => self.add_text(" "),
            Event::HardBreak => self.add_inline(Inline::Break),
            Event::Rule => {
                self.end_loose();
                self.top().parts.push(Part::Line);
            }
            Event::TaskListMarker(ticked) => self.tick(ticked),
            // Belongs to extensions that are turned off.
            Event::InlineMath(_) | Event::DisplayMath(_) | Event::FootnoteReference(_) => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph | Tag::HtmlBlock => self.open_block(Open::Paragraph),
            Tag::Heading { level, .. } => self.open_block(Open::Heading { level: level as u8 }),
            Tag::CodeBlock(_) => self.open_block(Open::Code),
            Tag::BlockQuote(_) => {
                self.end_loose();
                self.open_nested(Open::Quote);
            }
            Tag::List(first) => {
                self.end_loose();
                self.open_nested(Open::List {
                    first,
                    items: Vec::new(),
                });
            }
            Tag::Item => {
                self.end_loose();
                if self.left_out == 0 {
                    self.open(Open::Item { checked: None });
                }
            }
            Tag::Table(_) => self.open_block(Open::Table {
                head: Vec::new(),
                rows: Vec::new(),
            }),
            Tag::TableHead | Tag::TableRow => self.open(Open::Row { cells: Vec::new() }),
            Tag::TableCell => self.open(Open::Cell),
            Tag::Strong => self.open_inline(Open::Strong),
            Tag::Emphasis => self.open_inline(Open::Emphasis),
            Tag::Strikethrough => self.open_inline(Open::Struck),
            Tag::Link { .. } => self.open_inline(Open::Link),
            // Only a picture's description is kept, which comes as text.
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph
            | TagEnd::HtmlBlock
            | TagEnd::Heading(_)
            | TagEnd::CodeBlock
            | TagEnd::Table
            | TagEnd::TableRow
            | TagEnd::TableCell => self.close(),
            TagEnd::TableHead => {
                if let Some(Level {
                    open: Open::Row { cells },
                    ..
                }) = self.stack.pop()
                {
                    if let Open::Table { head, .. } = &mut self.top().open {
                        *head = cells;
                    }
                }
            }
            TagEnd::Item => {
                self.end_loose();
                if self.left_out == 0 {
                    self.close();
                }
            }
            TagEnd::BlockQuote(_) | TagEnd::List(_) => {
                self.end_loose();
                self.close_nested();
            }
            TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link => {
                self.close_nested();
            }
            _ => {}
        }
    }

    fn top(&mut self) -> &mut Level {
        self.stack.last_mut().expect("the document is never closed")
    }

    fn open(&mut self, open: Open) {
        self.stack.push(Level {
            open,
            parts: Vec::new(),
            text: Vec::new(),
        });
    }

    fn open_block(&mut self, open: Open) {
        self.end_loose();
        self.open(open);
    }

    fn open_inline(&mut self, open: Open) {
        self.start_loose();
        self.open_nested(open);
    }

    /// Opens a level that counts towards `DEEPEST`, or leaves it out.
    fn open_nested(&mut self, open: Open) {
        if self.depth == DEEPEST {
            self.left_out += 1;
        } else {
            self.depth += 1;
            self.open(open);
        }
    }

    fn close_nested(&mut self) {
        if self.left_out > 0 {
            self.left_out -= 1;
        } else {
            self.close();
            self.depth -= 1;
        }
    }

    /// Opens a level for text that has no paragraph around it.
    fn start_loose(&mut self) {
        if matches!(
            self.top().open,
            Open::Document | Open::Quote | Open::Item { .. }
        ) {
            self.open(Open::Loose);
        }
    }

    fn end_loose(&mut self) {
        if matches!(self.top().open, Open::Loose) {
            self.close();
        }
    }

    /// Adds text to the text before it, because the library cuts a text at every
    /// character that could have had a meaning.
    fn add_text(&mut self, more: &str) {
        self.start_loose();
        let line = &mut self.top().text;
        if let Some(Inline::Text { text }) = line.last_mut() {
            text.push_str(more);
        } else {
            line.push(Inline::Text { text: more.into() });
        }
    }

    fn add_inline(&mut self, inline: Inline) {
        self.start_loose();
        self.top().text.push(inline);
    }

    fn tick(&mut self, ticked: bool) {
        if self.left_out > 0 {
            self.add_text(if ticked { "[x] " } else { "[ ] " });
            return;
        }
        // The item itself, or the paragraph in it, is the innermost level.
        for level in self.stack.iter_mut().rev() {
            if let Open::Item { checked } = &mut level.open {
                *checked = Some(ticked);
                return;
            }
        }
    }

    /// Ends the innermost level and adds it to the one around it.
    fn close(&mut self) {
        let Some(Level {
            open,
            parts,
            mut text,
        }) = self.stack.pop()
        else {
            return;
        };
        let around = self.top();
        match open {
            Open::Document => {}
            Open::Quote => around.parts.push(Part::Quote { parts }),
            Open::List { first, items } => around.parts.push(Part::List { first, items }),
            Open::Item { checked } => {
                if let Open::List { items, .. } = &mut around.open {
                    items.push(Item { checked, parts });
                }
            }
            Open::Heading { level } => around.parts.push(Part::Heading {
                level,
                anchor: String::new(),
                text,
            }),
            Open::Paragraph | Open::Loose => {
                remove_mark(&mut text);
                if !text.is_empty() {
                    around.parts.push(Part::Paragraph { text });
                }
            }
            Open::Code => {
                let mut text = plain(&text);
                if text.ends_with('\n') {
                    text.pop();
                }
                around.parts.push(Part::Code { text });
            }
            Open::Table { head, rows } => around.parts.push(Part::Table { head, rows }),
            Open::Row { mut cells } => {
                // The library fills up a row that has too few cells.
                let last = cells.iter_mut().rfind(|cell| !cell.is_empty());
                let had_mark = last.is_some_and(remove_mark);
                // A mark right under a table is read as one more row.
                let only_mark = had_mark && cells.iter().all(Vec::is_empty);
                if let Open::Table { rows, .. } = &mut around.open {
                    if !only_mark {
                        rows.push(Row { cells });
                    }
                }
            }
            Open::Cell => {
                if let Open::Row { cells } = &mut around.open {
                    cells.push(text);
                }
            }
            Open::Strong => around.text.push(Inline::Strong { of: text }),
            Open::Emphasis => around.text.push(Inline::Emphasis { of: text }),
            Open::Struck => around.text.push(Inline::Struck { of: text }),
            Open::Link => around.text.push(Inline::Link {
                to: Target::Nowhere,
                of: text,
            }),
        }
    }
}

/// Takes away a mark such as ` ^watering-2` at the end, which only gives links a
/// place to lead to. Says whether there was one.
fn remove_mark(line: &mut Vec<Inline>) -> bool {
    // A mark can also stand on a line of its own.
    let starts_line = matches!(line.as_slice(), [_] | [.., Inline::Break, _]);
    let Some(Inline::Text { text }) = line.last_mut() else {
        return false;
    };
    let Some((before, mark)) = text.trim_end().rsplit_once('^') else {
        return false;
    };
    let is_mark = !mark.is_empty()
        && mark
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-');
    let stands_alone = before.ends_with(char::is_whitespace) || (before.is_empty() && starts_line);
    if !is_mark || !stands_alone {
        return false;
    }
    let end = before.trim_end().len();
    text.truncate(end);
    if end == 0 {
        line.pop();
        while line.last() == Some(&Inline::Break) {
            line.pop();
        }
    }
    true
}

/// The words of a text, without how they look.
fn plain(line: &[Inline]) -> String {
    line.iter()
        .map(|inline| match inline {
            Inline::Text { text } | Inline::Code { text } => text.clone(),
            Inline::Strong { of }
            | Inline::Emphasis { of }
            | Inline::Struck { of }
            | Inline::Link { of, .. } => plain(of),
            Inline::Break => " ".into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TempFolder;

    fn text(text: &str) -> Inline {
        Inline::Text { text: text.into() }
    }

    fn code(text: &str) -> Inline {
        Inline::Code { text: text.into() }
    }

    fn strong(of: &str) -> Inline {
        Inline::Strong { of: vec![text(of)] }
    }

    fn paragraph(of: &str) -> Part {
        Part::Paragraph {
            text: vec![text(of)],
        }
    }

    fn item(parts: Vec<Part>) -> Item {
        Item {
            checked: None,
            parts,
        }
    }

    /// The title of each document of Watering in Garden.
    fn titles(root: &TempFolder) -> Vec<String> {
        read_feature(&root.0, "Garden", "Watering")
            .unwrap()
            .unwrap()
            .documents
            .into_iter()
            .map(|document| document.title)
            .collect()
    }

    #[test]
    fn lists_the_known_documents_first_and_the_others_by_name() {
        let root = TempFolder::new();
        for title in [
            "Decisions",
            "sketches",
            "Tech Proposals",
            "Challenges",
            "Budget",
            "Tech Plan",
            "Task Breakdown",
        ] {
            root.write(&format!("Garden/Watering/Watering - {title}.md"), b"");
        }
        root.write("Garden/Watering/Notes.md", b"");
        assert_eq!(
            titles(&root),
            [
                "Tech Plan",
                "Task Breakdown",
                "Challenges",
                "Tech Proposals",
                "Decisions",
                "Budget",
                "Notes",
                "sketches",
            ]
        );
    }

    #[test]
    fn leaves_out_hidden_and_other_files_and_folders() {
        let root = TempFolder::new();
        for file in [
            "Watering - Tech Plan.md",
            ".hidden.md",
            ".tt/draft.md",
            "Drawings/pump.md",
            "Folder.md/pump.md",
            "pump.png",
            "notes.txt",
        ] {
            root.write(&format!("Garden/Watering/{file}"), b"");
        }
        assert_eq!(titles(&root), ["Tech Plan"]);
    }

    #[test]
    fn reads_a_feature_without_a_plan_file() {
        let root = TempFolder::new();
        root.write("Garden/Watering/Watering - Challenges.md", b"Rain");
        root.folder("Garden/Empty");
        assert_eq!(titles(&root), ["Challenges"]);
        let empty = read_feature(&root.0, "Garden", "Empty").unwrap().unwrap();
        assert_eq!(empty.documents, []);
    }

    #[test]
    fn finds_only_features_that_are_there() {
        let root = TempFolder::new();
        root.write("Garden/Watering/Watering - Tech Plan.md", b"");
        root.write("Garden/.tt/draft.md", b"");
        root.write("Garden/notes.md", b"");
        for (project, feature) in [
            ("Garden", "Fences"),
            ("Kitchen", "Watering"),
            ("Garden", ".."),
            ("Garden", "."),
            ("Garden", ""),
            ("Garden", ".tt"),
            ("..", "Garden"),
            (".", "Garden"),
            ("", "Garden"),
            ("Garden/Watering", ""),
            ("Garden", "../Garden/Watering"),
        ] {
            let found = read_feature(&root.0, project, feature).unwrap();
            assert_eq!(found, None, "{project:?} {feature:?}");
        }
    }

    #[test]
    fn a_file_that_is_not_text_does_not_stop_the_others() {
        let root = TempFolder::new();
        root.write("Garden/Watering/Watering - Tech Plan.md", b"\xff\xfe");
        root.write("Garden/Watering/Watering - Challenges.md", b"Rain");
        let documents = read_feature(&root.0, "Garden", "Watering")
            .unwrap()
            .unwrap()
            .documents;
        assert_eq!(documents[0].title, "Tech Plan");
        assert!(
            matches!(&documents[0].content, Content::Unreadable { reason } if !reason.is_empty())
        );
        assert_eq!(
            documents[1].content,
            Content::Parts {
                parts: vec![paragraph("Rain")]
            }
        );
    }

    #[test]
    fn reads_each_kind_of_block() {
        let parts = read_parts(
            "## The pump\n\nIt runs\nat night.\n\n---\n\n```sh\npump on\n\npump off\n```\n\n> Quiet\n>\n> Very\n",
        );
        assert!(
            matches!(&parts[0], Part::Heading { level: 2, text: words, .. } if *words == [text("The pump")])
        );
        assert_eq!(
            parts[1..],
            [
                paragraph("It runs at night."),
                Part::Line,
                Part::Code {
                    text: "pump on\n\npump off".into()
                },
                Part::Quote {
                    parts: vec![paragraph("Quiet"), paragraph("Very")]
                },
            ]
        );
    }

    #[test]
    fn reads_each_kind_of_text() {
        assert_eq!(
            read_parts("a **b** *c* ~~d~~ `e` [f](g.md)  \nh ![a *red* tap](tap.png)"),
            [Part::Paragraph {
                text: vec![
                    text("a "),
                    strong("b"),
                    text(" "),
                    Inline::Emphasis {
                        of: vec![text("c")]
                    },
                    text(" "),
                    Inline::Struck {
                        of: vec![text("d")]
                    },
                    text(" "),
                    code("e"),
                    text(" "),
                    Inline::Link {
                        to: Target::Nowhere,
                        of: vec![text("f")]
                    },
                    Inline::Break,
                    text("h a "),
                    Inline::Emphasis {
                        of: vec![text("red")]
                    },
                    text(" tap"),
                ]
            }]
        );
    }

    #[test]
    fn joins_a_text_that_the_library_cuts() {
        assert_eq!(
            read_parts("a [b] c_d & e &amp; f \\* g ! h"),
            [paragraph("a [b] c_d & e & f * g ! h")]
        );
    }

    #[test]
    fn reads_nested_and_numbered_lists() {
        assert_eq!(
            read_parts("- **Tap:** off\n  - cold\n- Hose\n\n3. dig\n4. plant\n\n   water\n"),
            [
                Part::List {
                    first: None,
                    items: vec![
                        item(vec![
                            Part::Paragraph {
                                text: vec![strong("Tap:"), text(" off")]
                            },
                            Part::List {
                                first: None,
                                items: vec![item(vec![paragraph("cold")])]
                            },
                        ]),
                        item(vec![paragraph("Hose")]),
                    ]
                },
                Part::List {
                    first: Some(3),
                    items: vec![
                        item(vec![paragraph("dig")]),
                        item(vec![paragraph("plant"), paragraph("water")]),
                    ]
                },
            ]
        );
    }

    #[test]
    fn reads_checkboxes() {
        let expected = [Part::List {
            first: None,
            items: vec![
                Item {
                    checked: Some(true),
                    parts: vec![paragraph("dig")],
                },
                Item {
                    checked: Some(false),
                    parts: vec![paragraph("plant")],
                },
                item(vec![paragraph("rest")]),
            ],
        }];
        assert_eq!(read_parts("- [x] dig\n- [ ] plant\n- rest\n"), expected);
        assert_eq!(read_parts("- [x] dig\n\n- [ ] plant\n\n- rest\n"), expected);
    }

    #[test]
    fn reads_a_table() {
        assert_eq!(
            read_parts("| Bed | Water |\n|---|---|\n| **1** | a \\| b |\n| 2 |\n"),
            [Part::Table {
                head: vec![vec![text("Bed")], vec![text("Water")]],
                rows: vec![
                    Row {
                        cells: vec![vec![strong("1")], vec![text("a | b")]]
                    },
                    Row {
                        cells: vec![vec![text("2")], vec![]]
                    },
                ]
            }]
        );
    }

    #[test]
    fn keeps_html_as_text() {
        assert_eq!(
            read_parts("Open <name> <img src=x>.\n\n<script>\nrun()\n</script>\n"),
            [
                paragraph("Open <name> <img src=x>."),
                paragraph("<script> run() </script> "),
            ]
        );
    }

    #[test]
    fn reads_files_as_windows_writes_them() {
        assert_eq!(
            read_parts("\u{feff}# Pump\r\n\r\na\r\nb ^r1\r\n\r\n```\r\nc\r\nd\r\n```\r\n"),
            [
                Part::Heading {
                    level: 1,
                    anchor: String::new(),
                    text: vec![text("Pump")]
                },
                paragraph("a b"),
                Part::Code {
                    text: "c\nd".into()
                },
            ]
        );
    }

    #[test]
    fn leaves_out_the_marks() {
        assert_eq!(read_parts("Water it. ^r1"), [paragraph("Water it.")]);
        assert_eq!(read_parts("Water it.\n^bed-2b"), [paragraph("Water it.")]);
        assert_eq!(read_parts("Water it.  \n^r1"), [paragraph("Water it.")]);
        assert_eq!(read_parts("Water it.\n\n^r1\n"), [paragraph("Water it.")]);
        assert_eq!(
            read_parts("- **Tap** ^r1\n  - cold ^r2\n"),
            read_parts("- **Tap**\n  - cold\n")
        );
        let table = "| Bed | Water |\n|---|---|\n| 1 | daily |\n";
        for marked in [
            "| Bed | Water |\n|---|---|\n| 1 | daily ^r1 |\n",
            "| Bed | Water |\n|---|---|\n| 1 | daily | ^r1\n",
            "| Bed | Water |\n|---|---|\n| 1 | daily |\n^r1\n",
        ] {
            assert_eq!(read_parts(marked), read_parts(table), "{marked}");
        }
    }

    #[test]
    fn keeps_what_only_looks_like_a_mark() {
        for line in ["2^8", "a ^", "a ^r1 b", "a ^r_1", "a ^r1."] {
            assert_eq!(read_parts(line), [paragraph(line)]);
        }
        assert_eq!(
            read_parts("`a`^2"),
            [Part::Paragraph {
                text: vec![code("a"), text("^2")]
            }]
        );
    }

    /// How many levels that count are inside one another.
    fn depth(parts: &[Part]) -> usize {
        fn of_line(line: &[Inline]) -> usize {
            line.iter()
                .map(|inline| match inline {
                    Inline::Strong { of }
                    | Inline::Emphasis { of }
                    | Inline::Struck { of }
                    | Inline::Link { of, .. } => 1 + of_line(of),
                    _ => 0,
                })
                .max()
                .unwrap_or(0)
        }
        parts
            .iter()
            .map(|part| match part {
                Part::Paragraph { text } | Part::Heading { text, .. } => of_line(text),
                Part::Quote { parts } => 1 + depth(parts),
                Part::List { items, .. } => {
                    1 + items.iter().map(|i| depth(&i.parts)).max().unwrap_or(0)
                }
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn text_that_is_nested_very_deeply_loses_only_its_wrapping() {
        let list: String = (0..1000)
            .map(|level| format!("{}- [x] n{level}\n", "  ".repeat(level)))
            .collect();
        let quote = format!("{}deep\n\nafter", "> ".repeat(1000));
        let emphasis = format!("{}deep{} after", "*a ".repeat(1000), " b*".repeat(1000));
        let mixed = format!("{}{}deep", "> ".repeat(20), "- ".repeat(20));
        for (document, word) in [
            (&list, "n999"),
            (&quote, "deep"),
            (&emphasis, "deep"),
            (&mixed, "deep"),
        ] {
            let parts = read_parts(document);
            assert_eq!(depth(&parts), DEEPEST, "{word}");
            assert!(format!("{parts:?}").contains(word), "{word}");
        }
        // What follows is back at the top.
        assert_eq!(read_parts(&quote)[1], paragraph("after"));
        // Items whose list was left out stay apart.
        assert!(format!("{:?}", read_parts(&list)).contains("\"[x] n998\""));
    }
}
