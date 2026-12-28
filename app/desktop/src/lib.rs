mod sign_in_store;

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use github_plans::{Plans, Problem, RepositoryProblem, SignIn, Updated};
use plan_reader::{FeatureDocuments, Link, LinkKind, Other, Progress, PullRequests, Status};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use sign_in_store::DeviceStore;

/// What the messages call the device.
const DEVICE: &str = if cfg!(target_os = "android") {
    "phone"
} else {
    "PC"
};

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
    /// What it waits for and clashes with, in words.
    links: Vec<String>,
    /// How far its build is, if it is signed off.
    progress: Option<ProgressView>,
}

/// The line about the progress. The page writes the time between the two texts,
/// because it knows how the person writes one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressView {
    text: String,
    /// When it was got, in milliseconds since 1970, if it may be out of date.
    as_of: Option<u64>,
    /// The access that is missing to bring it up to date.
    access: Option<String>,
}

/// Why pull requests couldn't be read, by repository.
type Problems = BTreeMap<String, RepositoryProblem>;

/// A code repository that Tatty can't read until the person allows it on GitHub.
#[derive(Serialize)]
struct UnreadView {
    /// As "owner/name", to open its page on GitHub.
    repository: String,
    message: String,
    /// The words on the button that opens the page.
    button: &'static str,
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
    /// The code repositories that need the person to give access.
    unread: Vec<UnreadView>,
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

/// The plans that are on this device. Makes no request.
#[tauri::command]
async fn plans(app: AppHandle) -> View {
    with_plans(app, |plans| view(plans, None)).await
}

/// Every document of a feature on this device, and `None` if it isn't there. Doesn't
/// wait for an update.
#[tauri::command]
async fn read_feature(
    app: AppHandle,
    project: String,
    feature: String,
) -> Result<Option<FeatureDocuments>, String> {
    with_plans(app, move |plans| {
        plans.read(|folder| match folder {
            Some(folder) => plan_reader::read_feature(folder, &project, &feature),
            None => Ok(None),
        })
    })
    .await
    .map_err(|reason| unreadable_text(&reason))
}

/// Gets the current plans from GitHub.
#[tauri::command]
async fn update(app: AppHandle) -> View {
    with_plans(app, |plans| {
        let updated = plans.update();
        view(plans, Some(updated))
    })
    .await
}

/// Gets from GitHub how far the plans on this device are built. Everything else works
/// meanwhile.
#[tauri::command]
async fn update_progress(app: AppHandle) -> View {
    with_plans(app, |plans| {
        // What went wrong is noted for each repository.
        let _ = plans.update_progress();
        view(plans, None)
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

/// Deletes the sign-in and the plans from this device.
#[tauri::command]
async fn sign_out(app: AppHandle) -> View {
    with_plans(app, |plans| {
        let message = match plans.sign_out() {
            Ok(()) => format!(
                "You're signed out, and the plans are deleted from this {DEVICE}. \
                 To end the sign-in on GitHub too, open your authorized apps there."
            ),
            Err(reason) => {
                format!("Tatty couldn't delete everything from this {DEVICE}: {reason}.")
            }
        };
        View {
            message: Some(message),
            ..view(plans, None)
        }
    })
    .await
}

/// Opens one of GitHub's pages in the browser. The page in the window only names
/// one. For the addresses in a document there is [`open_link`].
#[tauri::command]
async fn open_page(app: AppHandle, page: String) -> Result<(), String> {
    let address = match page.as_str() {
        "code" => app.state::<CodePage>().0.lock().unwrap().clone(),
        "access" => Some(app.state::<Plans>().access_page()),
        "authorizations" => Some("https://github.com/settings/apps/authorizations".into()),
        _ => None,
    };
    open_on_github(&app, address)
}

/// Opens the page on GitHub where the person gives Tatty the access to a code
/// repository that it lacks.
#[tauri::command]
async fn open_repository_access(app: AppHandle, repository: String) -> Result<(), String> {
    let address = app.state::<Plans>().repository_access_page(&repository);
    open_on_github(&app, address)
}

fn open_on_github(app: &AppHandle, address: Option<String>) -> Result<(), String> {
    let address = address
        .filter(|address| address.starts_with("https://github.com/"))
        .ok_or("Tatty can't open that page.")?;
    app.opener()
        .open_url(address, None::<&str>)
        .map_err(|reason| format!("Tatty couldn't open your browser: {reason}."))
}

/// Opens a link from a document in the browser. Only `https` addresses.
#[tauri::command]
async fn open_link(app: AppHandle, address: String) -> Result<(), String> {
    if !plan_reader::is_web_address(&address) {
        return Err("Tatty can't open that link.".into());
    }
    app.opener()
        .open_url(address, None::<&str>)
        .map_err(|reason| format!("Tatty couldn't open your browser: {reason}."))
}

/// Turns what is on this device, and how an update went, into what the page draws.
fn view(plans: &Plans, updated: Option<Result<Updated, Problem>>) -> View {
    let shown = plans.shown();
    let problems = plans.progress_problems();
    let read = match &shown.folder {
        Some(folder) => read(folder, &plans.pull_requests(), &problems),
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
                Some(unreadable_text(&reason))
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
        unread: problems
            .into_iter()
            .filter_map(|(repository, problem)| unread_view(repository, &problem))
            .collect(),
        failed,
    }
}

/// What the person can do on GitHub about a repository that can't be read, if there
/// is anything.
fn unread_view(repository: String, problem: &RepositoryProblem) -> Option<UnreadView> {
    let (message, button) = match problem {
        RepositoryProblem::NotChosen => (
            format!("Tatty can't read {repository} yet. Choose it on GitHub."),
            "Choose it on GitHub",
        ),
        RepositoryProblem::NotApproved => (
            format!("Tatty needs new permissions to read {repository}. Approve them on GitHub."),
            "Approve on GitHub",
        ),
        RepositoryProblem::Other(_) => return None,
    };
    Some(UnreadView {
        repository,
        message,
        button,
    })
}

/// The projects in a folder, and whether any feature there has a plan.
fn read(
    folder: &Path,
    pulls: &PullRequests,
    problems: &Problems,
) -> io::Result<(Vec<ProjectView>, bool)> {
    let has_plan = plan_reader::feature_folders(folder)?
        .iter()
        .any(|feature| feature.has_plan);
    let projects = plan_reader::read_plans(folder, pulls)?;
    let views = projects
        .into_iter()
        .map(|project| project_view(project, problems));
    Ok((views.collect(), has_plan))
}

/// Why the plans on this device can't be read.
fn unreadable_text(reason: &io::Error) -> String {
    format!("Tatty can't read its copy of the plans: {reason}.")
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
        Problem::Device(reason) => format!("Tatty couldn't save to this {DEVICE}: {reason}."),
    }
}

fn project_view(project: plan_reader::Project, problems: &Problems) -> ProjectView {
    let features = project.features.into_iter().map(|feature| FeatureView {
        name: feature.name,
        status: status_text(&feature.status),
        links: feature.links.iter().map(link_text).collect(),
        progress: feature
            .progress
            .map(|progress| progress_view(&progress, problems)),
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

fn progress_view(progress: &Progress, problems: &Problems) -> ProgressView {
    let only = |text: String| ProgressView {
        text,
        as_of: None,
        access: None,
    };
    let progress = match progress {
        Progress::NotSplit => return only("Not split into units yet".into()),
        Progress::Unreadable(reason) => return only(format!("Progress can't be read: {reason}")),
        Progress::Unknown { repository } => {
            return only(match problems.get(repository) {
                None => "Progress not known yet".into(),
                Some(RepositoryProblem::NotChosen | RepositoryProblem::NotApproved) => {
                    format!("Tatty needs access to {repository} to show the progress")
                }
                Some(RepositoryProblem::Other(problem)) => {
                    let reason = problem_text(problem, Some(repository));
                    format!("Progress can't be read: {}", reason.trim_end_matches('.'))
                }
            })
        }
        Progress::Known(progress) => progress,
    };

    let all = progress.units.len();
    let units = if all == 1 { "unit" } else { "units" };
    let mut parts = vec![format!("{} of {all} {units} merged", progress.merged())];
    match progress.ready() {
        0 => {}
        ready => parts.push(format!("{ready} ready to start")),
    }
    match progress.waiting_for_you() {
        0 => {}
        1 => parts.push("1 waits for you".into()),
        several => parts.push(format!("{several} wait for you")),
    }
    if !progress.go_ahead {
        parts.push("Waits for the go-ahead".into());
    }
    if progress.approval.is_some() {
        parts.push("Waits for approval".into());
    }
    let repository = &progress.repository;
    let lacks_access = matches!(
        problems.get(repository),
        Some(RepositoryProblem::NotChosen | RepositoryProblem::NotApproved)
    );
    ProgressView {
        text: parts.join(" · "),
        as_of: (!progress.current).then_some(progress.got * 1000),
        access: lacks_access.then(|| format!("needs access to {repository}")),
    }
}

fn link_text(link: &Link) -> String {
    let name = &link.feature;
    match (link.kind, link.other) {
        (_, Other::Missing) => format!("Waits for {name}, which isn't in your plans"),
        (LinkKind::Needs, Other::Dropped) => format!("Waits for {name}, which was dropped"),
        (LinkKind::Needs, Other::Unfinished) => format!("Waits for {name}"),
        (LinkKind::After, _) => format!("Waits for {name}, same files"),
        (LinkKind::Before, _) => format!("Goes before {name}, same files"),
        (LinkKind::Beside, _) => format!("Clashes with {name}, both go ahead"),
        (LinkKind::Undecided, _) => format!("Clashes with {name}, not decided yet"),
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

/// Starts the app. Android calls this itself, and on a PC the program does.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // First, because plugins start in this order and a second Tatty should stop
    // before it does anything else. Android never opens a second one.
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _folder| {
        if let Some(window) = app.get_webview_window("main") {
            // A window that is going away can't be brought to the front.
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));
    builder
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let copy = app.path().app_local_data_dir()?.join("plans");
            app.manage(Plans::new(copy, Box::new(DeviceStore::new()?)));
            app.manage(CodePage::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            plans,
            read_feature,
            update,
            update_progress,
            start_sign_in,
            check_sign_in,
            cancel_sign_in,
            choose_repository,
            sign_out,
            open_page,
            open_repository_access,
            open_link
        ])
        .run(tauri::generate_context!())
        .expect("Tatty could not start");
}
