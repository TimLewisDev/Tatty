/*
 * Opens a feature and draws its progress and its documents. Loaded after app.js, and
 * uses the helpers there.
 *
 * Where the reader has been is kept in the page's history, so that Back works
 * the same with the app's own button and with that of a phone. Each entry is
 * `{ steps, project, feature, view, document, place, over, beneath }`:
 * - `steps` is how far it is from the list, which is the entry with 0;
 * - `view` is "progress" for how far the feature is, and missing for a document;
 * - `document` is a title, and missing for the progress, and while the feature has
 *   nothing to show;
 * - `place` is what is at the top of the page: `{ at, below, under }`, or nothing
 *   for the start of it. `at` is the name of a heading, an item, a row or a unit,
 *   and `below` is how far it is scrolled past. Without `at`, that is from the
 *   start. `under` is the name of the heading above it;
 * - `over` is what is open on top: "sections" for the list of sections, "hand-over"
 *   for handing the feature over, "product" for the form for a product, or else a code, which always starts with a capital
 *   or a sign;
 * - `beneath` is the `steps` of the document under that.
 */

const reader = byId("reader");
const featureName = byId("feature-name");
const documentButtons = byId("documents");
const openSections = byId("open-sections");
const readerMessage = byId("reader-message");
const page = byId("page");
const sections = byId("sections");
const sectionButtons = byId("section-list");
const panel = byId("panel");
const panelTitle = byId("panel-title");
const panelSays = byId("panel-says");
const panelFrom = byId("panel-from");
const panelMessage = byId("panel-message");
const handOver = byId("hand-over");
const handOverProjects = byId("hand-over-projects");
const handOverStays = byId("hand-over-stays");
const handOverText = byId("hand-over-text");
const handOverMessage = byId("hand-over-message");

/** How long scrolling has to stop before the place is kept, in milliseconds. */
const SCROLL_REST = 200;

const NOT_COPIED =
  "Tatty couldn't copy the message. Select it and copy it yourself, then open the project.";

/**
 * The feature that was read last: `{ project, feature, documents, codes, progress,
 * claude, problem }`. Only a signed-off one has progress, and only an unfinished one whose
 * plan names its Claude Project has `claude`, the pages there and how to hand it over.
 * `outdated` is set when it has to be read again before it is used.
 */
let opened = null;
/** What is on the page now, to see whether something else has to be drawn. */
let drawn = null;
/** The same for the panel. */
let drawnPanel = null;
/** The same for handing over. */
let drawnHandOver = null;
/** The project that the feature is handed to: `{ name, address, message }`. */
let receiver = null;
/** The number of the newest reading. The answer of an older one is dropped. */
let newestReading = 0;
/** Starts the reading that is under way again. */
let startOver = null;
let placeTimer;
/** What to do once the list of sections or the panel has closed. */
let afterClosing = null;
/** The button in the list that opened a feature. Gets the focus back. */
let openedFrom = null;

/* Drawing. Every text is only ever set as text, never as HTML. */

/** One function for each kind of block. */
const PARTS = {
  heading: ({ level, anchor, text }) =>
    named(holding(`h${level}`, text.map(drawInline)), anchor),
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

/** One function for each kind of text in a line. */
const INLINES = {
  text: ({ text }) => document.createTextNode(text),
  code: ({ text }) => element("code", text),
  strong: ({ of }) => holding("strong", of.map(drawInline)),
  emphasis: ({ of }) => holding("em", of.map(drawInline)),
  struck: ({ of }) => holding("s", of.map(drawInline)),
  link: ({ to, of }) => drawLink(of.map(drawInline), () => follow(to)),
  cite: drawCite,
  break: () => document.createElement("br"),
};

function holding(tag, children) {
  const made = document.createElement(tag);
  made.append(...children);
  return made;
}

/** Gives something a name, so that the page can be scrolled to it. */
function named(made, place) {
  if (place !== null) made.dataset.place = place;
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

/**
 * A button in the text. Not an `<a>`, so that the window itself never leaves its
 * page, and not a `<button>`, because that is a box that can't wrap with the text.
 */
function drawLink(children, act) {
  const button = holding("span", children);
  button.className = "link";
  button.tabIndex = 0;
  button.setAttribute("role", "button");
  button.addEventListener("click", act);
  button.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    if (!event.repeat) act();
  });
  return button;
}

/** A code that something in the feature's documents explains. */
function drawCite({ code, setAsCode }) {
  const button = drawLink([setAsCode ? element("code", code) : code], () => openOver(code));
  button.setAttribute("aria-haspopup", "dialog");
  return button;
}

function drawList({ first, items }) {
  const list = holding(first === null ? "ul" : "ol", items.map(drawItem));
  if (first !== null) list.start = first;
  return list;
}

function drawItem({ checked, place, parts }) {
  const inside = parts.map(drawPart);
  if (checked === null) return named(holding("li", inside), place);
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = checked;
  box.disabled = true;
  const item = holding("li", [box, holding("div", inside)]);
  item.className = "task";
  return named(item, place);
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
  const drawnRows = rows.map(({ place, cells }) => named(drawRow("td", cells), place));
  table.append(holding("tbody", drawnRows));
  const wide = holding("div", [table]);
  wide.className = "wide";
  wide.tabIndex = 0;
  return wide;
}

function drawViewButton(title, current, open) {
  const button = element("button", title);
  button.type = "button";
  if (current) button.setAttribute("aria-current", "page");
  button.addEventListener("click", open);
  return button;
}

function drawSectionButton(heading) {
  const button = element("button", heading.textContent);
  button.type = "button";
  button.style.paddingLeft = `${Number(heading.tagName[1]) - 1}em`;
  button.addEventListener("click", () => {
    afterClosing = () => {
      goTo({ at: heading.dataset.place, below: 0 });
      page.focus();
    };
    sections.close();
  });
  return holding("li", [button]);
}

/**
 * Shows what a code says in the panel. The title of a section starts with its
 * code, so it takes the place of the code.
 */
function drawPanel(code, feature, { document: title, place, says }) {
  const next = JSON.stringify([code, feature, title, place, says]);
  if (drawnPanel === next) return;
  drawnPanel = next;
  panelTitle.replaceChildren(
    ...(says.kind === "section" ? says.title.map(drawInline) : [code]),
  );
  panelSays.replaceChildren(...drawSays(says));
  panelFrom.textContent = `${feature} · ${title}`;
  byId("go-to-it").onclick = () => leavePanelFor(title, { at: place, below: 0 });
  panel.scrollTop = 0;
  // The code that was tapped in the panel is gone, and had the focus.
  if (panel.open) byId("close-panel").focus();
}

function drawSays({ kind, text, cells }) {
  if (kind === "text") return [holding("p", text.map(drawInline))];
  if (kind !== "row") return [];
  const list = document.createElement("dl");
  for (const [heading, cell] of cells) {
    if (!cell.length) continue;
    if (heading) list.append(element("dt", heading));
    list.append(holding("dd", cell.map(drawInline)));
  }
  return [list];
}

/** Draws how far a feature is: the line from the list, and then its units. */
function drawProgress({ line, failure, unread, units }, codes) {
  const parts = [element("p", progressText(line))];
  if (failure !== null) parts.push(element("p", failure));
  if (unread !== null) parts.push(drawUnread(unread, say));
  if (units.length) {
    const list = holding("ul", units.map((unit) => drawUnit(unit, codes)));
    list.className = "units";
    parts.push(list);
  }
  return parts;
}

/** The buttons that open the feature's Claude pages, and the one that hands it over. */
function drawClaude({ project, thread }) {
  const buttons = [drawPageButton("Open project", project)];
  if (thread !== null) buttons.push(drawPageButton("Open planning thread", thread));
  const give = element("button", "Hand over");
  give.type = "button";
  give.setAttribute("aria-haspopup", "dialog");
  give.addEventListener("click", () => openOver("hand-over"));
  buttons.push(give);
  const row = holding("div", buttons);
  row.className = "buttons";
  return row;
}

/** A button that opens a page in the browser. */
function drawPageButton(title, address) {
  const button = element("button", title);
  button.type = "button";
  button.addEventListener("click", () => follow({ kind: "web", address }));
  return button;
}

/**
 * Draws the projects that can get the feature, and the message for the chosen one. While
 * it is open, that stays the same one if it is still there. Otherwise it is the first.
 */
function drawHandOver({ hand_over: receivers, stays }) {
  const next = JSON.stringify([receivers, stays]);
  if (handOver.open && drawnHandOver === next) return;
  drawnHandOver = next;
  const before = handOver.open ? receiver.address : null;
  const chosen = receivers.find(({ address }) => address === before) ?? receivers[0];
  const hadFocus = handOverProjects.contains(document.activeElement);
  handOverProjects.replaceChildren(
    ...(receivers.length > 1
      ? receivers.map((one) => drawReceiver(one, one === chosen))
      : [element("p", chosen.name)]),
  );
  if (hadFocus) (handOverProjects.querySelector(":checked") ?? byId("copy-and-open")).focus();
  setText(handOverStays, stays ?? "");
  chooseReceiver(chosen);
}

function drawReceiver(one, isChosen) {
  const choice = document.createElement("input");
  choice.type = "radio";
  choice.name = "receiver";
  choice.checked = isChosen;
  choice.addEventListener("change", () => chooseReceiver(one));
  return holding("label", [choice, element("span", one.name)]);
}

function chooseReceiver(one) {
  receiver = one;
  setText(handOverText, one.message);
  setText(handOverMessage, "");
}

/** Copies before the browser opens, because that takes the focus away. */
async function copyAndOpen() {
  const { address, message: text } = receiver;
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    say(NOT_COPIED);
    return;
  }
  await follow({ kind: "web", address });
}

function drawUnit({ id, name, state, lines, left, address, thread }, codes) {
  // Only a code that something explains leads to a section.
  const section = Object.hasOwn(codes, id) ? codes[id] : null;
  const open = () => openDocument(section.document, { at: section.place, below: 0 });
  const title = section ? drawLink([name], open) : element("span", name);
  title.classList.add("unit");
  const status = element("span", state);
  status.className = "status";
  const parts = [title, status, ...lines.map(drawLine)];
  if (left.length) {
    const boxes = holding("ul", left.map((text) => element("li", text)));
    parts.push(drawLine("For you to check:"), boxes);
  }
  const buttons = [];
  if (address !== null) buttons.push(drawPageButton("Open pull request", address));
  if (thread !== null) buttons.push(drawPageButton("Open thread", thread));
  if (buttons.length) {
    const row = holding("div", buttons);
    row.className = "buttons";
    parts.push(row);
  }
  return named(holding("li", parts), id);
}

/** What to say instead of a document, or nothing. */
function messageFor(problem, shown) {
  if (problem) return problem;
  if (!shown) return "There is nothing to read here yet.";
  if (shown.content.kind !== "unreadable") return "";
  return `Tatty can't read this document: ${shown.content.reason}.`;
}

/* Reading. */

/** Whether two entries of the history show the same document, or both the progress. */
function sameDocument(one, other) {
  return (
    one.project === other.project &&
    one.feature === other.feature &&
    one.view === other.view &&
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
  const { documents = [], codes = {}, progress = null, claude = null } = found ?? {};
  const outdated = problem !== null;
  opened = { project, feature, documents, codes, progress, claude, problem, outdated };
  show();
}

/** What a feature opens with: its progress if it has any, or else its first document. */
function firstView({ progress, documents }) {
  return progress ? { view: "progress" } : { document: documents[0]?.title };
}

/** Opens a feature. */
function openFeature(project, feature, from) {
  read(project, feature, () => {
    openedFrom = from;
    addEntry({ project, feature, ...firstView(opened) });
    showOpened(history.state.place);
    page.focus();
  });
}

/** Opens a document of the feature that is open, at `place` if there is one. */
function openDocument(title, place) {
  openView({ document: title, place });
}

/** Opens the progress or a document of the feature that is open. */
function openView(view) {
  const { project, feature } = history.state;
  addEntry({ project, feature, ...view });
  showEntry();
  page.focus();
}

/** Opens a document, after closing the panel if that is open. */
function leavePanelFor(title, place) {
  if (!panel.open) return openDocument(title, place);
  afterClosing = () => openDocument(title, place);
  panel.close();
}

/** Goes where a link leads. */
async function follow(to) {
  say("");
  if (to.kind === "document") {
    leavePanelFor(to.title, to.anchor === null ? null : { at: to.anchor, below: 0 });
  } else if (to.kind === "web") {
    try {
      await invoke("open_link", { address: to.address });
    } catch (problem) {
      say(String(problem));
    }
  } else {
    say("Tatty can't show this. It isn't one of this feature's documents.");
  }
}

/** Shows a message where it can be seen: in the dialog that is open, if there is one. */
function say(text) {
  const inDialog = handOver.open ? handOverMessage : panelMessage;
  setText(handOver.open || panel.open ? inDialog : readerMessage, text);
}

/**
 * Adds an entry to the history, unless it is for what is open already and names no
 * place in it.
 */
function addEntry({ place, ...entry }) {
  keepPlace();
  if (place === undefined && sameDocument(entry, history.state)) return;
  const steps = history.state.steps + 1;
  history.pushState({ ...entry, steps, place: place ?? null }, "");
}

/** Opens something on top of the document. `over` says what, as in an entry. */
function openOver(over) {
  keepPlace();
  const { state } = history;
  if (state.over === over) return;
  const beneath = state.over ? state.beneath : state.steps;
  history.pushState({ ...state, steps: state.steps + 1, over, beneath }, "");
  showEntry();
}

/** Goes back to the document, past everything that was opened on top of it. */
function leaveOver() {
  const { steps, over, beneath } = history.state ?? {};
  if (over) history.go(beneath - steps);
}

/** The dialog that shows what is open on top. */
function dialogFor(over) {
  if (!over) return null;
  return { sections, "hand-over": handOver, product: productForm }[over] ?? panel;
}

/** Shows what the current entry of the history says. */
function showEntry() {
  // Whatever was still being read or kept was for another entry.
  clearTimeout(placeTimer);
  newestReading++;
  startOver = null;
  const entry = history.state;
  const over = dialogFor(entry?.over);
  for (const dialog of [sections, panel, handOver, productForm]) {
    if (dialog !== over) dialog.close();
  }
  // Only its button opens the form, so that it never comes back with old entries.
  if (over === productForm && !productForm.open) return leaveOver();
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
 * Without a place, the reader keeps the one they are at.
 */
function showOpened(place) {
  const { project, feature, documents, codes, progress, claude, problem } = opened;
  let entry = history.state;
  if (entry.view && !progress && !problem) {
    // It isn't signed off any more.
    place = null;
    entry = { ...entry, view: undefined, place };
  }
  if (!entry.view && entry.document === undefined) entry = { ...entry, ...firstView(opened) };
  if (!sameDocument(entry, history.state)) history.replaceState(entry, "");
  const shown = documents.find(({ title }) => title === entry.document);
  if (!shown && !problem && entry.document !== undefined) {
    returnToList(`${entry.document} of ${feature} isn't there any more.`);
    return;
  }

  const shownProgress = entry.view ? progress : null;
  const first = firstView(opened);
  const isFirst = entry.view === first.view && entry.document === first.document;
  const shownClaude = isFirst ? claude : null;

  document.body.classList.add("reading");
  const titles = documents.map(({ title }) => title);
  const next = {
    project,
    feature,
    view: entry.view,
    document: entry.document,
    bar: JSON.stringify([feature, progress !== null, titles, entry.view, entry.document]),
    text: JSON.stringify([problem, shownClaude, shownProgress ? [progress, codes] : shown]),
  };
  if (drawn?.bar !== next.bar) {
    featureName.textContent = feature;
    const buttons = titles.map((title) =>
      drawViewButton(title, title === entry.document, () => openDocument(title)),
    );
    if (progress) {
      const open = () => openView({ view: "progress" });
      buttons.unshift(drawViewButton("Progress", Boolean(entry.view), open));
    }
    documentButtons.replaceChildren(...buttons);
  }
  const changed = !drawn || !sameDocument(drawn, next) || drawn.text !== next.text;
  // This also takes away what was said about a link.
  setText(readerMessage, shownProgress ? "" : messageFor(problem, shown));
  setText(panelMessage, "");
  if (changed) {
    // Found in the old text, to go back to it in the new one.
    if (place === undefined) {
      keepPlace();
      place = history.state.place;
    }
    const hadFocus = page.contains(document.activeElement);
    page.replaceChildren(
      ...(shownClaude ? [drawClaude(shownClaude)] : []),
      ...(shownProgress
        ? drawProgress(shownProgress, codes)
        : (shown?.content.parts ?? []).map(drawPart)),
    );
    // What had the focus is gone when the progress arrives.
    if (hadFocus) page.focus();
    const headings = [...page.querySelectorAll("h1, h2, h3, h4, h5, h6")];
    sectionButtons.replaceChildren(...headings.map(drawSectionButton));
    openSections.hidden = !headings.length;
  }
  drawn = next;
  if (place !== undefined) goTo(place);

  if (entry.over === "sections") {
    if (!sections.open) sections.showModal();
  } else if (entry.over === "hand-over") {
    // After an update, the plan may name no project any more.
    if (!claude) return leaveOver();
    drawHandOver(claude);
    if (!handOver.open) handOver.showModal();
  } else if (entry.over === "product") {
    // The form doesn't depend on the feature.
  } else if (entry.over) {
    const definition = codes[entry.over];
    // After an update, nothing may explain the code any more.
    if (!definition) return leaveOver();
    drawPanel(entry.over, feature, definition);
    if (!panel.open) panel.showModal();
  } else if (afterClosing) {
    const next = afterClosing;
    afterClosing = null;
    next();
  }
}

/**
 * Scrolls to a place. Without its item or row, that is the heading above it, and
 * without that too the start of the document.
 */
function goTo(place) {
  if (!place) {
    page.scrollTop = 0;
  } else if (place.at === undefined) {
    page.scrollTop = place.below;
  } else {
    const found = page.querySelector(`[data-place="${CSS.escape(place.at)}"]`);
    if (found) page.scrollTop += place.below - distanceTo(found);
    else goTo(place.under === undefined ? null : { at: place.under, below: 0 });
  }
}

/** What is at the top of the page now. */
function currentPlace() {
  // Scrolling to something can end a fraction of a pixel before it.
  const above = [...page.querySelectorAll("[data-place]")].filter(
    (part) => distanceTo(part) > -1,
  );
  const last = above.at(-1);
  if (!last) return { below: page.scrollTop };
  const place = { at: last.dataset.place, below: distanceTo(last) };
  const heading = above.findLast((part) => part.matches("h1, h2, h3, h4, h5, h6"));
  if (heading && heading !== last) place.under = heading.dataset.place;
  return place;
}

/** How far the top of the page is past something in the document. */
function distanceTo(part) {
  return page.getBoundingClientRect().top - part.getBoundingClientRect().top;
}

/** Leaves the list alone on the page, and no text of a plan behind. */
function closeReader() {
  const hadFocus = reader.contains(document.activeElement);
  document.body.classList.remove("reading");
  opened = drawn = drawnPanel = drawnHandOver = receiver = afterClosing = null;
  featureName.textContent = "";
  setText(readerMessage, "");
  documentButtons.replaceChildren();
  sectionButtons.replaceChildren();
  page.replaceChildren();
  panelTitle.replaceChildren();
  panelSays.replaceChildren();
  panelFrom.textContent = "";
  setText(panelMessage, "");
  handOverProjects.replaceChildren();
  setText(handOverStays, "");
  setText(handOverText, "");
  setText(handOverMessage, "");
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

/** Goes back to the list, past everything that is open, and waits until it is there. */
function backToList(reason) {
  if (!history.state.steps) return Promise.resolve();
  const there = new Promise((resolve) => {
    window.addEventListener("popstate", resolve, { once: true });
  });
  returnToList(reason);
  return there;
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

/** Keeps the place in what is open in its entry. */
function keepPlace() {
  clearTimeout(placeTimer);
  // A document that couldn't be read just now has no place to replace the old one.
  if (drawn && sameDocument(drawn, history.state) && page.childElementCount) {
    history.replaceState({ ...history.state, place: currentPlace() }, "");
  }
}

window.addEventListener("popstate", showEntry);
page.addEventListener("scroll", () => {
  clearTimeout(placeTimer);
  placeTimer = setTimeout(keepPlace, SCROLL_REST);
});
byId("back").addEventListener("click", () => history.back());
openSections.addEventListener("click", () => openOver("sections"));
byId("close-sections").addEventListener("click", () => sections.close());
byId("close-panel").addEventListener("click", () => panel.close());
byId("close-hand-over").addEventListener("click", () => handOver.close());
byId("copy-and-open").addEventListener("click", copyAndOpen);
// Close, Escape and a choice all end here. After Back, the entry of what was open
// has been left already.
sections.addEventListener("close", leaveOver);
panel.addEventListener("close", leaveOver);
handOver.addEventListener("close", leaveOver);
productForm.addEventListener("close", () => {
  // It can be open again by now, after a product was removed.
  if (!productForm.open) leaveOver();
});
