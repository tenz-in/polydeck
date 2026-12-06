fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "shell_probe",
            "set_column_count",
            "set_shell_panel",
            "select_site",
            "navigate_site",
            "close_site",
            "restore_site",
            "move_site_to_first",
        ]));
    tauri_build::try_build(attributes).expect("Tauri build setup failed");
}
