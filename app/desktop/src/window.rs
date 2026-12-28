//! The window, and the commands that its page can call.

use github_plans::Plans;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::sign_in_store::DeviceStore;
use crate::{CodePage, CodeView, OpenedView, SignInView, View};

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
    with_plans(app, |plans| crate::view(plans, None)).await
}

#[tauri::command]
async fn read_feature(
    app: AppHandle,
    project: String,
    feature: String,
) -> Result<Option<OpenedView>, String> {
    with_plans(app, move |plans| {
        crate::read_feature(plans, &project, &feature)
    })
    .await
}

#[tauri::command]
async fn update(app: AppHandle) -> View {
    with_plans(app, crate::update).await
}

#[tauri::command]
async fn update_progress(app: AppHandle) -> View {
    with_plans(app, crate::update_progress).await
}

#[tauri::command]
async fn start_sign_in(app: AppHandle) -> Result<CodeView, String> {
    let handle = app.clone();
    with_plans(app, move |plans| {
        crate::start_sign_in(plans, &handle.state::<CodePage>())
    })
    .await
}

#[tauri::command]
async fn check_sign_in(app: AppHandle) -> Result<SignInView, String> {
    with_plans(app, crate::check_sign_in).await
}

#[tauri::command]
async fn cancel_sign_in(app: AppHandle) {
    with_plans(app, Plans::cancel_sign_in).await;
}

#[tauri::command]
async fn choose_repository(app: AppHandle, repository: String) -> Result<(), String> {
    with_plans(app, move |plans| {
        crate::choose_repository(plans, &repository)
    })
    .await
}

#[tauri::command]
async fn sign_out(app: AppHandle) -> View {
    with_plans(app, crate::sign_out).await
}

/// Opens one of GitHub's pages in the browser. The page in the window only names
/// one. For the addresses in a document there is [`open_link`].
#[tauri::command]
async fn open_page(app: AppHandle, page: String) -> Result<(), String> {
    let address = crate::page_address(&app.state::<Plans>(), &app.state::<CodePage>(), &page);
    open_on_github(&app, address)
}

/// Opens the page on GitHub where the person gives Tatty the access to a code
/// repository that it lacks.
#[tauri::command]
async fn open_repository_access(app: AppHandle, repository: String) -> Result<(), String> {
    let address = app.state::<Plans>().repository_access_page(&repository);
    open_on_github(&app, address)
}

/// Opens a link from a document in the browser.
#[tauri::command]
async fn open_link(app: AppHandle, address: String) -> Result<(), String> {
    open(&app, crate::link_address(address)?)
}

fn open_on_github(app: &AppHandle, address: Option<String>) -> Result<(), String> {
    let address = address
        .filter(|address| address.starts_with("https://github.com/"))
        .ok_or("Tatty can't open that page.")?;
    open(app, address)
}

fn open(app: &AppHandle, address: String) -> Result<(), String> {
    app.opener()
        .open_url(address, None::<&str>)
        .map_err(|reason| format!("Tatty couldn't open your browser: {reason}."))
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
