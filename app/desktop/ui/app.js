const { invoke } = window.__TAURI__.core;

const message = document.getElementById("message");
const folder = document.getElementById("folder");
const refresh = document.getElementById("refresh");
const choose = document.getElementById("choose");
const projects = document.getElementById("projects");

/** Makes an element that holds text. Names are never read as HTML. */
function element(tag, text) {
  const made = document.createElement(tag);
  made.textContent = text;
  return made;
}

function showFolder(view) {
  message.textContent = view.message ?? "";
  folder.textContent = view.folder ?? "";
  choose.textContent = view.folder === null ? "Choose folder" : "Change folder";
  choose.hidden = false;
  refresh.hidden = false;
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

/** Reads the plans again. A message about the folder replaces `note`. */
async function showPlans(note = null) {
  const view = await invoke("plans");
  showFolder({ ...view, message: view.message ?? note });
  projects.replaceChildren(...view.projects.map(drawProject));
}

/** Calls a command that returns the folder in use, then lists its plans. */
async function show(command) {
  const view = await invoke(command);
  showFolder(view);
  if (view.folder === null) {
    projects.replaceChildren();
  } else {
    await showPlans(view.message);
  }
}

/** Runs one action at a time, with the buttons off until it is done. */
async function run(action) {
  refresh.disabled = choose.disabled = true;
  try {
    await action();
  } finally {
    refresh.disabled = choose.disabled = false;
  }
}

refresh.addEventListener("click", () => run(() => showPlans()));
choose.addEventListener("click", () => run(() => show("choose_folder")));
run(() => show("plans_folder"));
