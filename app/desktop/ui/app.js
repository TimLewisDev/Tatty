const { invoke } = window.__TAURI__.core;

/** Whether this is the app on a phone. What only a phone gets depends on this. */
const onPhone = navigator.userAgent.includes("Android");
document.documentElement.classList.toggle("phone", onPhone);

const byId = (id) => document.getElementById(id);
const message = byId("message");
const code = byId("code");
const leftOut = byId("left-out");
const productName = byId("product-name");
const linked = byId("linked");
const noCode = byId("no-code");
const got = byId("got");
const others = byId("others");
const unread = byId("unread");
const openCode = byId("open-code");
const openAccess = byId("open-access");
const openAuthorizations = byId("open-authorizations");
const addProduct = byId("add-product");
const editProduct = byId("edit-product");
const cancel = byId("cancel");
const signIn = byId("sign-in");
const switchProduct = byId("switch");
const refresh = byId("refresh");
const signOut = byId("sign-out");
const projects = byId("projects");
const productForm = byId("product-form");
const formTitle = byId("form-title");
const formMessage = byId("form-message");
const formFields = byId("form-fields");
const formPlans = byId("form-plans");
const formCode = byId("form-code");
const formTyped = byId("form-typed");
const formName = byId("form-name");
const formSave = byId("form-save");
const formRemove = byId("form-remove");
const formAccess = byId("form-access");
const formMissing = byId("form-missing");
const formSure = byId("form-sure");
const formQuestion = byId("form-question");
const version = byId("version");
const newVersion = byId("new-version");
const newVersionLine = byId("new-version-line");
const changes = byId("changes");
const changeList = byId("change-list");
const install = byId("install");
const installMessage = byId("install-message");
const howToAllow = byId("how-to-allow");

/** How long Tatty keeps checking by itself, in milliseconds. */
const LONGEST_WAIT = 15 * 60 * 1000;
const ACCESS_SECONDS = 10;

const ENTER_CODE = "Enter this code on GitHub:";
const RAN_OUT = "The code has run out. Sign in again to get a new one.";
const CHOOSE = "Choose a product.";
// The sign after the hyphen keeps the ending in one line.
const NO_PLANS =
  "Tatty can't see a plans repository that you haven't added yet. Its name has to end in " +
  "-\u2060plans. Give Tatty access to it on GitHub.";
const LOOKING = "Looking for your repositories…";
/** The choice of a code repository that is typed. No repository has this name. */
const TYPED = "typed";
const REFUSED = "GitHub didn't get your approval. Sign in again to get a new code.";

const ALLOW = "Allow Tatty to install apps. Then come back and press Update again.";
const STILL_NEWER = "A newer version has come out. Press Update to get it.";
const INSTALLING =
  "Android is installing it, and may ask you first. Tatty closes for that. " +
  "Open it again afterwards.";
/** What Android answers if it didn't install the update. */
const NOT_INSTALLED = {
  cancelled: "The update was cancelled.",
  blocked: "Android didn't allow the update, because Tatty isn't registered with Google.",
  offline: "Android couldn't check the update without a connection. Try again.",
};

/** Makes an element that holds text. Names are never read as HTML. */
function element(tag, text) {
  const made = document.createElement(tag);
  made.textContent = text;
  return made;
}

/** Sets a text only when it changes, so that it isn't read out again. */
function setText(place, text) {
  if (place.textContent !== text) place.textContent = text;
}

/** Draws a line of its own under a feature: how far it is, or what it waits for. */
function drawLine(text) {
  const line = element("span", text);
  line.className = "line";
  return line;
}

/** Writes a time as the person is used to. */
function timeText(time) {
  return new Date(time).toLocaleString();
}

/** Says how far a feature is, and from when that is if it may be out of date. */
function progressText({ text, asOf, access }) {
  const time = asOf === null ? null : `as of ${timeText(asOf)}`;
  return [text, time, access].filter((part) => part !== null).join(" · ");
}

/** Writes what is known about a feature into its button. */
function fillFeature(button, feature) {
  const status = element("span", feature.status);
  status.className = "status";
  const progress = feature.progress === null ? [] : [progressText(feature.progress)];
  const lines = [...progress, ...feature.links].map(drawLine);
  button.replaceChildren(element("span", feature.name), status, ...lines);
}

function drawProject(project) {
  const section = document.createElement("section");
  const features = document.createElement("ul");
  for (const feature of project.features) {
    const item = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.addEventListener("click", () => openFeature(project.name, feature.name, button));
    item.append(button);
    features.append(item);
  }
  section.append(element("h2", project.name), features);
  return section;
}

/** Draws another product to choose. */
function drawOther(name) {
  const button = element("button", name);
  button.type = "button";
  button.addEventListener("click", () => run((over) => changeProduct(over, name)));
  return button;
}

/**
 * Draws why a code repository can't be read, with the button that helps. `tell` shows
 * what goes wrong with that.
 */
function drawUnread({ repository, message, button: words }, tell) {
  const place = document.createElement("div");
  const button = element("button", words);
  button.type = "button";
  // Not an action of its own, because it must not end one that is under way.
  button.addEventListener("click", () =>
    openOnGitHub("open_repository_access", { repository }, tell),
  );
  place.append(element("p", message), button);
  return place;
}

/** The projects in the list, to see whether they have changed. */
let drawnProjects;

/** The names in the list, in their order. */
let drawnNames;

/**
 * Draws the list only if it changed. While it has the same features, their buttons
 * stay, so that the one in use keeps the focus when the progress arrives.
 */
function drawProjects(found) {
  const next = JSON.stringify(found);
  if (next === drawnProjects) return;
  drawnProjects = next;
  const names = JSON.stringify(found.map((p) => [p.name, p.features.map((f) => f.name)]));
  if (names !== drawnNames) projects.replaceChildren(...found.map(drawProject));
  drawnNames = names;
  const buttons = projects.querySelectorAll("button");
  found.flatMap((p) => p.features).forEach((feature, i) => fillFeature(buttons[i], feature));
}

/** What is drawn about the code repositories, to see the same. */
let drawnUnread;

/** Draws which code repositories lack access, and which aren't the product's. */
function drawCode(view) {
  const next = JSON.stringify([view.unread, view.otherCode]);
  if (next === drawnUnread) return;
  drawnUnread = next;
  unread.replaceChildren(
    ...view.unread.map((one) => drawUnread(one, sayInList)),
    ...view.otherCode.map((text) => element("p", text)),
  );
}

/** What is drawn, apart from a choice of another product. */
let shownView;

/** Draws the header and the list, without a sign-in or a choice that is under way. */
function draw(view) {
  shownView = view;
  setText(message, view.message ?? "");
  setText(code, "");
  setText(leftOut, view.leftOut ?? "");
  const { product } = view;
  setText(productName, product?.name ?? "Tatty");
  setText(linked, product ? [product.plans, product.code].filter(Boolean).join(" · ") : "");
  noCode.hidden = !view.signedIn || !product || product.code !== null;
  setText(got, view.got === null ? "" : `Last updated ${timeText(view.got)}`);
  const choice = view.signedIn && !product;
  others.replaceChildren(...(choice ? view.others.map(drawOther) : []));
  drawCode(view);
  drawProjects(view.projects);

  openCode.hidden = cancel.hidden = openAuthorizations.hidden = true;
  openAccess.hidden = !view.noAccess;
  addProduct.hidden = !choice;
  editProduct.hidden = true;
  signIn.hidden = view.signedIn;
  switchProduct.hidden = refresh.hidden = !view.signedIn || !product;
  signOut.hidden = !view.signedIn;
}

/** Turns the buttons of the header off or on, apart from Cancel. */
function setBusy(busy) {
  for (const button of document.querySelectorAll("header button")) {
    button.disabled = busy && button !== cancel;
  }
}

/** The number of the newest action. An older one is over, and draws nothing. */
let newest = 0;
let timer;

/**
 * Runs one action at a time, with the header's buttons off until it is done. It
 * takes the place of one that is still waiting. `action` gets a function that says
 * whether something else has taken its own place. Reading a plan isn't such an
 * action, so it works meanwhile.
 */
async function run(action) {
  const number = ++newest;
  const over = () => number !== newest;
  clearTimeout(timer);
  setBusy(true);
  try {
    await action(over);
  } catch (problem) {
    if (!over()) setText(message, String(problem));
  } finally {
    if (!over()) setBusy(false);
  }
}

/** Draws the plans on this PC, and then the current ones. */
async function showPlans(over) {
  const view = await invoke("plans");
  if (over()) return;
  draw(view);
  if (!view.signedIn) return;
  if (view.product) await update(over);
  else if (!view.others.length) openForm(null);
}

/** Gets the current plans, and then how far they are built. */
async function update(over) {
  const view = await invoke("update");
  if (over()) return;
  draw(view);
  readAgain();
  await followBuild(over);
}

/** Gets how far the plans in the list are built, if there are any. */
async function followBuild(over) {
  if (shownView.signedIn && shownView.product) await updateProgress(over);
}

/**
 * Gets how far the plans are built. This can take a while, so the buttons work
 * meanwhile, and whatever they start takes its place.
 */
async function updateProgress(over) {
  setBusy(false);
  const view = await invoke("update_progress");
  if (over()) return;
  const { projects, unread, otherCode } = view;
  shownView = { ...shownView, projects, unread, otherCode };
  // Its message would wipe out what the update has just said.
  drawCode(view);
  drawProjects(view.projects);
  readAgain();
}

/** Lets the person choose another product, or add or change one. */
function chooseProduct() {
  setText(message, CHOOSE);
  others.replaceChildren(...shownView.others.map(drawOther));
  editProduct.textContent = `Edit ${shownView.product.name}`;
  addProduct.hidden = editProduct.hidden = cancel.hidden = false;
  switchProduct.hidden = refresh.hidden = signOut.hidden = true;
}

/** Shows another product. If that fails, the one from before stays. */
async function changeProduct(over, name) {
  cancel.hidden = true;
  const leaving = `Getting the plans of ${name}…`;
  await backToList(leaving);
  setText(message, leaving);
  const view = await invoke("change_product", { name });
  if (over()) return;
  await showProduct(over, view, !view.failed);
}

/** Draws a product after a change. Nothing of another one may stay open. */
async function showProduct(over, view, another) {
  // The list works meanwhile, so a feature may have been opened.
  if (another) await backToList("");
  if (over()) return;
  draw(view);
  if (another) projects.scrollTop = 0;
  await followBuild(over);
}

/* The form for a product. */

/** The product that is changed in the form, or `null` for a new one. */
let edited = null;

/** What a new product can be linked to, once that is known. */
let linkable = null;

/** What the form filled in by itself. The person's own choice is never replaced. */
let filledIn = { name: "", code: "" };

/** When to stop looking for a plans repository by itself. */
let formEnd;
let formTimer;

/** The number of the newest look. The answer to an older one is ignored. */
let newestLook = 0;

/** Opens the form, for a new product without one. */
function openForm(product) {
  edited = product;
  linkable = null;
  filledIn = { name: "", code: "" };
  formEnd = Date.now() + LONGEST_WAIT;
  formTitle.textContent = product ? "Edit product" : "Add product";
  formSave.textContent = product ? "Save" : "Add";
  formName.value = product?.name ?? "";
  formTyped.value = "";
  setText(formMessage, "");
  formPlans.replaceChildren();
  formCode.replaceChildren();
  formFields.disabled = false;
  formPlans.disabled = product !== null;
  formRemove.hidden = !product;
  formSure.hidden = true;
  drawForm();
  if (product) {
    formPlans.value = product.plans;
    formCode.value = product.code ?? "";
  }
  checkForm();
  productForm.showModal();
  openOver("product");
  look();
}

/** Fills a choice, and keeps what was chosen if it is still there. */
function fillChoice(choice, names, more = []) {
  const before = choice.value;
  const options = [["", "Choose one"], ...names.map((name) => [name, name]), ...more];
  choice.replaceChildren(
    ...options.map(([value, text]) => {
      const option = element("option", text);
      option.value = value;
      return option;
    }),
  );
  choice.value = options.some(([value]) => value === before) ? before : "";
}

/** Draws what can be chosen, and what is missing for it. */
function drawForm() {
  const plans = edited ? [edited.plans] : (linkable?.plans ?? []).map((one) => one.repository);
  const code = new Set(linkable?.code ?? []);
  if (edited?.code) code.add(edited.code);
  fillChoice(formPlans, plans);
  fillChoice(formCode, [...code], [[TYPED, "Another one…"]]);
  formFields.hidden = !edited && !plans.length;
  formAccess.hidden = edited !== null || linkable === null;
  formMissing.hidden = formFields.hidden;
}

/** Looks for the repositories, and again by itself until there is one with plans. */
async function look() {
  clearTimeout(formTimer);
  const number = ++newestLook;
  if (!edited && !linkable) setText(formMessage, LOOKING);
  let found;
  try {
    found = await invoke("linkable");
  } catch (problem) {
    const view = await invoke("plans");
    if (number !== newestLook || !productForm.open) return;
    if (!view.signedIn) return leaveForm(view);
    // In the form for a change, a code repository can still be typed.
    linkable ??= { plans: [], code: [] };
    setText(formMessage, String(problem));
  }
  if (number !== newestLook || !productForm.open) return;
  if (found) {
    linkable = found;
    setText(formMessage, edited || found.plans.length ? "" : NO_PLANS);
  }
  drawForm();
  checkForm();
  if (!edited && !linkable.plans.length && Date.now() < formEnd) {
    formTimer = setTimeout(look, ACCESS_SECONDS * 1000);
  }
}

/** The sign-in has ended, so there is nothing to fill in any more. */
function leaveForm(view) {
  productForm.close();
  draw(view);
}

/** Fills in what follows from the plans repository, unless the person did. */
function fillIn() {
  const chosen = linkable.plans.find((one) => one.repository === formPlans.value);
  const next = { name: chosen?.name ?? "", code: chosen?.code ?? "" };
  if (!formName.value.trim() || formName.value === filledIn.name) formName.value = next.name;
  if (!formCode.value || formCode.value === filledIn.code) formCode.value = next.code;
  filledIn = next;
  checkForm();
}

/** What the form says. */
function inForm() {
  const typed = formCode.value === TYPED;
  return {
    name: formName.value.trim(),
    plans: formPlans.value,
    code: typed ? formTyped.value.trim() : formCode.value,
  };
}

/** Lets the person go on only when nothing is missing. */
function checkForm() {
  formTyped.hidden = formCode.value !== TYPED;
  const { name, plans, code } = inForm();
  formSave.disabled = !name || !plans || !code;
}

/** Adds or changes the product. If that fails, the form stays as it was filled in. */
async function saveProduct(over) {
  const product = inForm();
  const view = await changeInForm(
    edited ? "edit_product" : "add_product",
    edited ? { name: edited.name, product } : { product },
    edited ? "Saving…" : `Getting the plans of ${product.name}…`,
  );
  if (over()) return;
  if (view.failed) return stayInForm(over, view);
  const another = !edited;
  if (!another) productForm.close();
  await showProduct(over, view, another);
}

/** Takes the product off the device, and lets the person go on with another one. */
async function removeProduct(over) {
  const view = await changeInForm("remove_product", { name: edited.name }, "Removing…");
  if (over()) return;
  if (view.failed) return stayInForm(over, view);
  await showProduct(over, view, true);
  if (!over() && view.signedIn && !view.others.length) openForm(null);
}

/** Runs a command, with the form off meanwhile. */
async function changeInForm(command, given, meanwhile) {
  // A look that is under way would take the message away.
  newestLook++;
  clearTimeout(formTimer);
  formFields.disabled = true;
  formSure.hidden = true;
  setText(formMessage, meanwhile);
  try {
    return await invoke(command, given);
  } catch (problem) {
    return { ...shownView, failed: true, message: String(problem) };
  } finally {
    formFields.disabled = false;
  }
}

/** Says in the form why nothing was changed. */
async function stayInForm(over, view) {
  if (!view.signedIn) return leaveForm(view);
  setText(productForm.open ? formMessage : message, view.message);
  await followBuild(over);
}

async function startSignIn(over) {
  const toEnter = await invoke("start_sign_in");
  if (over()) return;
  setText(message, ENTER_CODE);
  setText(code, toEnter.code);
  openCode.hidden = cancel.hidden = false;
  signIn.hidden = openAuthorizations.hidden = true;
  checkCodeLater(over, toEnter.seconds, Date.now() + LONGEST_WAIT);
}

function checkCodeLater(over, seconds, end) {
  timer = setTimeout(() => checkCode(over, seconds, end), seconds * 1000);
}

async function checkCode(over, seconds, end) {
  let answer;
  let problem = "";
  try {
    answer = await invoke("check_sign_in");
  } catch (reason) {
    // The code still works, so the wait goes on.
    answer = { state: "waiting", seconds };
    problem = `${reason} `;
  }
  if (over()) return;
  if (answer.state === "signedIn") {
    run(showPlans);
  } else if (answer.state === "waiting" && Date.now() < end) {
    setText(message, problem + ENTER_CODE);
    checkCodeLater(over, answer.seconds, end);
  } else {
    run((over) => endSignIn(over, answer.state === "refused" ? REFUSED : RAN_OUT));
  }
}

/** Forgets the code, and says why unless the person cancelled. */
async function endSignIn(over, reason) {
  await invoke("cancel_sign_in");
  await showPlans(over);
  if (!over() && reason && !signIn.hidden) setText(message, reason);
}

/** Stops waiting for the code, or leaves the choice of another product. */
function stopWaiting() {
  if (code.textContent) {
    run(endSignIn);
  } else {
    draw(shownView);
  }
}

async function endOnThisPc(over) {
  const view = await invoke("sign_out");
  if (over()) return;
  draw(view);
  openAuthorizations.hidden = view.signedIn;
  readAgain();
}

/** Puts the code on the clipboard. Without that, it can still be typed over. */
async function copyCode() {
  try {
    await navigator.clipboard.writeText(code.textContent);
  } catch {}
}

/** Copies before the browser opens, because that takes the focus away. */
async function openCodePage() {
  await copyCode();
  await openPage("code");
}

/**
 * Gets the current plans when the person comes back to the app. An action or a wait
 * that is under way goes on instead, because `run` would end it. Getting the progress
 * is no reason to wait: the buttons are on by then, and it starts over.
 */
function comeBack() {
  if (document.visibilityState !== "visible") return;
  const signedIn = !signOut.hidden;
  const running = refresh.disabled;
  const waiting = !cancel.hidden;
  if (running) return;
  // Access may have been given meanwhile.
  if (productForm.open && !formAccess.hidden) look();
  if (signedIn && !waiting && shownView.product) run(update);
}

/** Opens one of GitHub's pages. A wait that is under way goes on. */
function openPage(page) {
  return openOnGitHub("open_page", { page }, sayInList);
}

function sayInList(text) {
  setText(message, text);
}

async function openOnGitHub(command, names, tell) {
  try {
    await invoke(command, names);
  } catch (problem) {
    tell(String(problem));
  }
}

/** The installed version: `{ line, comparable }`. */
let installed = null;

/** Whether the last look found nothing newer. Unknown after one that failed. */
let upToDate = false;

function drawVersion() {
  if (installed === null) return;
  const { line, comparable } = installed;
  setText(version, comparable && upToDate ? `${line} · up to date` : line);
}

async function showVersion() {
  installed = await invoke("installed_version");
  drawVersion();
}

/** The newer version that is drawn, if there is one. */
let offered = null;

/** Whether Tatty is getting an update. Nothing may take its line away meanwhile. */
let updating = false;

/** The number of the newest press of Update. The answer to an older one is ignored. */
let newestPress = 0;

function sayOfUpdate(text) {
  setText(installMessage, text);
  howToAllow.hidden = true;
}

/** Draws the line about a newer version. `null` takes it away. */
function drawNewVersion(found) {
  offered = found;
  newVersion.hidden = found === null;
  sayOfUpdate("");
  setText(newVersionLine, found?.line ?? "");
  const titles = found?.changes ?? [];
  changeList.replaceChildren(...titles.map((title) => element("li", title)));
  changes.hidden = titles.length === 0;
  changes.open = false;
}

/**
 * Looks for a newer version of Tatty. It isn't an action for `run`, because neither
 * may end the other. If it fails, the line about a newer version stays as it is.
 */
async function lookForNewVersion() {
  if (updating) return;
  let found;
  try {
    found = await invoke("find_new_version");
  } catch {
    upToDate = false;
    drawVersion();
    return;
  }
  upToDate = found === null;
  drawVersion();
  // The version that is drawn keeps its message.
  if (updating || found?.build === offered?.build) return;
  newestPress++;
  install.disabled = false;
  drawNewVersion(found);
}

/** Downloads the version in the line and hands it to Android, which closes Tatty. */
async function installUpdate() {
  const press = ++newestPress;
  updating = true;
  install.disabled = true;
  sayOfUpdate("");
  try {
    if (!(await invoke("prepare_update"))) return sayOfUpdate(ALLOW);
    sayOfUpdate(`Downloading ${offered.megabytes} MB. Keep Tatty open…`);
    const newer = await invoke("download_update", { build: offered.build });
    if (newer !== null) {
      drawNewVersion(newer);
      return sayOfUpdate(STILL_NEWER);
    }
    // From here on, Android's question can be left without an answer.
    updating = false;
    sayOfUpdate(INSTALLING);
    const answer = await invoke("install_update");
    if (press !== newestPress) return;
    sayOfUpdate(NOT_INSTALLED[answer]);
    howToAllow.hidden = answer !== "blocked";
  } catch (problem) {
    if (press === newestPress) sayOfUpdate(String(problem));
  } finally {
    if (press === newestPress) {
      updating = false;
      install.disabled = false;
    }
  }
}

/** Looks again when the person comes back, also from Android's setting or question. */
function comeBackToUpdate() {
  if (document.visibilityState !== "visible") return;
  if (!updating) install.disabled = false;
  lookForNewVersion();
}

openCode.addEventListener("click", openCodePage);
openAccess.addEventListener("click", () => openPage("access"));
openAuthorizations.addEventListener("click", () => openPage("authorizations"));
addProduct.addEventListener("click", () => openForm(null));
editProduct.addEventListener("click", () => openForm(shownView.product));
byId("link-code").addEventListener("click", () => openForm(shownView.product));
byId("close-form").addEventListener("click", () => productForm.close());
productForm.addEventListener("close", () => clearTimeout(formTimer));
formPlans.addEventListener("change", fillIn);
productForm.addEventListener("input", checkForm);
formCode.addEventListener("change", () => {
  checkForm();
  if (!formTyped.hidden) formTyped.focus();
});
productForm.querySelector("form").addEventListener("submit", (event) => {
  // The page stays where it is.
  event.preventDefault();
  run(saveProduct);
});
formRemove.addEventListener("click", () => {
  const device = onPhone ? "phone" : "PC";
  formQuestion.textContent = `Remove ${edited.name} from this ${device}? Nothing changes on GitHub.`;
  formSure.hidden = false;
  byId("form-keep").focus();
});
byId("form-keep").addEventListener("click", () => (formSure.hidden = true));
byId("form-do-remove").addEventListener("click", () => run(removeProduct));
byId("form-give").addEventListener("click", () =>
  openOnGitHub("open_page", { page: "access" }, (text) => setText(formMessage, text)),
);
byId("form-again").addEventListener("click", look);
cancel.addEventListener("click", stopWaiting);
signIn.addEventListener("click", () => run(startSignIn));
switchProduct.addEventListener("click", chooseProduct);
refresh.addEventListener("click", () => run(update));
signOut.addEventListener("click", () => run(endOnThisPc));
install.addEventListener("click", installUpdate);
howToAllow.addEventListener("click", () =>
  openOnGitHub("open_page", { page: "blocked" }, sayOfUpdate),
);
if (onPhone) {
  document.addEventListener("visibilitychange", comeBack);
  document.addEventListener("visibilitychange", comeBackToUpdate);
  refresh.addEventListener("click", lookForNewVersion);
}

// By then the reader is loaded too.
document.addEventListener("DOMContentLoaded", () => {
  // A page that was loaded again can be in the middle of its old history.
  if (history.state?.steps) history.go(-history.state.steps);
  else history.replaceState({ steps: 0 }, "");
  showVersion();
  run(showPlans);
  if (onPhone) lookForNewVersion();
});
