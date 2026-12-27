// Without this, Windows opens a console beside the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io;
use std::path::{Path, PathBuf};

use plan_reader::Status;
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

/// The list the page draws. It is empty when no folder can be used.
#[derive(Serialize)]
struct PlansView {
    #[serde(flatten)]
    folder: FolderView,
    projects: Vec<ProjectView>,
}

#[derive(Serialize)]
struct ProjectView {
    name: String,
    features: Vec<FeatureView>,
}

#[derive(Serialize)]
struct FeatureView {
    name: String,
    /// The status in words.
    status: String,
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

/// Reads the plans again, or says why the remembered folder can't be used.
#[tauri::command]
async fn plans(window: WebviewWindow) -> PlansView {
    let remembered = plans_folder::remembered(&window.state::<SettingsFile>().0);
    let Folder::Ready(folder) = remembered else {
        return PlansView {
            folder: folder_view(remembered),
            projects: Vec::new(),
        };
    };
    match plan_reader::read_plans(&folder) {
        Ok(projects) => PlansView {
            folder: folder_view(Folder::Ready(folder)),
            projects: projects.into_iter().map(project_view).collect(),
        },
        // It went away since it was checked.
        Err(_) => PlansView {
            folder: folder_view(Folder::Missing(folder)),
            projects: Vec::new(),
        },
    }
}

fn project_view(project: plan_reader::Project) -> ProjectView {
    let features = project.features.into_iter().map(|feature| FeatureView {
        name: feature.name,
        status: status_text(&feature.status),
    });
    ProjectView {
        name: project.name,
        features: features.collect(),
    }
}

fn status_text(status: &Status) -> String {
    match status {
        Status::Draft { stage: Some(stage) } => format!("Draft · {stage}"),
        Status::Draft { stage: None } => "Draft".into(),
        Status::SignedOff { date } => dated("Signed off", date.as_deref()),
        Status::Shipped { date } => dated("Shipped", date.as_deref()),
        Status::Dropped { date } => dated("Dropped", date.as_deref()),
        Status::Unknown => "Status unknown".into(),
    }
}

/// The word with its date, or alone if there is no date that can be read.
fn dated(word: &str, date: Option<&str>) -> String {
    match date.and_then(readable_date) {
        Some(date) => format!("{word} · {date}"),
        None => word.into(),
    }
}

/// Turns 2025-03-04 into 4 Mar 2025. `None` if there is no such month.
fn readable_date(date: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = date.split('-');
    let year = parts.next()?;
    let month: usize = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    let month = MONTHS.get(month.checked_sub(1)?)?;
    Some(format!("{day} {month} {year}"))
}

fn view(settings: &Path) -> FolderView {
    folder_view(plans_folder::remembered(settings))
}

fn folder_view(folder: Folder) -> FolderView {
    let message = match folder {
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
        // First, because plugins start in this order and a second Tatty should
        // stop before it does anything else.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _folder| {
            if let Some(window) = app.get_webview_window("main") {
                // A window that is going away can't be brought to the front.
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let settings = app.path().app_config_dir()?.join("settings.json");
            app.manage(SettingsFile(settings));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![plans_folder, choose_folder, plans])
        .run(tauri::generate_context!())
        .expect("Tatty could not start");
}
