/*
 * Opens a feature and draws its documents. Loaded after app.js, and uses the
 * helpers there.
 */

const reader = byId("reader");
const featureName = byId("feature-name");
const documentButtons = byId("documents");
const readerMessage = byId("reader-message");
const page = byId("page");

/**
 * The feature that was read last: `{ project, feature, documents, problem }`.
 */
let opened = null;
/** The number of the newest reading. The answer of an older one is dropped. */
let newestReading = 0;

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

/** What to say instead of a document, or nothing. */
function messageFor(problem, shown) {
  if (problem) return problem;
  if (!shown) return "There is nothing to read here yet.";
  if (shown.content.kind !== "unreadable") return "";
  return `Tatty can't read this document: ${shown.content.reason}.`;
}

/* Reading. */

/** Opens a feature with its first document. */
async function openFeature(project, feature) {
  const number = ++newestReading;
  let found = null;
  let problem = null;
  try {
    found = await invoke("read_feature", { project, feature });
  } catch (reason) {
    problem = String(reason);
  }
  if (number !== newestReading) return;
  if (!found && !problem) {
    setText(message, `${feature} isn't in your plans any more.`);
    return;
  }
  opened = { project, feature, documents: found?.documents ?? [], problem };
  openDocument(opened.documents[0]?.title);
}

/** Draws one of the documents of the feature that is open. */
function openDocument(chosen) {
  const { feature, documents, problem } = opened;
  const shown = documents.find(({ title }) => title === chosen);
  document.body.classList.add("reading");
  featureName.textContent = feature;
  documentButtons.replaceChildren(
    ...documents.map(({ title }) => drawDocumentButton(title, title === chosen)),
  );
  setText(readerMessage, messageFor(problem, shown));
  page.replaceChildren(...(shown?.content.parts ?? []).map(drawPart));
  page.scrollTop = 0;
  page.focus();
}
