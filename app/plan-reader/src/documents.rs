//! Reads the documents of a feature into parts that an app can draw, so that no
//! app has to understand Markdown.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use serde::Serialize;

use crate::codes::{find_codes, Definition};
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

/// How an address that may be opened starts.
const HTTPS: &str = "https://";

/// Everything there is to read about a feature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureDocuments {
    /// The plan first, then the others in the order they are shown.
    pub documents: Vec<Document>,
    /// What each code says that the documents define, such as R12.
    pub codes: BTreeMap<String, Definition>,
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
    /// The code that this item defines, if any.
    pub place: Option<String>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// The code that this row defines, if any.
    pub place: Option<String>,
    pub cells: Vec<Vec<Inline>>,
}

/// A piece of a line of text. The text is never HTML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Inline {
    Text {
        text: String,
    },
    Code {
        text: String,
    },
    Strong {
        of: Vec<Inline>,
    },
    Emphasis {
        of: Vec<Inline>,
    },
    Struck {
        of: Vec<Inline>,
    },
    Link {
        to: Target,
        of: Vec<Inline>,
    },
    /// A code that is defined in [`FeatureDocuments::codes`].
    #[serde(rename_all = "camelCase")]
    Cite {
        code: String,
        set_as_code: bool,
    },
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
    let mut documents = Vec::new();
    let mut places = Vec::new();
    for file in document_files(&folder.path, feature)? {
        let (content, anchors) = match fs::read_to_string(file.path) {
            Ok(text) => {
                let (parts, anchors) = read_parts(&text);
                (Content::Parts { parts }, anchors)
            }
            Err(error) => {
                let reason = error.to_string();
                (Content::Unreadable { reason }, Vec::new())
            }
        };
        places.push(Place {
            file: file.name,
            title: file.title.clone(),
            anchors,
        });
        documents.push(Document {
            title: file.title,
            content,
        });
    }
    // A link can lead to a document that comes later, so this waits for them all.
    for (document, place) in documents.iter_mut().zip(&places) {
        if let Content::Parts { parts } = &mut document.content {
            for_each_link(parts, &mut |to| settle(to, place, &places));
        }
    }
    // After the links, because what a code says can hold some.
    let codes = find_codes(&mut documents);
    Ok(Some(FeatureDocuments { documents, codes }))
}

/// Whether an app may open this address in the browser. Only `https` is safe
/// to open from a document that anyone could have written.
pub fn is_web_address(address: &str) -> bool {
    address
        .get(..HTTPS.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(HTTPS))
        && !address
            .chars()
            .any(|letter| letter.is_whitespace() || letter.is_control())
}

/// A document as a link sees it.
struct Place {
    file: String,
    title: String,
    /// The names of its headings, in order.
    anchors: Vec<String>,
}

/// Calls `change` for where each link leads.
fn for_each_link(parts: &mut [Part], change: &mut dyn FnMut(&mut Target)) {
    for part in parts {
        match part {
            Part::Heading { text, .. } | Part::Paragraph { text } => {
                for_each_link_in_line(text, change);
            }
            Part::List { items, .. } => {
                for item in items {
                    for_each_link(&mut item.parts, change);
                }
            }
            Part::Table { head, rows } => {
                let cells = rows.iter_mut().flat_map(|row| &mut row.cells);
                for cell in head.iter_mut().chain(cells) {
                    for_each_link_in_line(cell, change);
                }
            }
            Part::Quote { parts } => for_each_link(parts, change),
            Part::Code { .. } | Part::Line => {}
        }
    }
}

fn for_each_link_in_line(line: &mut [Inline], change: &mut dyn FnMut(&mut Target)) {
    for inline in line {
        match inline {
            Inline::Link { to, of } => {
                change(to);
                for_each_link_in_line(of, change);
            }
            Inline::Strong { of } | Inline::Emphasis { of } | Inline::Struck { of } => {
                for_each_link_in_line(of, change);
            }
            Inline::Text { .. } | Inline::Code { .. } | Inline::Cite { .. } | Inline::Break => {}
        }
    }
}

/// Settles a link in the document `here`. Until then, one that isn't a web
/// address has what is written in the document as its title.
fn settle(to: &mut Target, here: &Place, places: &[Place]) {
    let Target::Document { title: written, .. } = to else {
        return;
    };
    let (file, heading) = match written.split_once('#') {
        Some((file, heading)) => (file, Some(heading)),
        None => (written.as_str(), None),
    };
    let place = if file.is_empty() {
        Some(here)
    } else {
        let file = decode(file);
        let file = file.strip_prefix("./").unwrap_or(&file);
        places.iter().find(|place| place.file == file)
    };
    *to = match place {
        Some(place) => Target::Document {
            title: place.title.clone(),
            anchor: heading.and_then(|heading| find_anchor(&place.anchors, &decode(heading))),
        },
        None => Target::Nowhere,
    };
}

/// The heading that a link means. The skills leave accented letters out of a
/// heading's name, so the first that is the same without them counts too.
fn find_anchor(anchors: &[String], name: &str) -> Option<String> {
    let simple = |name: &str| -> String {
        name.to_lowercase()
            .chars()
            .filter(|letter| matches!(letter, 'a'..='z' | '0'..='9' | '_' | '-'))
            .collect()
    };
    let wanted = simple(name);
    anchors
        .iter()
        .find(|anchor| *anchor == name)
        .or_else(|| {
            anchors
                .iter()
                .find(|anchor| !wanted.is_empty() && simple(anchor) == wanted)
        })
        .cloned()
}

/// Replaces `%20` and the like by what they stand for. What can't be decoded
/// stays as it is.
fn decode(text: &str) -> String {
    let hex = |byte: Option<&u8>| char::from(*byte?).to_digit(16);
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if let (b'%', Some(high), Some(low)) =
            (bytes[at], hex(bytes.get(at + 1)), hex(bytes.get(at + 2)))
        {
            decoded.push((high * 16 + low) as u8);
            at += 3;
        } else {
            decoded.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(decoded).unwrap_or_else(|_| text.to_owned())
}

/// A file that is a document.
struct DocumentFile {
    name: String,
    title: String,
    path: PathBuf,
}

/// The documents in a feature's folder, in order.
fn document_files(folder: &Path, feature: &str) -> io::Result<Vec<DocumentFile>> {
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
            files.push(DocumentFile { name, title, path });
        }
    }
    files.sort_by_cached_key(|file| {
        let place = FIRST.iter().position(|first| *first == file.title);
        (place.unwrap_or(FIRST.len()), name_order(&file.title))
    });
    Ok(files)
}

/// Takes a document's Markdown apart. Also gives the names of its headings, and
/// leaves the links to [`settle`].
fn read_parts(text: &str) -> (Vec<Part>, Vec<String>) {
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
    Link {
        address: String,
    },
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
    /// The names of the headings so far.
    anchors: Vec<String>,
    /// How often each name was wanted, to tell repeated ones apart.
    names: HashMap<String, usize>,
}

impl Builder {
    fn new() -> Self {
        let mut builder = Self {
            stack: Vec::new(),
            depth: 0,
            left_out: 0,
            anchors: Vec::new(),
            names: HashMap::new(),
        };
        builder.open(Open::Document);
        builder
    }

    fn finish(mut self) -> (Vec<Part>, Vec<String>) {
        self.end_loose();
        (self.stack.swap_remove(0).parts, self.anchors)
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
            Tag::Link { dest_url, .. } => self.open_inline(Open::Link {
                address: dest_url.into_string(),
            }),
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

    /// The name of a heading in a link, made as GitHub makes it.
    fn anchor(&mut self, heading: &[Inline]) -> String {
        let name: String = plain(heading)
            .to_lowercase()
            .chars()
            .map(|letter| if letter == ' ' { '-' } else { letter })
            .filter(|letter| letter.is_alphanumeric() || matches!(letter, '_' | '-'))
            .collect();
        let mut anchor = name.clone();
        while self.names.contains_key(&anchor) {
            let repeated = self.names.entry(name.clone()).or_default();
            *repeated += 1;
            anchor = format!("{name}-{repeated}");
        }
        self.names.insert(anchor.clone(), 0);
        self.anchors.push(anchor.clone());
        anchor
    }

    /// Turns the addresses in the innermost level's text into links, unless it
    /// is in a link or in code.
    fn link_addresses(&mut self) {
        let is_apart = |level: &Level| matches!(level.open, Open::Link { .. } | Open::Code);
        if self.depth == DEEPEST || self.stack.iter().any(is_apart) {
            return;
        }
        let line = &mut self.top().text;
        *line = std::mem::take(line)
            .into_iter()
            .flat_map(|inline| match inline {
                Inline::Text { text } => split_at_addresses(&text),
                other => vec![other],
            })
            .collect();
    }

    /// Ends the innermost level and adds it to the one around it.
    fn close(&mut self) {
        if matches!(self.top().open, Open::Paragraph | Open::Loose) {
            // Before an address right in front of the mark is looked at.
            remove_mark(&mut self.top().text);
        }
        self.link_addresses();
        let Some(Level { open, parts, text }) = self.stack.pop() else {
            return;
        };
        let anchor = match open {
            Open::Heading { .. } => self.anchor(&text),
            _ => String::new(),
        };
        let around = self.top();
        match open {
            Open::Document => {}
            Open::Quote => around.parts.push(Part::Quote { parts }),
            Open::List { first, items } => around.parts.push(Part::List { first, items }),
            Open::Item { checked } => {
                if let Open::List { items, .. } = &mut around.open {
                    items.push(Item {
                        checked,
                        place: None,
                        parts,
                    });
                }
            }
            Open::Heading { level } => around.parts.push(Part::Heading {
                level,
                anchor,
                text,
            }),
            Open::Paragraph | Open::Loose => {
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
                        rows.push(Row { place: None, cells });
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
            Open::Link { address } => around.text.push(Inline::Link {
                to: if is_web_address(&address) {
                    Target::Web { address }
                } else {
                    Target::Document {
                        title: address,
                        anchor: None,
                    }
                },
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

/// Cuts a text into links for the addresses in it, and the text around them.
fn split_at_addresses(text: &str) -> Vec<Inline> {
    let as_text = |text: &str| Inline::Text { text: text.into() };
    let mut pieces = Vec::new();
    // What is before `done` is in `pieces` already.
    let mut done = 0;
    for (start, _) in text.match_indices(HTTPS) {
        let follows_word = text[..start].ends_with(char::is_alphanumeric);
        if start < done || follows_word {
            continue;
        }
        let rest = &text[start..];
        let end = rest
            .find(|letter: char| letter.is_whitespace() || letter == '<')
            .unwrap_or(rest.len());
        let address = without_punctuation(&rest[..end]);
        if address.len() <= HTTPS.len() || !is_web_address(address) {
            continue;
        }
        if done < start {
            pieces.push(as_text(&text[done..start]));
        }
        pieces.push(Inline::Link {
            to: Target::Web {
                address: address.into(),
            },
            of: vec![as_text(address)],
        });
        done = start + address.len();
    }
    if done < text.len() {
        pieces.push(as_text(&text[done..]));
    }
    pieces
}

/// An address without what belongs to the sentence around it: punctuation at the
/// end, and a closing bracket whose opening one isn't in the address.
fn without_punctuation(address: &str) -> &str {
    // Counted once, so that a long row of brackets takes no longer.
    let count = |bracket: char| address.matches(bracket).count();
    let mut brackets = [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')]
        .map(|(open, close)| (close, count(close).saturating_sub(count(open))));
    let mut address = address;
    while let Some(last) = address.chars().last() {
        let unopened = brackets
            .iter_mut()
            .find(|(close, unopened)| *close == last && *unopened > 0);
        if let Some((_, unopened)) = unopened {
            *unopened -= 1;
        } else if !".,:;!?'\"*_~…’”»".contains(last) {
            break;
        }
        address = &address[..address.len() - last.len_utf8()];
    }
    address
}

/// The words of a text, without how they look.
pub(crate) fn plain(line: &[Inline]) -> String {
    line.iter()
        .map(|inline| match inline {
            Inline::Text { text } | Inline::Code { text } => text.clone(),
            Inline::Strong { of }
            | Inline::Emphasis { of }
            | Inline::Struck { of }
            | Inline::Link { of, .. } => plain(of),
            Inline::Cite { code, .. } => code.clone(),
            Inline::Break => " ".into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TempFolder;

    /// The parts of a document that stands alone.
    fn read_parts(text: &str) -> Vec<Part> {
        super::read_parts(text).0
    }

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
            place: None,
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
            read_parts(
                "a **b** *c* ~~d~~ `e` [f](https://example.com)  \nh ![a *red* tap](tap.png)"
            ),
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
                        to: web("https://example.com"),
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
                    place: None,
                    parts: vec![paragraph("dig")],
                },
                Item {
                    checked: Some(false),
                    place: None,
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
                        place: None,
                        cells: vec![vec![strong("1")], vec![text("a | b")]]
                    },
                    Row {
                        place: None,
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
                    anchor: "pump".into(),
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

    fn web(address: &str) -> Target {
        Target::Web {
            address: address.into(),
        }
    }

    fn document(title: &str, anchor: Option<&str>) -> Target {
        Target::Document {
            title: title.into(),
            anchor: anchor.map(Into::into),
        }
    }

    /// Where the links of a plan lead that has a document beside it.
    fn targets(plan: &str) -> Vec<Target> {
        let root = TempFolder::new();
        root.write("Garden/Watering/Watering - Tech Plan.md", plan.as_bytes());
        root.write(
            "Garden/Watering/Watering - Challenges.md",
            "# Rain\n\n## Dry beds\n\n## Café: 2 taps\n\n## Dry beds\n\n## 水\n".as_bytes(),
        );
        root.write("Garden/Watering/Watering - Budget.md", b"\xff");
        let mut documents = read_feature(&root.0, "Garden", "Watering")
            .unwrap()
            .unwrap()
            .documents;
        let Content::Parts { parts } = &mut documents[0].content else {
            panic!("the plan is text");
        };
        let mut targets = Vec::new();
        for_each_link(parts, &mut |to| targets.push(to.clone()));
        targets
    }

    #[test]
    fn only_https_is_a_web_address() {
        for address in ["https://example.com", "HTTPS://example.com/a?b#c"] {
            assert!(is_web_address(address), "{address}");
        }
        for address in [
            "http://example.com",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "javascript:https://example.com",
            "https:example.com",
            " https://example.com",
            "https://example.com/a b",
            "https://example.com/\n",
            "https://example.com/\u{0}",
            "https:/é",
            "",
        ] {
            assert!(!is_web_address(address), "{address:?}");
        }
    }

    #[test]
    fn names_headings_as_github_does() {
        let (_, anchors) = super::read_parts(
            "# The *big* `pump_2` - now!\n\n## Café\n\n## Tap\n\n> ## Tap\n\n## Tap 1\n\n## Tap\n",
        );
        assert_eq!(
            anchors,
            [
                "the-big-pump_2---now",
                "café",
                "tap",
                "tap-1",
                "tap-1-1",
                "tap-2"
            ]
        );
    }

    #[test]
    fn settles_links_to_the_web_and_to_documents() {
        for (link, target) in [
            ("https://example.com/a", web("https://example.com/a")),
            ("<Watering - Challenges.md>", document("Challenges", None)),
            (
                "<Watering - Challenges.md#dry-beds>",
                document("Challenges", Some("dry-beds")),
            ),
            (
                "Watering%20-%20Challenges.md#dry-beds-1",
                document("Challenges", Some("dry-beds-1")),
            ),
            (
                "./Watering%20-%20Challenges.md#caf%C3%A9-2-taps",
                document("Challenges", Some("café-2-taps")),
            ),
            // As the skills write it.
            (
                "<Watering - Challenges.md#caf-2-taps>",
                document("Challenges", Some("café-2-taps")),
            ),
            (
                "<Watering - Challenges.md#gone>",
                document("Challenges", None),
            ),
            ("<Watering - Challenges.md#é>", document("Challenges", None)),
            ("<Watering - Budget.md#sum>", document("Budget", None)),
            ("#pump", document("Tech Plan", Some("pump"))),
        ] {
            let plan = format!("# Pump\n\n[a]({link})");
            assert_eq!(targets(&plan), [target], "{link}");
        }
    }

    #[test]
    fn links_to_anything_else_lead_nowhere() {
        for link in [
            "../Ideas.md",
            "<Watering - Gone.md>",
            "<../Watering/Watering - Challenges.md>",
            "http://example.com",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "<https://example.com/a b>",
            "./",
            "%ff%2",
        ] {
            let plan = format!("[a]({link})");
            assert_eq!(targets(&plan), [Target::Nowhere], "{link}");
        }
    }

    #[test]
    fn settles_links_wherever_they_are() {
        let link = "[a](<Watering - Challenges.md>)";
        let plan = format!(
            "# {link}\n\n**{link}** *{link}* ~~{link}~~\n\n- {link}\n\n> {link}\n\n| {link} |\n|---|\n| {link} |\n"
        );
        assert_eq!(targets(&plan), vec![document("Challenges", None); 8]);
    }

    #[test]
    fn turns_addresses_in_the_text_into_links() {
        for (line, before, address, after) in [
            (
                "See https://example.com/a_b now",
                "See ",
                "https://example.com/a_b",
                " now",
            ),
            (
                "(https://example.com/a).",
                "(",
                "https://example.com/a",
                ").",
            ),
            (
                "https://example.com/a_(b)!",
                "",
                "https://example.com/a_(b)",
                "!",
            ),
            (
                "[x https://example.com]…",
                "[x ",
                "https://example.com",
                "]…",
            ),
            ("https://example.com<br>", "", "https://example.com", "<br>"),
            ("https://example.com ^r1", "", "https://example.com", ""),
        ] {
            let mut expected = vec![Inline::Link {
                to: web(address),
                of: vec![text(address)],
            }];
            if !before.is_empty() {
                expected.insert(0, text(before));
            }
            if !after.is_empty() {
                expected.push(text(after));
            }
            assert_eq!(
                read_parts(line),
                [Part::Paragraph { text: expected }],
                "{line}"
            );
        }
        let two = "- **https://example.com/1**, https://example.com/2\n";
        assert_eq!(
            targets(two),
            [web("https://example.com/1"), web("https://example.com/2")]
        );
    }

    #[test]
    fn leaves_other_addresses_in_the_text_alone() {
        for line in [
            "http://example.com",
            "xhttps://example.com",
            "only https:// counts",
            "https://...",
        ] {
            assert_eq!(read_parts(line), [paragraph(line)]);
        }
        assert_eq!(
            targets("`https://example.com`\n\n    https://example.com\n"),
            []
        );
        assert_eq!(
            targets("[**https://example.com**](https://example.org)"),
            [web("https://example.org")]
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
        let address = format!("{}https://example.com", "> ".repeat(1000));
        let mixed = format!("{}{}deep", "> ".repeat(20), "- ".repeat(20));
        for (document, word) in [
            (&list, "n999"),
            (&quote, "deep"),
            (&emphasis, "deep"),
            (&mixed, "deep"),
            (&address, "example"),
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
