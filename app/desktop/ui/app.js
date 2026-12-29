const { invoke } = window.__TAURI__.core;

/** Whether this is the app on a phone. What only a phone gets depends on this. */
const onPhone = navigator.userAgent.includes("Android");
document.documentElement.classList.toggle("phone", onPhone);

const byId = (id) => document.getElementById(id);
const message = byId("message");
const code = byId("code");
const leftOut = byId("left-out");
const plansName = byId("plans-name");
const got = byId("got");
const repositories = byId("repositories");
const unread = byId("unread");
const openCode = byId("open-code");
const openAccess = byId("open-access");
const openAuthorizations = byId("open-authorizations");
const checkAgain = byId("check-again");
const cancel = byId("cancel");
const signIn = byId("sign-in");
const switchPlans = byId("switch");
const refresh = byId("refresh");
const signOut = byId("sign-out");
const projects = byId("projects");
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
const CHOOSE = "Choose the plans to show.";
const NO_OTHERS = "Tatty can't see any other plans. Give it access on GitHub.";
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

/** Draws a repository to choose. The first choice has no plans that could stay. */
function drawRepository(name) {
  const button = element("button", name);
  button.type = "button";
  button.addEventListener("click", () =>
    run(async (over) => {
      if (shownView.repository !== null) return changePlans(over, name);
      await invoke("choose_repository", { repository: name });
      await update(over);
    }),
  );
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

/** What is drawn of the code repositories without access, to see the same. */
let drawnUnread;

function drawAllUnread(found) {
  const next = JSON.stringify(found);
  if (next === drawnUnread) return;
  drawnUnread = next;
  unread.replaceChildren(...found.map((one) => drawUnread(one, sayInList)));
}

/** What the header shows, without a choice of other plans. */
let shownView;

/** Whether the person is choosing other plans. */
let choosing = false;

/**
 * Draws the header and the list, without a sign-in, a wait or a choice that is under
 * way.
 */
function draw(view) {
  shownView = view;
  choosing = false;
  setText(message, view.message ?? "");
  setText(code, "");
  setText(leftOut, view.leftOut ?? "");
  setText(plansName, view.repository ?? "");
  setText(got, view.got === null ? "" : `Last updated ${timeText(view.got)}`);
  repositories.replaceChildren(...view.repositories.map(drawRepository));
  drawAllUnread(view.unread);
  drawProjects(view.projects);

  openCode.hidden = cancel.hidden = openAuthorizations.hidden = true;
  checkAgain.hidden = !view.noAccess;
  // Others to choose from are no reason not to give access to the lost one again.
  const lost = view.repository !== null && view.repositories.length > 0;
  openAccess.hidden = !view.noAccess && !lost;
  switchPlans.hidden = !view.signedIn || view.repository === null || lost;
  signIn.hidden = view.signedIn;
  refresh.hidden = !view.signedIn || view.noAccess;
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
  if (view.signedIn) await update(over);
}

/**
 * Gets the current plans, and then how far they are built. Without access, it checks
 * again until `end`.
 */
async function update(over, end = Date.now() + LONGEST_WAIT) {
  const view = await invoke("update");
  if (over()) return;
  // A check that fails says nothing about access, so the wait for it goes on.
  if (view.failed && view.signedIn && !checkAgain.hidden) view.noAccess = true;
  draw(view);
  readAgain();
  if (view.noAccess && Date.now() < end) {
    cancel.hidden = false;
    timer = setTimeout(() => update(over, end), ACCESS_SECONDS * 1000);
  }
  await followBuild(over);
}

/** Gets how far the plans in the list are built, if they can be brought up to date. */
async function followBuild(over) {
  const { signedIn, noAccess, repositories } = shownView;
  if (signedIn && !noAccess && repositories.length === 0) await updateProgress(over);
}

/**
 * Gets how far the plans are built. This can take a while, so the buttons work
 * meanwhile, and whatever they start takes its place.
 */
async function updateProgress(over) {
  setBusy(false);
  const view = await invoke("update_progress");
  if (over()) return;
  shownView = { ...shownView, projects: view.projects, unread: view.unread };
  // Its message would wipe out what the update has just said.
  drawAllUnread(view.unread);
  drawProjects(view.projects);
  readAgain();
}

/** Looks for other plans, and lets the person choose. */
async function findPlans(over) {
  // This takes the place of a wait for access.
  cancel.hidden = true;
  let found;
  try {
    found = await invoke("find_plans");
  } catch (problem) {
    const view = await invoke("plans");
    if (over()) return;
    // GitHub may have ended the sign-in, which the view says too.
    if (!view.signedIn) return draw(view);
    setText(message, String(problem));
    return followBuild(over);
  }
  if (over()) return;
  if (!found.length) {
    setText(message, NO_OTHERS);
    openAccess.hidden = false;
    return followBuild(over);
  }
  choosing = true;
  setText(message, CHOOSE);
  repositories.replaceChildren(...found.map(drawRepository));
  cancel.hidden = false;
  switchPlans.hidden = openAccess.hidden = checkAgain.hidden = true;
}

/** Draws everything as it was before the choice. */
async function stopChoosing(over) {
  draw(shownView);
  await followBuild(over);
}

/** Shows the plans of another repository. If that fails, the ones from before stay. */
async function changePlans(over, repository) {
  cancel.hidden = true;
  const leaveFeature = () => {
    returnToList(`Getting the plans in ${repository}…`);
    closeReader();
  };
  leaveFeature();
  const view = await invoke("change_plans", { repository });
  if (over()) return;
  // The list works meanwhile, so another feature may have been opened.
  if (!view.failed) leaveFeature();
  draw(view);
  if (!view.failed) projects.scrollTop = 0;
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

/** Stops waiting for the code or for access, or leaves the choice of other plans. */
function stopWaiting() {
  if (code.textContent) {
    run(endSignIn);
  } else if (choosing) {
    run(stopChoosing);
  } else {
    // Nothing to ask for, so this doesn't wait for a check that is under way.
    run(() => (cancel.hidden = true));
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
  if (signedIn && !running && !waiting) run(update);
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
checkAgain.addEventListener("click", () => run(update));
cancel.addEventListener("click", stopWaiting);
signIn.addEventListener("click", () => run(startSignIn));
switchPlans.addEventListener("click", () => run(findPlans));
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
