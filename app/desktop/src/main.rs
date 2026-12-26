// Without this, Windows opens a console beside the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io;
use std::path::{Path, PathBuf};

use plans_folder::{Choice, Folder};
use serde::Serialize;
use tauri::{Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// Where the settings file is.
struct SettingsFile(PathBuf);

/// What the page shows about the plans folder.
#[derive(Serialize)]
struct FolderView {
    /// The folder in use, if there is one.
    folder: Option<String>,
    message: Option<String>,
}

/// The remembered folder, or a message that says why it can't be used.
// Commands are async so that a slow disk doesn't freeze the window.
#[tauri::command]
async fn plans_folder(window: WebviewWindow) -> FolderView {
    view(&window.state::<SettingsFile>().0)
}

/// Asks for a folder. A choice that isn't accepted leaves the folder in use.
#[tauri::command]
async fn choose_folder(window: WebviewWindow) -> FolderView {
    let picked = window
        .dialog()
        .file()
        .set_parent(&window)
        .blocking_pick_folder();
    let settings = &window.state::<SettingsFile>().0;
    let choice = picked
        .map(|folder| folder.into_path().map_err(io::Error::other))
        .transpose()
        .and_then(|folder| plans_folder::choose(settings, folder));

    let view = view(settings);
    let message = match choice {
        Ok(Choice::Accepted(_)) => return view,
        Ok(Choice::Cancelled) => "No folder was chosen.".into(),
        Ok(Choice::Refused(folder)) => no_plans(&folder),
        Err(reason) => format!("Tatty couldn't remember that folder: {reason}."),
    };
    FolderView {
        message: Some(message),
        ..view
    }
}

fn view(settings: &Path) -> FolderView {
    let message = match plans_folder::remembered(settings) {
        Folder::Ready(folder) => {
            return FolderView {
                folder: Some(folder.display().to_string()),
                message: None,
            }
        }
        Folder::NotChosen => "Choose the folder that holds your plans.".into(),
        Folder::Missing(folder) => format!(
            "Tatty can't find {}. Choose the folder again.",
            folder.display()
        ),
        Folder::NoPlans(folder) => no_plans(&folder),
    };
    FolderView {
        folder: None,
        message: Some(message),
    }
}

fn no_plans(folder: &Path) -> String {
    format!(
        "There are no plans in {}. Choose the folder that holds your copy of tatty-plans.",
        folder.display()
    )
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let settings = app.path().app_config_dir()?.join("settings.json");
            app.manage(SettingsFile(settings));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![plans_folder, choose_folder])
        .run(tauri::generate_context!())
        .expect("Tatty could not start");
}
