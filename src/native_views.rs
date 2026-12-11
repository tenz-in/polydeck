//! The only module that touches Tauri's unstable native child-WebView API.
//!
//! Keep workspace rules and product state in `main.rs`; this module only
//! creates and operates native views under the fixed shell-only security policy.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use tauri::webview::{NewWindowResponse, PermissionResponse, Webview, WebviewBuilder};
use tauri::{Emitter, LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl, Window};
use url::Url;

#[cfg(windows)]
static FILTER_TOKENS: OnceLock<Mutex<std::collections::HashMap<String, i64>>> = OnceLock::new();

#[cfg(windows)]
static WHEEL_EVENT_WINDOW: OnceLock<Window> = OnceLock::new();

#[cfg(windows)]
const SHIFT_WHEEL_SUBCLASS_ID: usize = 0x5044_504c;

// Opt-in J5 trace: wheel routing only, written to a fixed per-user temp file.
#[cfg(windows)]
static WHEEL_DIAGNOSTICS: OnceLock<bool> = OnceLock::new();
#[cfg(windows)]
static WHEEL_DIAGNOSTIC_LOCK: Mutex<()> = Mutex::new(());

#[cfg(windows)]
fn wheel_diagnostics_enabled() -> bool {
    *WHEEL_DIAGNOSTICS.get_or_init(|| {
        std::env::var_os("POLYDECK_WHEEL_DIAGNOSTICS").as_deref() == Some(std::ffi::OsStr::new("1"))
    })
}

#[cfg(windows)]
fn wheel_diagnostic(message: &str) {
    if !wheel_diagnostics_enabled() {
        return;
    }
    use std::io::Write;
    let _guard = WHEEL_DIAGNOSTIC_LOCK.lock().ok();
    let path = std::env::temp_dir().join("PolydeckPlus-wheel-input.log");
    if std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() >= 1024 * 1024) {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default();
        let _ = writeln!(file, "{millis} {message}");
    }
}

#[cfg(windows)]
unsafe fn wheel_window_class(hwnd: windows_sys::Win32::Foundation::HWND) -> String {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let mut name = [0u16; 128];
    let length = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..length.max(0) as usize])
}

#[cfg(windows)]
unsafe extern "system" fn shift_wheel_subclass(
    hwnd: windows_sys::Win32::Foundation::HWND,
    message: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
    subclass_id: usize,
    _: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_MENU, VK_SHIFT};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetParent, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_NCDESTROY,
    };

    if wheel_diagnostics_enabled() && (message == WM_MOUSEWHEEL || message == WM_MOUSEHWHEEL) {
        let delta = ((wparam >> 16) as u16) as i16;
        let shift_flag = (wparam & 0xffff) & 0x0004 != 0;
        let shift_down = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
        let alt_down = unsafe { GetKeyState(VK_MENU as i32) } < 0;
        let class = unsafe { wheel_window_class(hwnd) };
        let parent = unsafe { GetParent(hwnd) };
        wheel_diagnostic(&format!(
            "event={} hwnd={:#x} parent={:#x} class={:?} delta={} wparam={:#x} shift_flag={} shift_down={} alt_down={} current_handler={}",
            if message == WM_MOUSEWHEEL {
                "WM_MOUSEWHEEL"
            } else {
                "WM_MOUSEHWHEEL"
            },
            hwnd as usize,
            parent as usize,
            class,
            delta,
            wparam,
            shift_flag,
            shift_down,
            alt_down,
            if message == WM_MOUSEHWHEEL || shift_flag {
                "consume"
            } else {
                "forward"
            }
        ));
    }

    // Windows commonly translates Shift+vertical-wheel into a horizontal
    // wheel message before it reaches WebView2. Also accept MK_SHIFT on
    // WM_MOUSEWHEEL for devices/runtimes that preserve the original message.
    if message == WM_MOUSEHWHEEL || (message == WM_MOUSEWHEEL && (wparam & 0xffff) & 0x0004 != 0) {
        let delta = ((wparam >> 16) as u16) as i16;
        if delta != 0 {
            if let Some(window) = WHEEL_EVENT_WINDOW.get() {
                let direction = if delta > 0 { -1i8 } else { 1i8 };
                let _ = window.emit_to(
                    tauri::EventTarget::webview("shell"),
                    "shift-wheel-column",
                    direction,
                );
            }
            // Modified wheel is the explicit column-navigation gesture. Plain
            // wheel events continue through WebView2 unchanged.
            return 0;
        }
    }

    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    if message == WM_NCDESTROY {
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(shift_wheel_subclass), subclass_id);
        }
    }
    result
}

#[cfg(windows)]
unsafe extern "system" fn collect_child_window(
    hwnd: windows_sys::Win32::Foundation::HWND,
    data: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::core::BOOL {
    if data != 0 {
        let windows = unsafe { &mut *(data as *mut Vec<windows_sys::Win32::Foundation::HWND>) };
        windows.push(hwnd);
    }
    1
}

#[cfg(windows)]
fn install_shift_wheel_navigation(view: &Webview, window: Window) {
    use windows::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::{Shell::SetWindowSubclass, WindowsAndMessaging::EnumChildWindows};

    let _ = WHEEL_EVENT_WINDOW.set(window);
    let view_label = view.label().to_owned();
    let _ = view.with_webview(move |platform| unsafe {
        let mut parent = HWND::default();
        if platform.controller().ParentWindow(&mut parent).is_ok() {
            let mut children = Vec::new();
            let _ = EnumChildWindows(
                parent.0,
                Some(collect_child_window),
                &mut children as *mut _ as isize,
            );
            let mut installed = 0usize;
            if wheel_diagnostics_enabled() {
                wheel_diagnostic(&format!(
                    "install view={} parent={:#x} enumerated_descendants={}",
                    view_label,
                    parent.0 as usize,
                    children.len()
                ));
            }
            for child in children {
                if wheel_diagnostics_enabled() {
                    let class = wheel_window_class(child);
                    let child_parent =
                        windows_sys::Win32::UI::WindowsAndMessaging::GetParent(child);
                    wheel_diagnostic(&format!(
                        "subclass_candidate view={} hwnd={:#x} parent={:#x} class={:?}",
                        view_label, child as usize, child_parent as usize, class
                    ));
                }
                let child_installed = SetWindowSubclass(
                    child,
                    Some(shift_wheel_subclass),
                    SHIFT_WHEEL_SUBCLASS_ID,
                    0,
                ) != 0;
                installed += child_installed as usize;
                if wheel_diagnostics_enabled() {
                    wheel_diagnostic(&format!(
                        "subclass_result hwnd={:#x} success={child_installed}",
                        child as usize
                    ));
                }
            }
            // WebView2 routes wheel input to its child HWNDs. Retain a parent
            // fallback for shell surfaces and runtime variants that route it
            // through the host; a handled child message is consumed once.
            installed += (SetWindowSubclass(
                parent.0,
                Some(shift_wheel_subclass),
                SHIFT_WHEEL_SUBCLASS_ID,
                0,
            ) != 0) as usize;
            if installed == 0 {
                eprintln!("Could not attach the native Shift+wheel column handler.");
            }
            if wheel_diagnostics_enabled() {
                wheel_diagnostic(&format!(
                    "install_complete view={} subclass_count={installed}",
                    view_label
                ));
            }
        }
    });
}

#[cfg(windows)]
fn install_navigation_tracking(view: &Webview, window: Window, label: String) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::ICoreWebView2, SourceChangedEventHandler};

    let _ = view.with_webview(move |platform| unsafe {
        let Ok(core): Result<ICoreWebView2, _> = platform.controller().CoreWebView2() else {
            return;
        };
        let handler = SourceChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(sender) = sender {
                let mut raw = std::mem::zeroed();
                if sender.Source(&mut raw).is_ok() {
                    let url = webview2_com::take_pwstr(raw);
                    let _ = window.emit_to(
                        tauri::EventTarget::webview("shell"),
                        "column-location-changed",
                        serde_json::json!({ "viewLabel": label, "url": url }),
                    );
                }
            }
            Ok(())
        }));
        let mut token = Default::default();
        let _ = core.add_SourceChanged(&handler, &mut token);
    });
}

#[cfg(not(windows))]
fn install_navigation_tracking(_: &Webview, _: Window, _: String) {}

#[cfg(not(windows))]
fn install_shift_wheel_navigation(_: &Webview, _: Window) {}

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
            if event_kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && key == windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE as u32
            {
                // Escape is observed natively without consuming it; the site
                // keeps its normal key behavior while the shell cancels an
                // active bounded Rewind operation if there is one.
                let _ = key_window.emit_to(
                    tauri::EventTarget::webview("shell"),
                    "feed-rewind-escape-cancel",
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
    let view = window.add_child(
        builder,
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(width, height),
    )?;
    install_shift_wheel_navigation(&view, window.clone());
    Ok(())
}

pub fn profile_identifier(profile: &str) -> Result<[u8; 16], String> {
    match profile {
        // These aliases preserve historical profile identities. New columns
        // are assigned through the neutral catalog's Default profile.
        "shared" | "bluesky" => return Ok([0x41; 16]),
        "isolated" | "reddit" => return Ok([0x42; 16]),
        crate::profile_catalog::DEFAULT_PROFILE_ID => return Ok([0x43; 16]),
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
    let bootstrap = is_filter_bootstrap(url);
    let fixture = url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.path() == "/site-probe.html"
        && url.username().is_empty()
        && url.password().is_none();
    bootstrap
        || fixture
        || (matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && !is_shell_origin(url))
}

fn is_filter_bootstrap(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.path() == "/filter-bootstrap.html"
        && url.username().is_empty()
        && url.password().is_none()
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
    filter_policy: &str,
    theme: &str,
    darken_website_content: bool,
    navigation_generation: std::sync::Arc<AtomicU64>,
    document_ready: std::sync::Arc<AtomicBool>,
) -> tauri::Result<()> {
    let profile_identifier = profile_identifier(profile).map_err(std::io::Error::other)?;
    let pending_external = match &initial_url {
        WebviewUrl::External(url) => Some(url.clone()),
        _ => None,
    };
    let start_url = if pending_external.is_some() {
        WebviewUrl::App("filter-bootstrap.html".into())
    } else {
        initial_url
    };
    let diagnostic_label = label.to_owned();
    let bootstrap_seen = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let bootstrap_guard = bootstrap_seen.clone();
    let generation_for_navigation = navigation_generation.clone();
    let ready_for_navigation = document_ready.clone();
    let ready_for_load = document_ready;
    let builder = WebviewBuilder::new(label, start_url)
        .use_https_scheme(true)
        .profile_identifier(profile_identifier)
        .data_directory(data_directory.to_path_buf())
        .initialization_script(initialization_script)
        .devtools(false)
        .on_navigation(move |url| {
            if is_filter_bootstrap(url) {
                return !bootstrap_guard.swap(true, std::sync::atomic::Ordering::AcqRel);
            }
            let allowed = is_allowed_navigation(url);
            if allowed {
                generation_for_navigation.fetch_add(1, Ordering::AcqRel);
                ready_for_navigation.store(false, Ordering::Release);
            }
            allowed
        })
        .on_page_load(move |webview, payload| {
            crate::record_startup_page_load(&diagnostic_label, payload.event());
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started) {
                ready_for_load.store(false, Ordering::Release);
            }
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                let loaded_url = payload.url().clone();
                // A delayed Finished event must not install CSS into a newer
                // document after a fast redirect or navigation.
                if webview.url().is_ok_and(|current| current == loaded_url) {
                    ready_for_load.store(true, Ordering::Release);
                    apply_cosmetic_filter(&webview, &diagnostic_label, &loaded_url);
                }
            }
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
    install_shift_wheel_navigation(&view, window.clone());
    install_navigation_tracking(&view, window.clone(), label.to_owned());
    if let Err(error) =
        apply_website_appearance(&view, theme, darken_website_content, window.theme().ok())
    {
        eprintln!("WebView2 appearance initialization was unavailable: {error}");
    }
    install_external_popup_policy(&view, window.clone());
    if let Some(url) = pending_external {
        if let Err(error) = install_request_filter(&view, label, filter_policy) {
            let _ = view.close();
            return Err(error);
        }
        if let Err(error) = view.navigate(url) {
            let _ = remove_request_filter(window, label);
            let _ = view.close();
            return Err(error);
        }
    }
    Ok(())
}

/// Apply WebView2's profile-scoped native color scheme and Chromium's native
/// auto-dark override. CDP is intentionally limited to this WebView target;
/// no page script or stylesheet is injected.
pub(crate) fn apply_website_appearance(
    view: &tauri::Webview,
    theme: &str,
    darken_website_content: bool,
    system_theme: Option<tauri::Theme>,
) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        use webview2_com::{
            CallDevToolsProtocolMethodCompletedHandler,
            Microsoft::Web::WebView2::Win32::{
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT, ICoreWebView2, ICoreWebView2_13,
            },
        };
        use windows::core::{Interface, PCWSTR, w};

        let effective_dark = match theme {
            "dark" => true,
            "light" => false,
            _ => matches!(system_theme, Some(tauri::Theme::Dark)),
        };
        let preference = match theme {
            "dark" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
            "light" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
            _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
        };
        let failure = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
        let failure_sink = failure.clone();
        view.with_webview(move |platform| unsafe {
            let core: ICoreWebView2 = match platform.controller().CoreWebView2() {
                Ok(core) => core,
                Err(error) => {
                    *failure_sink.lock().unwrap() = Some(format!("WebView2 core: {error}"));
                    return;
                }
            };
            let profile = match core.cast::<ICoreWebView2_13>().and_then(|v| v.Profile()) {
                Ok(profile) => profile,
                Err(error) => {
                    *failure_sink.lock().unwrap() =
                        Some(format!("WebView2 profile color scheme: {error}"));
                    return;
                }
            };
            if let Err(error) = profile.SetPreferredColorScheme(preference) {
                *failure_sink.lock().unwrap() =
                    Some(format!("WebView2 preferred color scheme: {error}"));
                return;
            }

            let parameters = format!(
                r#"{{"enabled":{}}}"#,
                darken_website_content && effective_dark
            );
            let parameters = windows::core::HSTRING::from(parameters);
            let callback = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                move |result, response| {
                    if let Err(error) = result {
                        eprintln!("WebView2 auto-dark CDP command was rejected: {error}");
                    } else if !response.is_empty() && response != "{}" {
                        eprintln!("WebView2 auto-dark CDP response: {response}");
                    }
                    Ok(())
                },
            ));
            if let Err(error) = core.CallDevToolsProtocolMethod(
                w!("Emulation.setAutoDarkModeOverride"),
                PCWSTR(parameters.as_ptr()),
                &callback,
            ) {
                *failure_sink.lock().unwrap() =
                    Some(format!("WebView2 auto-dark override: {error}"));
            }
        })?;
        if let Some(error) = failure.lock().ok().and_then(|mut error| error.take()) {
            return Err(std::io::Error::other(error).into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (view, theme, darken_website_content, system_theme);
        Ok(())
    }
}

/// Refresh only Polydeck's bounded cosmetic stylesheet in the current
/// top-level HTTPS document. No page data is read and no page-to-host channel
/// is created. A stale URL check is repeated inside the evaluated code to
/// protect against navigation between the native check and evaluation.
pub(crate) fn refresh_cosmetic_filter(view: &Webview, label: &str) {
    let Ok(url) = view.url() else { return };
    apply_cosmetic_filter(view, label, &url);
}

fn apply_cosmetic_filter(view: &Webview, label: &str, expected_url: &Url) {
    if !matches!(view.url(), Ok(current) if current == *expected_url) {
        return;
    }
    let css = crate::adblock_filter::global()
        .cosmetic_stylesheet_for(label, expected_url.as_str())
        .unwrap_or_default();
    let (Ok(expected_json), Ok(css_json), Ok(style_id_json)) = (
        serde_json::to_string(expected_url.as_str()),
        serde_json::to_string(&css),
        serde_json::to_string(crate::adblock_filter::cosmetic_style_id()),
    ) else {
        return;
    };
    let script = format!(
        "(()=>{{if(window.top!==window||window.location.href!=={expected_json})return;const id={style_id_json};const old=document.getElementById(id);const css={css_json};if(!css){{if(old&&old instanceof HTMLStyleElement)old.remove();return}}let node=old;if(node&&!(node instanceof HTMLStyleElement)){{node.remove();node=null}}if(!node){{node=document.createElement('style');node.id=id;node.setAttribute('data-polydeck-owned','');(document.head||document.documentElement).appendChild(node)}}if(node.textContent!==css)node.textContent=css;}})();"
    );
    let _ = view.eval(script);
}

#[cfg(windows)]
fn install_request_filter(view: &Webview, label: &str, policy: &str) -> tauri::Result<()> {
    use crate::adblock_filter;
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, ICoreWebView2, ICoreWebView2_2,
        },
        WebResourceRequestedEventHandler,
    };
    use windows::core::{HSTRING, Interface, PCWSTR, w};

    let runtime = adblock_filter::global();
    let policy_ref = runtime
        .register_view(label, policy)
        .map_err(std::io::Error::other)?;
    let label_owned = label.to_owned();
    let runtime_for_handler = runtime.clone();
    let handler_label = label_owned.clone();
    let install_error = std::sync::Arc::new(Mutex::new(None::<String>));
    let error_sink = install_error.clone();
    let registration = view.with_webview(move |platform| unsafe {
        let controller = platform.controller();
        let core: ICoreWebView2 = match controller.CoreWebView2() {
            Ok(core) => core,
            Err(error) => {
                *error_sink.lock().unwrap() = Some(format!("controller:{:#x}", error.code().0));
                return;
            }
        };
        let environment = match core
            .cast::<ICoreWebView2_2>()
            .and_then(|core2| core2.Environment())
        {
            Ok(environment) => environment,
            Err(error) => {
                *error_sink.lock().unwrap() = Some(format!("environment:{:#x}", error.code().0));
                return;
            }
        };
        let wildcard = HSTRING::from("*");
        if core
            .AddWebResourceRequestedFilter(
                PCWSTR(wildcard.as_ptr()),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            )
            .is_err()
        {
            *error_sink.lock().unwrap() = Some("filter-registration".into());
            return;
        }
        let core_for_source = core.clone();
        let policy_for_handler = policy_ref.clone();
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let _callback_timer = runtime_for_handler.callback_timer();
            let Some(args) = args else { return Ok(()) };
            let _active_column_policy =
                policy_for_handler.load(std::sync::atomic::Ordering::Acquire);
            let request = args.Request()?;
            let mut raw_uri = Default::default();
            let mut raw_method = Default::default();
            request.Uri(&mut raw_uri)?;
            request.Method(&mut raw_method)?;
            let uri = webview2_com::take_pwstr(raw_uri);
            let method = webview2_com::take_pwstr(raw_method);
            let mut raw_source = Default::default();
            core_for_source.Source(&mut raw_source)?;
            let source = webview2_com::take_pwstr(raw_source);
            let mut resource_context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut resource_context)?;
            let context = match resource_context {
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
                _ => return Ok(()),
            };
            if !runtime_for_handler.should_block(&handler_label, &uri, &source, context, &method) {
                return Ok(());
            }
            let response = environment.CreateWebResourceResponse(
                None,
                204,
                w!("No Content"),
                w!("Content-Length: 0\r\nCache-Control: no-store"),
            )?;
            args.SetResponse(&response)?;
            Ok(())
        }));
        let mut token = 0i64;
        if core.add_WebResourceRequested(&handler, &mut token).is_err() {
            *error_sink.lock().unwrap() = Some("event-registration".into());
            return;
        }
        if let Ok(mut tokens) = FILTER_TOKENS.get_or_init(Default::default).lock() {
            tokens.insert(label_owned.clone(), token);
        }
    });
    if let Err(error) = registration {
        runtime.unregister_view(label);
        return Err(std::io::Error::other(error).into());
    }
    if let Some(error) = install_error.lock().ok().and_then(|mut error| error.take()) {
        runtime.unregister_view(label);
        return Err(
            std::io::Error::other(format!("WebView2 request filter failed: {error}")).into(),
        );
    }
    Ok(())
}

#[cfg(not(windows))]
fn install_request_filter(_: &Webview, _: &str, _: &str) -> tauri::Result<()> {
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

pub fn get_view(window: &Window, label: &str) -> Result<Webview, String> {
    view(window, label)
}

/// Call one fixed host-owned WebView2 DevTools method. The caller controls
/// which methods and parameters may be used; this is not a website or shell
/// invoke command. The callback is completed exactly once, including
/// controller/submission failures.
#[cfg(windows)]
pub fn call_devtools_protocol(
    view: &Webview,
    method: &'static str,
    parameters: &str,
    completed: impl FnOnce(Result<String, String>) + Send + 'static,
) -> Result<(), String> {
    use std::sync::{Arc, Mutex};
    use webview2_com::{
        CallDevToolsProtocolMethodCompletedHandler,
        Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2Controller},
    };
    use windows::core::HSTRING;

    type Completion = Box<dyn FnOnce(Result<String, String>) + Send + 'static>;
    let completion: Arc<Mutex<Option<Completion>>> =
        Arc::new(Mutex::new(Some(Box::new(completed))));
    let method_name = HSTRING::from(method);
    let parameters = HSTRING::from(parameters);
    let completion_for_dispatch = Arc::clone(&completion);
    view.with_webview(move |platform| unsafe {
        let finish = |result: Result<String, String>| {
            if let Ok(mut slot) = completion_for_dispatch.lock() {
                if let Some(callback) = slot.take() {
                    callback(result);
                }
            }
        };
        let result = (|| -> windows::core::Result<()> {
            let controller: ICoreWebView2Controller = platform.controller();
            let core: ICoreWebView2 = controller.CoreWebView2()?;
            let completion_for_callback = Arc::clone(&completion_for_dispatch);
            let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                move |status, response| {
                    let value = status
                        .map(|_| response)
                        .map_err(|_| "WebView2 DevTools request failed".to_owned());
                    if let Ok(mut slot) = completion_for_callback.lock() {
                        if let Some(callback) = slot.take() {
                            callback(value);
                        }
                    }
                    Ok(())
                },
            ));
            core.CallDevToolsProtocolMethod(&method_name, &parameters, &handler)
        })();
        if let Err(error) = &result {
            finish(Err(format!("WebView2 DevTools submission failed: {error}")));
        }
    })
    .map_err(|error| format!("Could not schedule native WebView2 access: {error}"))?;
    // Tauri may schedule this closure onto the UI thread. Returning from
    // `with_webview` only confirms scheduling, not execution or completion.
    // The caller's single-flight lease must therefore remain owned by the
    // actual DevTools callback, even if its own bounded wait expires.
    Ok(())
}

#[cfg(not(windows))]
pub fn call_devtools_protocol(
    _: &Webview,
    _: &'static str,
    _: &str,
    completed: impl FnOnce(Result<String, String>) + Send + 'static,
) -> Result<(), String> {
    completed(Err("Feed Rewind requires WebView2 on Windows.".into()));
    Err("Feed Rewind requires WebView2 on Windows.".into())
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
            profile_identifier(crate::profile_catalog::DEFAULT_PROFILE_ID).unwrap(),
            [0x43; 16]
        );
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
    #[cfg(windows)]
    let cleanup = remove_request_filter(window, label);
    let close = view(window, label)?
        .close()
        .map_err(|error| error.to_string());
    #[cfg(windows)]
    {
        close.and(cleanup)
    }
    #[cfg(not(windows))]
    {
        close
    }
}

#[cfg(windows)]
fn remove_request_filter(window: &Window, label: &str) -> Result<(), String> {
    use crate::adblock_filter;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
    use windows::core::Interface;

    let token = FILTER_TOKENS
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "Request filter registry is unavailable.")?
        .remove(label);
    if let Some(token) = token
        && let Some(webview) = window.get_webview(label)
    {
        webview
            .with_webview(move |platform| unsafe {
                let controller = platform.controller();
                let Ok(core): Result<ICoreWebView2, _> = controller.CoreWebView2() else {
                    return;
                };
                let _ = core.remove_WebResourceRequested(token);
                if let Ok(core2) = core.cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2>()
                    && let Ok(_environment) = core2.Environment()
                {
                    let wildcard = windows::core::HSTRING::from("*");
                    let _ = core.RemoveWebResourceRequestedFilter(
                        windows::core::PCWSTR(wildcard.as_ptr()),
                        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    );
                }
            })
            .map_err(|error| error.to_string())?;
    }
    adblock_filter::global().unregister_view(label);
    Ok(())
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
