//! The window, and the commands that its page can call.

use github_plans::{Addresses, App, Plans, Product};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::new_version::{InstalledView, NewVersionView, Updates};
use crate::sign_in_store::DeviceStore;
use crate::{CodePage, CodeView, LinkablesView, OpenedView, SignInView, View};

/// Runs work that waits for GitHub or the disk where it holds up nothing else.
async fn with_plans<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&Plans) -> T + Send + 'static,
) -> T {
    with_state(app, work).await
}

/// The same for anything that the commands share.
async fn with_state<S: Send + Sync + 'static, T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&S) -> T + Send + 'static,
) -> T {
    tauri::async_runtime::spawn_blocking(move || work(&app.state::<S>()))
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
async fn linkable(app: AppHandle) -> Result<LinkablesView, String> {
    with_plans(app, crate::linkable).await
}

#[tauri::command]
async fn change_product(app: AppHandle, name: String) -> View {
    with_plans(app, move |plans| crate::change_product(plans, &name)).await
}

#[tauri::command]
async fn add_product(app: AppHandle, product: Product) -> View {
    with_plans(app, move |plans| crate::add_product(plans, &product)).await
}

#[tauri::command]
async fn edit_product(app: AppHandle, name: String, product: Product) -> View {
    with_plans(app, move |plans| {
        crate::edit_product(plans, &name, &product)
    })
    .await
}

#[tauri::command]
async fn remove_product(app: AppHandle, name: String) -> View {
    with_plans(app, move |plans| crate::remove_product(plans, &name)).await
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

#[tauri::command]
fn installed_version(app: AppHandle) -> InstalledView {
    let version = app.package_info().version.to_string();
    app.state::<Updates>().installed(&version)
}

/// Looks for a newer version of the app. Only the one for Android has any.
#[tauri::command]
async fn find_new_version(app: AppHandle) -> Result<Option<NewVersionView>, String> {
    if cfg!(not(target_os = "android")) {
        return Ok(None);
    }
    with_state(app, Updates::find).await
}

/// Whether Tatty may install apps. If not, Android's setting for it is open now.
#[tauri::command]
async fn prepare_update(app: AppHandle) -> Result<bool, String> {
    installer::prepare(&app).await
}

/// Downloads the version with this build. Answers with a still newer one, if there
/// is one by now.
#[tauri::command]
async fn download_update(app: AppHandle, build: u64) -> Result<Option<NewVersionView>, String> {
    if cfg!(not(target_os = "android")) {
        return Err(ONLY_ON_A_PHONE.into());
    }
    with_state(app, move |updates: &Updates| updates.download(build)).await
}

/// Hands the download to Android. Answers only if that didn't work, with `cancelled`,
/// `blocked` or `offline`: an update that works closes the app.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<String, String> {
    installer::install(&app).await
}

const ONLY_ON_A_PHONE: &str = "Tatty can only update itself on a phone.";

/// The link to `InstallPlugin.kt`, which hands an update to Android.
#[cfg(target_os = "android")]
mod installer {
    use serde::de::DeserializeOwned;
    use serde::Serialize;
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Wry};

    use crate::new_version::{install_problem_text, Updates};

    struct Installer(PluginHandle<Wry>);

    #[derive(Serialize)]
    struct Install {
        path: std::path::PathBuf,
    }

    pub fn init() -> TauriPlugin<Wry> {
        Builder::<Wry, ()>::new("install")
            .setup(|app, api| {
                let class = api.register_android_plugin("dev.timlewis.tatty", "InstallPlugin")?;
                app.manage(Installer(class));
                Ok(())
            })
            .build()
    }

    pub async fn prepare(app: &AppHandle) -> Result<bool, String> {
        call(app, "prepare", ()).await
    }

    pub async fn install(app: &AppHandle) -> Result<String, String> {
        let path = app.state::<Updates>().ready()?;
        call(app, "install", Install { path }).await
    }

    /// Waits for the answer without holding up a thread, because Android may ask the
    /// person first.
    async fn call<T: DeserializeOwned>(
        app: &AppHandle,
        command: &str,
        given: impl Serialize,
    ) -> Result<T, String> {
        let installer = app.state::<Installer>();
        let answer = installer.0.run_mobile_plugin_async(command, given).await;
        answer.map_err(|problem| install_problem_text(&problem.to_string()))
    }
}

#[cfg(not(target_os = "android"))]
mod installer {
    use super::{AppHandle, ONLY_ON_A_PHONE};

    pub async fn prepare(_: &AppHandle) -> Result<bool, String> {
        Err(ONLY_ON_A_PHONE.into())
    }

    pub async fn install(_: &AppHandle) -> Result<String, String> {
        Err(ONLY_ON_A_PHONE.into())
    }
}

/// The newer versions of this app. The build sets the variables, and a build by hand
/// has the version 0.1.0, which never looks for another.
fn updates(app: &tauri::App) -> tauri::Result<Updates> {
    let which = match option_env!("TATTY_TRIAL") {
        Some("true") => App::Trial,
        _ => App::Tatty,
    };
    Ok(Updates::new(
        Addresses::default(),
        which,
        app.package_info().version.patch,
        option_env!("TATTY_CHANGES").and_then(|count| count.parse().ok()),
        app.path().app_cache_dir()?.join("new-version"),
    ))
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
    #[cfg(target_os = "android")]
    let builder = builder.plugin(installer::init());
    builder
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let copy = app.path().app_local_data_dir()?.join("plans");
            app.manage(Plans::new(copy, Box::new(DeviceStore::new()?)));
            app.manage(CodePage::default());
            app.manage(updates(app)?);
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
            linkable,
            change_product,
            add_product,
            edit_product,
            remove_product,
            sign_out,
            open_page,
            open_repository_access,
            open_link,
            installed_version,
            find_new_version,
            prepare_update,
            download_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("Tatty could not start");
}
