fn main() {
    // Only these systems have the window.
    let system = std::env::var("CARGO_CFG_TARGET_OS").expect("cargo names the system");
    if !matches!(system.as_str(), "windows" | "android") {
        return;
    }
    // Naming the commands lets the capability allow them one by one.
    let commands = tauri_build::AppManifest::new().commands(&[
        "plans",
        "read_feature",
        "update",
        "update_progress",
        "start_sign_in",
        "check_sign_in",
        "cancel_sign_in",
        "linkable",
        "change_product",
        "add_product",
        "edit_product",
        "remove_product",
        "sign_out",
        "open_page",
        "open_repository_access",
        "open_link",
        "installed_version",
        "find_new_version",
        "prepare_update",
        "download_update",
        "install_update",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
        .expect("the app could not be prepared");
}
