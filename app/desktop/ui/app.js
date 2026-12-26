const { invoke } = window.__TAURI__.core;

const message = document.getElementById("message");
const folder = document.getElementById("folder");
const choose = document.getElementById("choose");

/** Calls a command that returns the folder in use, and shows the answer. */
async function show(command) {
  choose.disabled = true;
  try {
    const view = await invoke(command);
    // Paths are set as text, so that nothing in a name is read as HTML.
    message.textContent = view.message ?? "";
    folder.textContent = view.folder ?? "";
    choose.textContent = view.folder === null ? "Choose folder" : "Change folder";
    choose.hidden = false;
  } finally {
    choose.disabled = false;
  }
}

choose.addEventListener("click", () => show("choose_folder"));
show("plans_folder");
