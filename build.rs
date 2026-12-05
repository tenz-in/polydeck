fn main() {
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(&["shell_probe"]));
    tauri_build::try_build(attributes).expect("Tauri build setup failed");
}
