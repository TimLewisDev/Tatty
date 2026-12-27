const { invoke } = window.__TAURI__.core;

const byId = (id) => document.getElementById(id);
const message = byId("message");
const code = byId("code");
const leftOut = byId("left-out");
const got = byId("got");
const repositories = byId("repositories");
const openCode = byId("open-code");
const openAccess = byId("open-access");
const openAuthorizations = byId("open-authorizations");
const checkAgain = byId("check-again");
const cancel = byId("cancel");
const signIn = byId("sign-in");
const refresh = byId("refresh");
const signOut = byId("sign-out");
const projects = byId("projects");

/** How long Tatty keeps checking by itself, in milliseconds. */
const LONGEST_WAIT = 15 * 60 * 1000;
const ACCESS_SECONDS = 10;

const ENTER_CODE = "Enter this code on GitHub:";
const RAN_OUT = "The code has run out. Sign in again to get a new one.";
const REFUSED = "GitHub didn't get your approval. Sign in again to get a new code.";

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

function drawProject(project) {
  const section = document.createElement("section");
  const features = document.createElement("ul");
  for (const feature of project.features) {
    const item = document.createElement("li");
    const status = element("span", feature.status);
    status.className = "status";
    item.append(element("span", feature.name), status);
    features.append(item);
  }
  section.append(element("h2", project.name), features);
  return section;
}

function drawRepository(name) {
  const button = element("button", name);
  button.type = "button";
  button.addEventListener("click", () =>
    run(async (over) => {
      await invoke("choose_repository", { repository: name });
      await update(over);
    }),
  );
  return button;
}

/** Draws the whole window, without a sign-in or a wait that is under way. */
function draw(view) {
  setText(message, view.message ?? "");
  setText(code, "");
  setText(leftOut, view.leftOut ?? "");
  setText(got, view.got === null ? "" : `Last updated ${new Date(view.got).toLocaleString()}`);
  repositories.replaceChildren(...view.repositories.map(drawRepository));
  projects.replaceChildren(...view.projects.map(drawProject));

  openCode.hidden = cancel.hidden = openAuthorizations.hidden = true;
  openAccess.hidden = checkAgain.hidden = !view.noAccess;
  signIn.hidden = view.signedIn;
  refresh.hidden = !view.signedIn || view.noAccess;
  signOut.hidden = !view.signedIn;
}

/** Turns every button off or on, apart from Cancel. */
function setBusy(busy) {
  for (const button of document.querySelectorAll("button")) {
    button.disabled = busy && button !== cancel;
  }
}

/** The number of the newest action. An older one is over, and draws nothing. */
let newest = 0;
let timer;

/**
 * Runs one action at a time, with the buttons off until it is done. It takes the
 * place of one that is still waiting. `action` gets a function that says whether
 * something else has taken its own place.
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

/** Gets the current plans. Without access, it checks again until `end`. */
async function update(over, end = Date.now() + LONGEST_WAIT) {
  const view = await invoke("update");
  if (over()) return;
  // A check that fails says nothing about access, so the wait for it goes on.
  if (view.failed && view.signedIn && !checkAgain.hidden) view.noAccess = true;
  draw(view);
  if (view.noAccess && Date.now() < end) {
    cancel.hidden = false;
    timer = setTimeout(() => update(over, end), ACCESS_SECONDS * 1000);
  }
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

/** Stops waiting for the code, or for access. */
function stopWaiting() {
  if (code.textContent) {
    run(endSignIn);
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
}

/** Opens one of GitHub's pages. A wait that is under way goes on. */
async function openPage(page) {
  try {
    await invoke("open_page", { page });
  } catch (problem) {
    setText(message, String(problem));
  }
}

openCode.addEventListener("click", () => openPage("code"));
openAccess.addEventListener("click", () => openPage("access"));
openAuthorizations.addEventListener("click", () => openPage("authorizations"));
checkAgain.addEventListener("click", () => run(update));
cancel.addEventListener("click", stopWaiting);
signIn.addEventListener("click", () => run(startSignIn));
refresh.addEventListener("click", () => run(update));
signOut.addEventListener("click", () => run(endOnThisPc));
run(showPlans);
