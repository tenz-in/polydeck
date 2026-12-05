use std::{fs, path::PathBuf};

use tauri::{
    LogicalPosition, LogicalSize, WebviewUrl,
    webview::{NewWindowResponse, PermissionResponse, WebviewBuilder},
    window::WindowBuilder,
};

fn is_shell_origin(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

fn is_safe_site_navigation(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

fn is_test_fixture_url(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.path() == "/site-probe.html"
        && url.username().is_empty()
        && url.password().is_none()
}

#[tauri::command]
fn shell_probe() -> &'static str {
    "shell capability active"
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![shell_probe])
        .setup(|app| {
            let window = WindowBuilder::new(app, "workspace")
                .title("Polydeck+ — Technical Spike")
                .inner_size(1120.0, 840.0)
                .build()
                .map_err(|error| {
                    std::io::Error::other(format!("create native parent window: {error}"))
                })?;
            eprintln!("C1: parent window created");

            let shell = WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()))
                .use_https_scheme(true)
                .devtools(false)
                .on_navigation(is_shell_origin)
                .on_new_window(|_, _| NewWindowResponse::Deny);
            window
                .add_child(
                    shell,
                    LogicalPosition::new(0.0, 0.0),
                    LogicalSize::new(1120.0, 118.0),
                )
                .map_err(|error| {
                    std::io::Error::other(format!("create local shell child: {error}"))
                })?;
            eprintln!("C1: shell child created");

            let profile_root: PathBuf =
                std::env::current_dir()?.join("target/phase-c/webview-data");
            eprintln!("C1: profile directory is {}", profile_root.display());
            fs::create_dir_all(&profile_root).map_err(|error| {
                std::io::Error::other(format!("create profile data directory: {error}"))
            })?;
            let site = WebviewBuilder::new("site-a", WebviewUrl::App("site-probe.html".into()))
                .use_https_scheme(true)
                .profile_identifier([0; 16])
                .data_directory(profile_root)
                .devtools(false)
                // This exception exists only for the packaged ACL test fixture.
                // Phase C's real external site views use is_safe_site_navigation alone.
                .on_navigation(|url| is_safe_site_navigation(url) || is_test_fixture_url(url))
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_permission_request(|_, _| PermissionResponse::Deny);
            window
                .add_child(
                    site,
                    LogicalPosition::new(0.0, 118.0),
                    LogicalSize::new(1120.0, 722.0),
                )
                .map_err(|error| {
                    std::io::Error::other(format!("create remote site child: {error}"))
                })?;
            eprintln!("C1: remote site child created");

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Polydeck+ technical spike failed");
}
