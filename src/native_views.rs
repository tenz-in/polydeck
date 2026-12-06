//! The only module that touches Tauri's unstable native child-WebView API.
//!
//! Keep workspace rules and product state in `main.rs`; this module only
//! creates and operates native views under the fixed shell-only security policy.

use std::path::Path;

use tauri::webview::{NewWindowResponse, PermissionResponse, Webview, WebviewBuilder};
use tauri::{LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl, Window};
use url::Url;

pub fn create_shell(window: &Window, width: f64, height: f64) -> tauri::Result<()> {
    let builder = WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()))
        .use_https_scheme(true)
        .on_navigation(is_allowed_shell_navigation)
        .devtools(false);
    window.add_child(
        builder,
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(width, height),
    )?;
    Ok(())
}

pub fn profile_identifier(profile: &str) -> Result<[u8; 16], String> {
    match profile {
        "shared" | "bluesky" => Ok([0x41; 16]),
        "isolated" | "reddit" => Ok([0x42; 16]),
        "generic" => Ok([0x43; 16]),
        _ => Err("Unknown browser profile.".into()),
    }
}

fn is_shell_origin(url: &Url) -> bool {
    url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

fn is_allowed_shell_navigation(url: &Url) -> bool {
    url.scheme() == "https" && is_shell_origin(url)
}

fn is_allowed_navigation(url: &Url) -> bool {
    let fixture = url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.path() == "/site-probe.html"
        && url.username().is_empty()
        && url.password().is_none();
    fixture
        || (matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && !is_shell_origin(url))
}

fn deny_new_window(_: Url, _: tauri::webview::NewWindowFeatures) -> NewWindowResponse<tauri::Wry> {
    NewWindowResponse::Deny
}

fn deny_permissions(_: Webview, _: tauri::webview::PermissionKind) -> PermissionResponse {
    PermissionResponse::Deny
}

pub fn create(
    window: &Window,
    label: &str,
    initial_url: WebviewUrl,
    profile: &str,
    data_directory: &Path,
    initialization_script: String,
) -> tauri::Result<()> {
    let profile_identifier = profile_identifier(profile).map_err(std::io::Error::other)?;
    let builder = WebviewBuilder::new(label, initial_url)
        .use_https_scheme(true)
        .profile_identifier(profile_identifier)
        .data_directory(data_directory.to_path_buf())
        .initialization_script(initialization_script)
        .devtools(false)
        .on_navigation(is_allowed_navigation)
        .on_new_window(deny_new_window)
        .on_permission_request(deny_permissions);

    // Tauri's unstable builder is intentionally contained here. Child creation
    // remains on the same async setup/command path used by the approved spike.
    window.add_child(
        builder,
        LogicalPosition::new(0.0, 68.0),
        LogicalSize::new(1120.0, 686.0),
    )?;
    Ok(())
}

fn view(window: &Window, label: &str) -> Result<Webview, String> {
    window
        .get_webview(label)
        .ok_or_else(|| "Native view is unavailable.".into())
}

pub fn set_bounds(window: &Window, label: &str, bounds: Rect) -> tauri::Result<()> {
    if let Some(webview) = window.get_webview(label) {
        webview.set_bounds(bounds)?;
    }
    Ok(())
}

pub fn set_visible(window: &Window, label: &str, visible: bool) -> tauri::Result<()> {
    if let Some(webview) = window.get_webview(label) {
        if visible {
            webview.show()?;
        } else {
            webview.hide()?;
        }
    }
    Ok(())
}

pub fn focus(window: &Window, label: &str) -> Result<(), String> {
    view(window, label)?
        .set_focus()
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privileged_shell_accepts_only_exact_https_app_origin() {
        assert!(is_allowed_shell_navigation(
            &Url::parse("https://tauri.localhost/index.html").unwrap()
        ));
        assert!(!is_allowed_shell_navigation(
            &Url::parse("http://tauri.localhost/index.html").unwrap()
        ));
        assert!(!is_allowed_shell_navigation(
            &Url::parse("https://example.com/").unwrap()
        ));
        assert!(is_allowed_shell_navigation(
            &Url::parse("https://tauri.localhost:443/").unwrap()
        ));
    }
    #[test]
    fn external_views_reject_privileged_origin_and_accept_external_https() {
        assert!(is_allowed_navigation(
            &Url::parse("https://example.com/").unwrap()
        ));
        assert!(!is_allowed_navigation(
            &Url::parse("https://tauri.localhost/index.html").unwrap()
        ));
        assert!(is_allowed_navigation(
            &Url::parse("https://tauri.localhost/site-probe.html").unwrap()
        ));
        assert!(!is_allowed_navigation(
            &Url::parse("file:///C:/Windows/win.ini").unwrap()
        ));
    }
    #[test]
    fn profile_groups_are_stable_and_separate() {
        assert_eq!(
            profile_identifier("shared").unwrap(),
            profile_identifier("bluesky").unwrap()
        );
        assert_eq!(
            profile_identifier("isolated").unwrap(),
            profile_identifier("reddit").unwrap()
        );
        assert_ne!(
            profile_identifier("shared").unwrap(),
            profile_identifier("isolated").unwrap()
        );
        assert_ne!(
            profile_identifier("generic").unwrap(),
            profile_identifier("shared").unwrap()
        );
    }
}

pub fn close(window: &Window, label: &str) -> Result<(), String> {
    view(window, label)?
        .close()
        .map_err(|error| error.to_string())
}

pub fn navigate(window: &Window, label: &str, url: Url) -> Result<(), String> {
    view(window, label)?
        .navigate(url)
        .map_err(|error| error.to_string())
}

pub fn current_url(window: &Window, label: &str) -> Result<Url, String> {
    view(window, label)?
        .url()
        .map_err(|error| error.to_string())
}

pub fn go_back(window: &Window, label: &str) -> Result<(), String> {
    view(window, label)?
        .eval("window.history.back()")
        .map_err(|error| error.to_string())
}

pub fn go_forward(window: &Window, label: &str) -> Result<(), String> {
    view(window, label)?
        .eval("window.history.forward()")
        .map_err(|error| error.to_string())
}

pub fn reload(window: &Window, label: &str) -> Result<(), String> {
    view(window, label)?
        .reload()
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
pub fn open_external(url: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    let operation = std::ffi::OsStr::new("open")
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let target = std::ffi::OsStr::new(url)
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    // `ShellExecuteW` delegates the validated HTTP(S) URL to the user's default
    // browser. This path is invoked only from a local-shell user action.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if result as isize <= 32 {
        Err("Windows could not open the default browser.".into())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn open_external(_: &str) -> Result<(), String> {
    Err("Opening external URLs is currently supported only on Windows.".into())
}
