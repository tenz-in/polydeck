//! The only module that touches Tauri's unstable native child-WebView API.
//!
//! Keep workspace rules and product state in `main.rs`; this module only
//! creates and operates native views under the fixed shell-only security policy.

use std::path::{Path, PathBuf};

use tauri::webview::{NewWindowResponse, PermissionResponse, Webview, WebviewBuilder};
use tauri::{Emitter, LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl, Window};
use url::Url;

#[cfg(windows)]
fn install_external_popup_policy(view: &Webview, window: Window) {
    use webview2_com::{
        AcceleratorKeyPressedEventHandler,
        Microsoft::Web::WebView2::Win32::ICoreWebView2,
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, ICoreWebView2Controller,
        },
        NewWindowRequestedEventHandler,
    };

    let _ = view.with_webview(move |platform| unsafe {
        let controller: ICoreWebView2Controller = platform.controller();
        let Ok(core): Result<ICoreWebView2, _> = controller.CoreWebView2() else {
            return;
        };
        let handler = NewWindowRequestedEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut initiated = std::mem::zeroed();
            let mut raw = std::mem::zeroed();
            // WebView2 owns the event args for the callback duration. Every request
            // is marked handled; only user-initiated, credential-free HTTP(S) URLs
            // are delegated to the Windows default browser.
            let _ = args.IsUserInitiated(&mut initiated);
            let _ = args.Uri(&mut raw);
            let target = webview2_com::take_pwstr(raw);
            let _ = args.SetHandled(true);
            if initiated.as_bool() && safe_external_target(&target) {
                let _ = open_external(&target);
            }
            Ok(())
        }));
        let mut token = Default::default();
        let _ = core.add_NewWindowRequested(&handler, &mut token);

        let key_window = window.clone();
        let accelerator = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut event_kind = std::mem::zeroed();
            let mut key = 0u32;
            args.KeyEventKind(&mut event_kind)?;
            args.VirtualKey(&mut key)?;
            let control_down = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(
                windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL as i32,
            ) < 0;
            let shift_down = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(
                windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT as i32,
            ) < 0;
            if event_kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && key == b'B' as u32
                && control_down
                && shift_down
            {
                args.SetHandled(true)?;
                let _ = key_window.emit_to(
                    tauri::EventTarget::webview("shell"),
                    "restore-toolbar-shortcut",
                    (),
                );
            }
            Ok(())
        }));
        let mut key_token = Default::default();
        let _ = controller.add_AcceleratorKeyPressed(&accelerator, &mut key_token);
    });
}

#[cfg(not(windows))]
fn install_external_popup_policy(_: &Webview, _: Window) {}

fn safe_external_target(value: &str) -> bool {
    Url::parse(value).ok().is_some_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && !is_shell_origin(&url)
    })
}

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
        "shared" | "bluesky" => return Ok([0x41; 16]),
        "isolated" | "reddit" => return Ok([0x42; 16]),
        "generic" => return Ok([0x43; 16]),
        value
            if value.starts_with("custom-")
                && value.len() <= 64
                && value
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') => {}
        _ => return Err("Unknown browser profile.".into()),
    }
    // Custom profile IDs map to a stable WebView2 profile identifier. Two
    // independent 64-bit FNV streams provide a deterministic 128-bit key;
    // no user data or authentication material is involved.
    let mut a = 0xcbf29ce484222325u64;
    let mut b = 0x84222325cbf29ce4u64;
    for byte in profile.bytes() {
        a = (a ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        b = (b ^ u64::from(byte.rotate_left(1))).wrapping_mul(0x100000001b3);
    }
    let mut result = [0u8; 16];
    result[..8].copy_from_slice(&a.to_le_bytes());
    result[8..].copy_from_slice(&b.to_le_bytes());
    Ok(result)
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

fn reader_action_entry(url: &Url, column_id: &str, generation: u64) -> Option<String> {
    if url.scheme() != "https"
        || url.host_str() != Some("tauri.localhost")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/rss-open"
    {
        return None;
    }
    let pairs: Vec<_> = url.query_pairs().collect();
    let column_ok = pairs
        .iter()
        .any(|(key, value)| key == "column" && value == column_id);
    let generation_ok = pairs
        .iter()
        .any(|(key, value)| key == "generation" && value.as_ref() == generation.to_string());
    if !column_ok || !generation_ok {
        return None;
    }
    let entry_id = pairs.iter().find(|(key, _)| key == "entry")?.1.to_string();
    (entry_id.len() <= 8192 && !entry_id.is_empty()).then_some(entry_id)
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
    let diagnostic_label = label.to_owned();
    let builder = WebviewBuilder::new(label, initial_url)
        .use_https_scheme(true)
        .profile_identifier(profile_identifier)
        .data_directory(data_directory.to_path_buf())
        .initialization_script(initialization_script)
        .devtools(false)
        .on_navigation(is_allowed_navigation)
        .on_page_load(move |_, payload| {
            crate::record_startup_page_load(&diagnostic_label, payload.event());
        })
        .on_new_window(deny_new_window)
        .on_permission_request(deny_permissions);

    // Tauri's unstable builder is intentionally contained here. Child creation
    // remains on the same async setup/command path used by the approved spike.
    let view = window.add_child(
        builder,
        LogicalPosition::new(0.0, 68.0),
        LogicalSize::new(1120.0, 686.0),
    )?;
    install_external_popup_policy(&view, window.clone());
    Ok(())
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ArticleRequest {
    column_id: String,
    entry_id: String,
    generation: u64,
}

pub fn rss_reader_route(column_id: &str, generation: u64) -> String {
    format!("https://tauri.localhost/rss-reader.html?column={column_id}&generation={generation}")
}

pub fn create_rss_reader(
    window: &Window,
    label: &str,
    column_id: &str,
    generation: u64,
) -> tauri::Result<()> {
    let column = column_id.to_owned();
    let expected = rss_reader_route(column_id, generation);
    let window_for_route = window.clone();
    let builder = WebviewBuilder::new(
        label,
        WebviewUrl::App(PathBuf::from(format!(
            "rss-reader.html?column={column_id}&generation={generation}"
        ))),
    )
    .use_https_scheme(true)
    .initialization_script(format!(
        "window.__POLYDECK_READER_GENERATION__={generation};window.__POLYDECK_READER_ROUTE__={};",
        serde_json::to_string(&expected).unwrap_or_else(|_| "\"\"".into())
    ))
    .devtools(false)
    .on_navigation(move |url| {
        if url.as_str() == expected {
            return true;
        }
        if let Some(entry_id) = reader_action_entry(url, &column, generation) {
            let request = ArticleRequest {
                column_id: column.clone(),
                entry_id,
                generation,
            };
            let _ = window_for_route.emit_to(
                tauri::EventTarget::webview("shell"),
                "rss-open-article",
                request,
            );
        }
        false
    })
    .on_new_window(deny_new_window)
    .on_permission_request(deny_permissions);
    window.add_child(
        builder,
        LogicalPosition::new(0.0, 68.0),
        LogicalSize::new(1120.0, 686.0),
    )?;
    Ok(())
}

pub fn deliver_rss_payload<T: serde::Serialize>(
    window: &Window,
    label: &str,
    column_id: &str,
    generation: u64,
    payload: &T,
) -> Result<(), String> {
    let expected = rss_reader_route(column_id, generation);
    let actual = current_url(window, label)?;
    if actual.as_str() != expected {
        return Err(
            "Reader document route or generation changed; feed data was not delivered.".into(),
        );
    }
    let payload_json = serde_json::to_string(payload).map_err(|error| error.to_string())?;
    let payload_literal =
        serde_json::to_string(&payload_json).map_err(|error| error.to_string())?;
    let route_literal = serde_json::to_string(&expected).map_err(|error| error.to_string())?;
    let script = format!(
        "(()=>{{const f=()=>{{if(location.href!=={route_literal}||window.__POLYDECK_READER_ROUTE__!=={route_literal}||window.__POLYDECK_READER_GENERATION__!=={generation})return;if(typeof window.__polydeckRender==='function')window.__polydeckRender(JSON.parse({payload_literal}));else setTimeout(f,100)}};f()}})();"
    );
    view(window, label)?
        .eval(&script)
        .map_err(|error| error.to_string())
}

pub fn create_article(
    window: &Window,
    label: &str,
    url: Url,
    profile_identifier: [u8; 16],
    data_directory: &Path,
) -> tauri::Result<()> {
    if !is_allowed_article_navigation(&url) {
        return Err(std::io::Error::other("Unsafe article URL.").into());
    }
    let builder = WebviewBuilder::new(label, WebviewUrl::External(url))
        .use_https_scheme(true)
        .profile_identifier(profile_identifier)
        .data_directory(data_directory.to_path_buf())
        .devtools(false)
        .on_navigation(is_allowed_article_navigation)
        .on_new_window(deny_new_window)
        .on_permission_request(deny_permissions);
    window.add_child(
        builder,
        LogicalPosition::new(0.0, 68.0),
        LogicalSize::new(1120.0, 686.0),
    )?;
    Ok(())
}

fn is_allowed_article_navigation(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && !is_shell_origin(url)
}

fn view(window: &Window, label: &str) -> Result<Webview, String> {
    window
        .get_webview(label)
        .ok_or_else(|| "Native view is unavailable.".into())
}

/// Read back physical child-WebView bounds after a geometry update. Kept at
/// the compatibility boundary so diagnostics compare requested and applied
/// native geometry without reaching into WebView2 internals.
pub fn applied_bounds(
    window: &Window,
    label: &str,
) -> Result<Option<(i32, i32, u32, u32)>, String> {
    let Some(webview) = window.get_webview(label) else {
        return Ok(None);
    };
    let position = webview.position().map_err(|error| error.to_string())?;
    let size = webview.size().map_err(|error| error.to_string())?;
    Ok(Some((position.x, position.y, size.width, size.height)))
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
    fn popup_targets_allow_only_credential_free_http_and_https() {
        assert!(safe_external_target("https://example.com/article"));
        assert!(safe_external_target("http://example.com/article"));
        assert!(!safe_external_target("javascript:alert(1)"));
        assert!(!safe_external_target("mailto:a@example.com"));
        assert!(!safe_external_target("https://user:pw@example.com/"));
        assert!(!safe_external_target("https://tauri.localhost/index.html"));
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
        let custom = profile_identifier("custom-123abc-1").unwrap();
        assert_eq!(custom, profile_identifier("custom-123abc-1").unwrap());
        assert_ne!(custom, profile_identifier("custom-123abc-2").unwrap());
        assert!(profile_identifier("custom invalid").is_err());
    }

    #[test]
    fn reader_action_requires_exact_local_origin_column_and_generation() {
        let action = Url::parse("https://tauri.localhost/rss-open?column=col-1&entry=https%3A%2F%2Ffeed.test%2Frss%7Cid%3A1&generation=7").unwrap();
        assert_eq!(
            reader_action_entry(&action, "col-1", 7).as_deref(),
            Some("https://feed.test/rss|id:1")
        );
        assert!(reader_action_entry(&action, "col-2", 7).is_none());
        assert!(reader_action_entry(&action, "col-1", 8).is_none());
        assert!(
            reader_action_entry(
                &Url::parse("https://tauri.localhost/rss-open?column=col-1&entry=x&generation=7")
                    .unwrap(),
                "col-1",
                7
            )
            .is_some()
        );
        assert!(
            reader_action_entry(
                &Url::parse("https://example.com/rss-open?column=col-1&entry=x&generation=7")
                    .unwrap(),
                "col-1",
                7
            )
            .is_none()
        );
        assert!(
            reader_action_entry(
                &Url::parse(
                    "https://tauri.localhost:443/rss-open?column=col-1&entry=x&generation=7"
                )
                .unwrap(),
                "col-1",
                7
            )
            .is_some()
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
