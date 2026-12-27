fn main() {
    // Naming the commands lets the capability allow them one by one.
    let commands = tauri_build::AppManifest::new().commands(&[
        "plans_folder",
        "choose_folder",
        "plans",
        "update",
        "start_sign_in",
        "check_sign_in",
        "cancel_sign_in",
        "choose_repository",
        "sign_out",
        "open_page",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
        .expect("the app could not be prepared");
}
