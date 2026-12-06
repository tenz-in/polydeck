fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "shell_probe",
            "get_layout",
            "set_shell_panel",
            "select_column",
            "get_column_defaults",
            "add_column",
            "duplicate_column",
            "close_column",
            "restore_last_column",
            "move_column",
            "resize_boundary",
            "equalize_columns",
            "equalize_boundary",
            "set_focus_mode",
            "rename_column",
            "navigate_column",
            "navigate_history",
            "open_external",
            "set_profile",
            "set_theme",
            "create_workspace",
            "rename_workspace",
            "duplicate_workspace",
            "select_workspace",
            "delete_workspace",
        ]));
    tauri_build::try_build(attributes).expect("Tauri build setup failed");
}
