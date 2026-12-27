fn main() {
    // Naming the commands lets the capability allow them one by one.
    let commands =
        tauri_build::AppManifest::new().commands(&["plans_folder", "choose_folder", "plans"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
        .expect("the app could not be prepared");
}
