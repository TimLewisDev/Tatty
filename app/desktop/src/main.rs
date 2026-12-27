// Without this, Windows opens a console beside the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod sign_in_store;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use github_plans::{Plans, Problem, Shown, SignIn, Updated};
use plan_reader::Status;
use plans_folder::{Choice, Folder};
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use sign_in_store::WindowsStore;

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
    folder_in_use(&window.state::<SettingsFile>().0)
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

    let view = folder_in_use(settings);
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

/// Everything the page draws, apart from a sign-in that is under way.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    signed_in: bool,
    projects: Vec<ProjectView>,
    /// When the plans were last got, in milliseconds since 1970.
    got: Option<u64>,
    message: Option<String>,
    /// Names the files that are missing from the list.
    left_out: Option<String>,
    /// The repositories to choose from, if there is more than one.
    repositories: Vec<String>,
    /// Tatty can't see a plans repository, so the person has to give it access.
    no_access: bool,
    /// The update went wrong. What is shown is from before it.
    failed: bool,
}

/// The page on GitHub where the code is entered.
#[derive(Default)]
struct CodePage(Mutex<Option<String>>);

#[derive(Serialize)]
struct CodeView {
    code: String,
    /// How long to wait before the first check.
    seconds: u64,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
enum SignInView {
    /// Check again after this time.
    Waiting {
        seconds: u64,
    },
    SignedIn,
    Refused,
    RanOut,
    Cancelled,
}

/// Runs work that waits for GitHub or the disk where it holds up nothing else.
async fn with_plans<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&Plans) -> T + Send + 'static,
) -> T {
    tauri::async_runtime::spawn_blocking(move || work(&app.state::<Plans>()))
        .await
        .expect("the work was broken off")
}

/// Gets the current plans from GitHub.
#[tauri::command]
async fn update(app: AppHandle) -> View {
    with_plans(app, |plans| {
        let updated = plans.update();
        view(plans.shown(), Some(updated))
    })
    .await
}

/// Gets a code that the person enters on GitHub.
#[tauri::command]
async fn start_sign_in(app: AppHandle) -> Result<CodeView, String> {
    let code = with_plans(app.clone(), Plans::start_sign_in)
        .await
        .map_err(|problem| problem_text(&problem, None))?;
    *app.state::<CodePage>().0.lock().unwrap() = Some(code.page);
    Ok(CodeView {
        code: code.code,
        seconds: code.check_every.as_secs(),
    })
}

/// Asks GitHub once whether the code has been approved. After an error the
/// sign-in is still under way, and can be checked again.
#[tauri::command]
async fn check_sign_in(app: AppHandle) -> Result<SignInView, String> {
    match with_plans(app, Plans::check_sign_in).await {
        Ok(SignIn::Waiting(time)) => Ok(SignInView::Waiting {
            seconds: time.as_secs(),
        }),
        Ok(SignIn::SignedIn) => Ok(SignInView::SignedIn),
        Ok(SignIn::Refused) => Ok(SignInView::Refused),
        Ok(SignIn::RanOut) => Ok(SignInView::RanOut),
        Ok(SignIn::Cancelled) => Ok(SignInView::Cancelled),
        Err(problem) => Err(problem_text(&problem, None)),
    }
}

#[tauri::command]
async fn cancel_sign_in(app: AppHandle) {
    with_plans(app, Plans::cancel_sign_in).await;
}

/// Remembers which repository to use. The next update gets its plans.
#[tauri::command]
async fn choose_repository(app: AppHandle, repository: String) -> Result<(), String> {
    with_plans(app, move |plans| plans.choose(&repository))
        .await
        .map_err(|reason| format!("Tatty couldn't remember that repository: {reason}."))
}

/// Deletes the sign-in and the plans from this PC.
#[tauri::command]
async fn sign_out(app: AppHandle) -> View {
    with_plans(app, |plans| {
        let message = match plans.sign_out() {
            Ok(()) => "You're signed out, and the plans are deleted from this PC. \
                       To end the sign-in on GitHub too, open your authorized apps there."
                .into(),
            Err(reason) => format!("Tatty couldn't delete everything from this PC: {reason}."),
        };
        View {
            message: Some(message),
            ..view(plans.shown(), None)
        }
    })
    .await
}

/// Opens one of GitHub's pages in the browser. The page in the window can only
/// name one, so it can't open any other address.
#[tauri::command]
async fn open_page(app: AppHandle, page: String) -> Result<(), String> {
    let address = match page.as_str() {
        "code" => app.state::<CodePage>().0.lock().unwrap().clone(),
        "access" => Some(app.state::<Plans>().access_page()),
        "authorizations" => Some("https://github.com/settings/apps/authorizations".into()),
        _ => None,
    };
    let address = address
        .filter(|address| address.starts_with("https://github.com/"))
        .ok_or("Tatty can't open that page.")?;
    app.opener()
        .open_url(address, None::<&str>)
        .map_err(|reason| format!("Tatty couldn't open your browser: {reason}."))
}

/// Turns what is on this PC, and how an update went, into what the page draws.
fn view(shown: Shown, updated: Option<Result<Updated, Problem>>) -> View {
    let read = match &shown.folder {
        Some(folder) => read(folder),
        None => Ok((Vec::new(), false)),
    };
    let (projects, has_plan, unreadable) = match read {
        Ok((projects, has_plan)) => (projects, has_plan, None),
        Err(reason) => (Vec::new(), false, Some(reason)),
    };
    let repository = shown.repository.as_deref();

    let mut repositories = Vec::new();
    let mut no_access = false;
    let mut failed = false;
    let message = match updated {
        Some(Ok(Updated::NoRepository)) => {
            no_access = true;
            Some("Tatty can't see your plans yet. Give it access to tatty-plans on GitHub.".into())
        }
        Some(Ok(Updated::Several(found))) => {
            repositories = found;
            Some("Choose the repository that holds your plans.".into())
        }
        Some(Err(problem)) => {
            failed = true;
            Some(failure_text(&problem, repository, !projects.is_empty()))
        }
        Some(Ok(Updated::Current)) | None => {
            if let Some(reason) = unreadable {
                Some(format!("Tatty can't read its copy of the plans: {reason}."))
            } else if !shown.signed_in && !projects.is_empty() {
                // Signing out deletes the plans, so GitHub ended the sign-in.
                Some(failure_text(&Problem::SignInEnded, repository, true))
            } else if !shown.signed_in {
                Some("Sign in to GitHub to see your plans.".into())
            } else {
                repository
                    .filter(|_| shown.got.is_some() && !has_plan)
                    .map(|repository| format!("There are no plans in {repository} yet."))
            }
        }
    };

    View {
        signed_in: shown.signed_in,
        projects,
        got: shown
            .got
            .and_then(|got| got.duration_since(UNIX_EPOCH).ok())
            .map(|got| got.as_secs() * 1000),
        message,
        left_out: (!shown.left_out.is_empty()).then(|| {
            let names = shown.left_out.join(", ");
            format!("Windows can't store these files, so they are missing here: {names}")
        }),
        repositories,
        no_access,
        failed,
    }
}

/// The projects in a folder, and whether any feature there has a plan.
fn read(folder: &Path) -> io::Result<(Vec<ProjectView>, bool)> {
    let has_plan = plan_reader::feature_folders(folder)?
        .iter()
        .any(|feature| feature.has_plan);
    let projects = plan_reader::read_plans(folder)?;
    Ok((projects.into_iter().map(project_view).collect(), has_plan))
}

/// What went wrong with an update, and that older plans are shown if they are.
fn failure_text(problem: &Problem, repository: Option<&str>, has_plans: bool) -> String {
    let text = problem_text(problem, repository);
    // "It" has to mean Tatty.
    let who = match problem {
        Problem::SignInEnded | Problem::GitHub(_) => "Tatty",
        _ => "it",
    };
    if has_plans {
        format!("{text} These are the last plans {who} got.")
    } else {
        text
    }
}

/// What went wrong, in words.
fn problem_text(problem: &Problem, repository: Option<&str>) -> String {
    match problem {
        Problem::SignInEnded => "GitHub has ended your sign-in.".into(),
        Problem::NoAccess => format!(
            "Tatty can't read {} any more.",
            repository.unwrap_or("tatty-plans")
        ),
        Problem::Unreachable => "Tatty can't reach GitHub.".into(),
        Problem::GitHub(text) => format!(
            "GitHub gave Tatty an error: {}.",
            text.trim_end_matches('.')
        ),
        Problem::Archive(reason) => {
            format!("Tatty can't use what it got from GitHub: {reason}.")
        }
        Problem::Device(reason) => format!("Tatty couldn't save to this PC: {reason}."),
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

fn folder_in_use(settings: &Path) -> FolderView {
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
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let settings = app.path().app_config_dir()?.join("settings.json");
            app.manage(SettingsFile(settings));
            let copy = app.path().app_local_data_dir()?.join("plans");
            app.manage(Plans::new(copy, Box::new(WindowsStore::new()?)));
            app.manage(CodePage::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            plans_folder,
            choose_folder,
            plans,
            update,
            start_sign_in,
            check_sign_in,
            cancel_sign_in,
            choose_repository,
            sign_out,
            open_page
        ])
        .run(tauri::generate_context!())
        .expect("Tatty could not start");
}
