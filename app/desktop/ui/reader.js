/*
 * Opens a feature and draws its documents. Loaded after app.js, and uses the
 * helpers there.
 *
 * Where the reader has been is kept in the page's history, so that Back works
 * the same with the app's own button and with that of a phone. Each entry is
 * `{ steps, project, feature, document, place, over }`:
 * - `steps` is how far it is from the list, which is the entry with 0;
 * - `document` is a title, and missing while the feature has no documents;
 * - `place` is how far the document is scrolled down;
 * - `over` is "sections" while the list of sections is open on top.
 */

const reader = byId("reader");
const featureName = byId("feature-name");
const documentButtons = byId("documents");
const openSections = byId("open-sections");
const readerMessage = byId("reader-message");
const page = byId("page");
const sections = byId("sections");
const sectionButtons = byId("section-list");

/** How long scrolling has to stop before the place is kept, in milliseconds. */
const SCROLL_REST = 200;

/**
 * The feature that was read last: `{ project, feature, documents, problem }`.
 * `outdated` is set when it has to be read again before it is used.
 */
let opened = null;
/** What is on the page now, to see whether something else has to be drawn. */
let drawn = null;
/** The number of the newest reading. The answer of an older one is dropped. */
let newestReading = 0;
/** Starts the reading that is under way again. */
let startOver = null;
let placeTimer;
/** The section that was chosen, until the list of sections has closed. */
let chosenSection = null;
/** The button in the list that opened a feature. Gets the focus back. */
let openedFrom = null;

/* Drawing. Every text is only ever set as text, never as HTML. */

/** One function for each kind of block. */
const PARTS = {
  heading: ({ level, text }) => holding(`h${level}`, text.map(drawInline)),
  paragraph: ({ text }) => holding("p", text.map(drawInline)),
  list: drawList,
  table: drawTable,
  code: ({ text }) => {
    const block = holding("pre", [element("code", text)]);
    block.tabIndex = 0;
    return block;
  },
  quote: ({ parts }) => holding("blockquote", parts.map(drawPart)),
  line: () => document.createElement("hr"),
};

/** One function for each kind of text in a line. Links are only text so far. */
const INLINES = {
  text: ({ text }) => document.createTextNode(text),
  code: ({ text }) => element("code", text),
  strong: ({ of }) => holding("strong", of.map(drawInline)),
  emphasis: ({ of }) => holding("em", of.map(drawInline)),
  struck: ({ of }) => holding("s", of.map(drawInline)),
  break: () => document.createElement("br"),
};

function holding(tag, children) {
  const made = document.createElement(tag);
  made.append(...children);
  return made;
}

function drawPart(part) {
  const draw = PARTS[part.kind];
  return draw ? draw(part) : element("p", wordsOf(part));
}

function drawInline(inline) {
  const draw = INLINES[inline.kind];
  if (draw) return draw(inline);
  const inside = document.createDocumentFragment();
  inside.append(...(inline.of?.map(drawInline) ?? [wordsOf(inline)]));
  return inside;
}

/** The text in something of a kind that isn't known here. */
function wordsOf(piece) {
  if (typeof piece === "string") return piece;
  if (Array.isArray(piece)) return piece.map(wordsOf).join(" ");
  const { text, of, parts, items, head, rows, cells, code } = piece ?? {};
  const inside = [text, of, parts, items, head, rows, cells, code];
  return inside.map((held) => (held ? wordsOf(held) : "")).filter(Boolean).join(" ");
}

function drawList({ first, items }) {
  const list = holding(first === null ? "ul" : "ol", items.map(drawItem));
  if (first !== null) list.start = first;
  return list;
}

function drawItem({ checked, parts }) {
  const inside = parts.map(drawPart);
  if (checked === null) return holding("li", inside);
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = checked;
  box.disabled = true;
  const item = holding("li", [box, holding("div", inside)]);
  item.className = "task";
  return item;
}

/** A table sits in an element of its own, which scrolls sideways. */
function drawTable({ head, rows }) {
  const drawRow = (tag, cells) =>
    holding("tr", cells.map((cell) => holding(tag, cell.map(drawInline))));
  const table = document.createElement("table");
  // Some tables have a first row only because Markdown needs one.
  if (head.some((cell) => cell.length)) {
    table.append(holding("thead", [drawRow("th", head)]));
  }
  table.append(holding("tbody", rows.map(({ cells }) => drawRow("td", cells))));
  const wide = holding("div", [table]);
  wide.className = "wide";
  wide.tabIndex = 0;
  return wide;
}

function drawDocumentButton(title, current) {
  const button = element("button", title);
  button.type = "button";
  if (current) button.setAttribute("aria-current", "page");
  button.addEventListener("click", () => openDocument(title));
  return button;
}

function drawSectionButton(heading) {
  const button = element("button", heading.textContent);
  button.type = "button";
  button.style.paddingLeft = `${Number(heading.tagName[1]) - 1}em`;
  button.addEventListener("click", () => {
    chosenSection = heading;
    sections.close();
  });
  return holding("li", [button]);
}

/** What to say instead of a document, or nothing. */
function messageFor(problem, shown) {
  if (problem) return problem;
  if (!shown) return "There is nothing to read here yet.";
  if (shown.content.kind !== "unreadable") return "";
  return `Tatty can't read this document: ${shown.content.reason}.`;
}

/* Reading. */

/** Whether two entries of the history show the same document. */
function sameDocument(one, other) {
  return (
    one.project === other.project &&
    one.feature === other.feature &&
    one.document === other.document
  );
}

/**
 * Reads a feature, and then calls `show`. That doesn't happen when something else
 * was chosen meanwhile. Without the feature, the app returns to the list.
 */
async function read(project, feature, show) {
  const number = ++newestReading;
  startOver = () => read(project, feature, show);
  let found = null;
  let problem = null;
  try {
    found = await invoke("read_feature", { project, feature });
  } catch (reason) {
    problem = String(reason);
  }
  if (number !== newestReading) return;
  startOver = null;
  if (!found && !problem) {
    returnToList(`${feature} isn't in your plans any more.`);
    return;
  }
  const documents = found?.documents ?? [];
  opened = { project, feature, documents, problem, outdated: problem !== null };
  show();
}

/** Opens a feature with its first document. */
function openFeature(project, feature, from) {
  read(project, feature, () => {
    openedFrom = from;
    addEntry({ project, feature, document: opened.documents[0]?.title });
    showOpened(history.state.place);
    page.focus();
  });
}

/** Opens another document of the feature that is open. */
function openDocument(title) {
  const { project, feature } = history.state;
  addEntry({ project, feature, document: title });
  showEntry();
  page.focus();
}

/** Adds a place to the history, unless it is the document that is open. */
function addEntry(entry) {
  keepPlace();
  if (sameDocument(entry, history.state)) return;
  history.pushState({ ...entry, steps: history.state.steps + 1, place: 0 }, "");
}

/** Shows what the current entry of the history says. */
function showEntry() {
  // Whatever was still being read or kept was for another entry.
  clearTimeout(placeTimer);
  newestReading++;
  startOver = null;
  const entry = history.state;
  if (!entry?.over) sections.close();
  if (!entry?.feature) {
    closeReader();
  } else if (
    opened &&
    !opened.outdated &&
    opened.project === entry.project &&
    opened.feature === entry.feature
  ) {
    showOpened(entry.place);
  } else {
    read(entry.project, entry.feature, () => showOpened(entry.place));
  }
}

/**
 * Shows the current entry from the feature that was read, scrolled to `place`.
 * Without a place, a document that hasn't changed stays where it is.
 */
function showOpened(place) {
  const { project, feature, documents, problem } = opened;
  let entry = history.state;
  if (entry.document === undefined && documents.length) {
    entry = { ...entry, document: documents[0].title };
    history.replaceState(entry, "");
  }
  const shown = documents.find(({ title }) => title === entry.document);
  if (!shown && !problem && entry.document !== undefined) {
    returnToList(`${entry.document} of ${feature} isn't there any more.`);
    return;
  }

  document.body.classList.add("reading");
  const titles = documents.map(({ title }) => title);
  const next = {
    project,
    feature,
    document: entry.document,
    bar: JSON.stringify([feature, titles, entry.document]),
    text: JSON.stringify([problem, shown]),
  };
  if (drawn?.bar !== next.bar) {
    featureName.textContent = feature;
    documentButtons.replaceChildren(
      ...titles.map((title) => drawDocumentButton(title, title === entry.document)),
    );
  }
  const changed = !drawn || !sameDocument(drawn, next) || drawn.text !== next.text;
  if (changed) {
    setText(readerMessage, messageFor(problem, shown));
    page.replaceChildren(...(shown?.content.parts ?? []).map(drawPart));
    const headings = [...page.querySelectorAll("h1, h2, h3, h4, h5, h6")];
    sectionButtons.replaceChildren(...headings.map(drawSectionButton));
    openSections.hidden = !headings.length;
  }
  drawn = next;
  if (changed || place !== undefined) page.scrollTop = place ?? 0;

  if (entry.over && !sections.open) sections.showModal();
  if (chosenSection) {
    page.scrollTop +=
      chosenSection.getBoundingClientRect().top - page.getBoundingClientRect().top;
    chosenSection = null;
    page.focus();
  }
}

/** Leaves the list alone on the page, and no text of a plan behind. */
function closeReader() {
  const hadFocus = reader.contains(document.activeElement);
  document.body.classList.remove("reading");
  opened = drawn = null;
  featureName.textContent = "";
  setText(readerMessage, "");
  documentButtons.replaceChildren();
  sectionButtons.replaceChildren();
  page.replaceChildren();
  if (hadFocus) openedFrom?.focus({ preventScroll: true });
}

/**
 * Goes back to the list in one go, because what was open is gone. An empty list
 * has a message of its own, which says more.
 */
function returnToList(reason) {
  if (projects.childElementCount) setText(message, reason);
  if (history.state.steps) history.go(-history.state.steps);
}

/** Reads the open feature again. For when the plans may have changed. */
function readAgain() {
  if (opened) opened.outdated = true;
  if (startOver) {
    startOver();
  } else if (history.state?.feature) {
    read(history.state.project, history.state.feature, () => showOpened());
  }
}

/** Keeps how far the open document is scrolled down in its entry. */
function keepPlace() {
  clearTimeout(placeTimer);
  if (drawn && sameDocument(drawn, history.state)) {
    history.replaceState({ ...history.state, place: page.scrollTop }, "");
  }
}

window.addEventListener("popstate", showEntry);
page.addEventListener("scroll", () => {
  clearTimeout(placeTimer);
  placeTimer = setTimeout(keepPlace, SCROLL_REST);
});
byId("back").addEventListener("click", () => history.back());
openSections.addEventListener("click", () => {
  keepPlace();
  const { steps } = history.state;
  history.pushState({ ...history.state, steps: steps + 1, over: "sections" }, "");
  showEntry();
});
byId("close-sections").addEventListener("click", () => sections.close());
// Close, Escape and a chosen section end here. After Back, the entry of the list
// of sections has been left already.
sections.addEventListener("close", () => {
  if (history.state?.over) history.back();
});
