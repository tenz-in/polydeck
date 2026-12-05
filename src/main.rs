use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use tauri::{
    LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl, Window,
    webview::{NewWindowResponse, PermissionResponse, Webview, WebviewBuilder},
    window::WindowBuilder,
};

const SITE_COUNT: usize = 4;
const SHELL_HEIGHT: f64 = 154.0;
const NARROW_WIDTH: f64 = 900.0;

#[derive(Clone, Copy)]
struct LayoutState {
    visible_count: usize,
    selected: usize,
    order: [usize; SITE_COUNT],
}

fn site_label(index: usize) -> String {
    format!("site-{}", char::from(b'a' + index as u8))
}

fn profile_identifier(index: usize) -> [u8; 16] {
    if index < 2 { [0x41; 16] } else { [0x42; 16] }
}

fn is_shell_origin(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

fn is_safe_site_navigation(url: &url::Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

fn is_test_fixture_url(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.path() == "/site-probe.html"
        && url.username().is_empty()
        && url.password().is_none()
}

fn get_profile_root() -> Result<PathBuf, String> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "Windows LOCALAPPDATA is unavailable.".to_owned())?;
    let root = PathBuf::from(local_app_data)
        .join("PolydeckPlus")
        .join("phase-c")
        .join("webview-data");
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    Ok(root)
}

fn deny_new_window(
    _: url::Url,
    _: tauri::webview::NewWindowFeatures,
) -> NewWindowResponse<tauri::Wry> {
    NewWindowResponse::Deny
}

fn deny_permissions(_: Webview, _: tauri::webview::PermissionKind) -> PermissionResponse {
    PermissionResponse::Deny
}

fn site_index(label: &str) -> Option<usize> {
    (0..SITE_COUNT).find(|index| site_label(*index) == label)
}

fn move_site(order: &mut [usize; SITE_COUNT], index: usize, target: usize) -> bool {
    let Some(current) = order.iter().position(|site| *site == index) else {
        return false;
    };
    if target >= SITE_COUNT {
        return false;
    }
    if current < target {
        order[current..=target].rotate_left(1);
    } else if current > target {
        order[target..=current].rotate_right(1);
    }
    true
}

fn parse_site_url(value: &str) -> Result<url::Url, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("Enter a URL between 1 and 2048 characters.".into());
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = url::Url::parse(&candidate).map_err(|_| "The URL is malformed.".to_owned())?;
    if !is_safe_site_navigation(&parsed) {
        return Err("Only HTTP(S) site URLs without embedded credentials are allowed.".into());
    }
    Ok(parsed)
}

fn apply_layout(window: &Window, state: LayoutState) -> tauri::Result<()> {
    let physical = window.inner_size()?;
    let scale = window.scale_factor()?;
    let client = physical.to_logical::<f64>(scale);
    let shell = window.get_webview("shell").expect("shell child exists");
    shell.set_bounds(Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(client.width, SHELL_HEIGHT.min(client.height)).into(),
    })?;

    let narrow = client.width < NARROW_WIDTH;
    let columns = state.visible_count.clamp(1, SITE_COUNT);
    let actual_visible = if narrow { 1 } else { columns };
    window.set_title(&format!(
        "Polydeck+ — Phase C Technical Spikes [visible={actual_visible}; configured={columns}]"
    ))?;
    let area_height = (client.height - SHELL_HEIGHT).max(1.0);
    let area_width = client.width.max(1.0);
    for slot in 0..SITE_COUNT {
        let index = state.order[slot];
        let Some(webview) = window.get_webview(&site_label(index)) else {
            continue;
        };
        let visible = if narrow {
            index == state.selected
        } else if columns == 1 {
            index == state.selected
        } else {
            slot < columns
        };
        if !visible {
            webview.hide()?;
            continue;
        }
        let (x, width) = if narrow || columns == 1 {
            (0.0, area_width)
        } else {
            let width = area_width / columns as f64;
            (
                slot as f64 * width,
                if slot + 1 == columns {
                    area_width - x_for(slot, width)
                } else {
                    width
                },
            )
        };
        webview.set_bounds(Rect {
            position: LogicalPosition::new(x, SHELL_HEIGHT).into(),
            size: LogicalSize::new(width.max(1.0), area_height).into(),
        })?;
        webview.show()?;
    }
    Ok(())
}

fn x_for(index: usize, width: f64) -> f64 {
    index as f64 * width
}

fn add_test_site(
    window: &Window,
    index: usize,
    profile_root: &PathBuf,
    boot_id: &str,
) -> tauri::Result<()> {
    let label = site_label(index);
    let init =
        format!("window.__POLYDECK_SLOT__ = '{label}'; window.__POLYDECK_BOOT_ID__ = '{boot_id}';");
    let builder = WebviewBuilder::new(&label, WebviewUrl::App("site-probe.html".into()))
        .use_https_scheme(true)
        .profile_identifier(profile_identifier(index))
        .data_directory(profile_root.clone())
        .initialization_script(init)
        .devtools(false)
        .on_navigation(|url| is_safe_site_navigation(url) || is_test_fixture_url(url))
        .on_new_window(deny_new_window)
        .on_permission_request(deny_permissions);
    window.add_child(
        builder,
        LogicalPosition::new(0.0, SHELL_HEIGHT),
        LogicalSize::new(1120.0, 686.0),
    )?;
    Ok(())
}

fn new_boot_id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .to_string()
}

#[tauri::command]
fn shell_probe() -> &'static str {
    "shell capability active"
}

#[tauri::command]
fn set_column_count(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    count: usize,
) -> Result<(), String> {
    if !(1..=SITE_COUNT).contains(&count) {
        return Err("Column count must be between one and four.".into());
    }
    let snapshot = {
        let mut layout = state.lock().map_err(|_| "Layout state unavailable.")?;
        layout.visible_count = count;
        *layout
    };
    apply_layout(&window, snapshot).map_err(|error| error.to_string())
}

#[tauri::command]
fn select_site(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    index: usize,
) -> Result<(), String> {
    if index >= SITE_COUNT {
        return Err("Unknown site column.".into());
    }
    let snapshot = {
        let mut layout = state.lock().map_err(|_| "Layout state unavailable.")?;
        if window.get_webview(&site_label(index)).is_none() {
            return Err("Site view is closed; restore it before selecting it.".into());
        }
        layout.selected = index;
        let slot = layout
            .order
            .iter()
            .position(|site| *site == index)
            .unwrap_or(index);
        layout.visible_count = layout.visible_count.max(slot + 1);
        *layout
    };
    apply_layout(&window, snapshot).map_err(|error| error.to_string())?;
    if let Some(webview) = window.get_webview(&site_label(index)) {
        webview.set_focus().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn close_site(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    site: String,
) -> Result<usize, String> {
    let index = site_index(&site).ok_or_else(|| "Unknown site column.".to_owned())?;
    let order = state.lock().map_err(|_| "Layout state unavailable.")?.order;
    let webview = window
        .get_webview(&site)
        .ok_or_else(|| "Site view is already closed.".to_owned())?;
    webview.close().map_err(|error| error.to_string())?;

    let next = order.iter().copied().find(|candidate| {
        *candidate != index && window.get_webview(&site_label(*candidate)).is_some()
    });
    let open_count = order
        .iter()
        .filter(|candidate| {
            **candidate != index && window.get_webview(&site_label(**candidate)).is_some()
        })
        .count();
    let snapshot = {
        let mut layout = state.lock().map_err(|_| "Layout state unavailable.")?;
        move_site(&mut layout.order, index, SITE_COUNT - 1);
        if layout.selected == index
            && let Some(next) = next
        {
            layout.selected = next;
        }
        layout.visible_count = layout.visible_count.min(open_count.max(1));
        *layout
    };
    apply_layout(&window, snapshot).map_err(|error| error.to_string())?;
    Ok(snapshot.selected)
}

#[tauri::command]
async fn restore_site(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    site: String,
) -> Result<(), String> {
    let index = site_index(&site).ok_or_else(|| "Unknown site column.".to_owned())?;
    if window.get_webview(&site).is_some() {
        return Err("Site view is already open.".into());
    }
    let profile_root = get_profile_root()?;
    add_test_site(&window, index, &profile_root, &new_boot_id())
        .map_err(|error| error.to_string())?;
    let snapshot = {
        let mut layout = state.lock().map_err(|_| "Layout state unavailable.")?;
        layout.selected = index;
        let open_count = (0..SITE_COUNT)
            .filter(|candidate| window.get_webview(&site_label(*candidate)).is_some())
            .count();
        layout.visible_count = open_count.clamp(1, SITE_COUNT);
        *layout
    };
    apply_layout(&window, snapshot).map_err(|error| error.to_string())
}

#[tauri::command]
fn move_site_to_first(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    index: usize,
) -> Result<(), String> {
    if index >= SITE_COUNT || window.get_webview(&site_label(index)).is_none() {
        return Err("Open site column is required.".into());
    }
    let snapshot = {
        let mut layout = state.lock().map_err(|_| "Layout state unavailable.")?;
        move_site(&mut layout.order, index, 0);
        layout.selected = index;
        *layout
    };
    apply_layout(&window, snapshot).map_err(|error| error.to_string())
}

#[tauri::command]
fn navigate_site(window: Window, site: String, url: String) -> Result<String, String> {
    if site_index(&site).is_none() {
        return Err("Unknown site column.".into());
    }
    let parsed = parse_site_url(&url)?;
    let webview = window
        .get_webview(&site)
        .ok_or_else(|| "Site view is unavailable.".to_owned())?;
    webview
        .navigate(parsed.clone())
        .map_err(|error| error.to_string())?;
    Ok(parsed.to_string())
}

fn main() {
    let requested_columns = std::env::args()
        .skip(1)
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == "--phase-c-visible-views")
        .and_then(|pair| pair[1].parse::<usize>().ok())
        .filter(|count| (1..=SITE_COUNT).contains(count))
        .unwrap_or(SITE_COUNT);
    let layout_state = Arc::new(Mutex::new(LayoutState {
        visible_count: requested_columns,
        selected: 0,
        order: [0, 1, 2, 3],
    }));
    let setup_state = Arc::clone(&layout_state);

    tauri::Builder::default()
        .manage(layout_state)
        .invoke_handler(tauri::generate_handler![
            shell_probe,
            set_column_count,
            select_site,
            navigate_site,
            close_site,
            restore_site,
            move_site_to_first
        ])
        .setup(move |app| {
            let window = WindowBuilder::new(app, "workspace")
                .title("Polydeck+ — Phase C Technical Spikes")
                .inner_size(1440.0, 960.0)
                .build()?;

            let shell = WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()))
                .use_https_scheme(true)
                .devtools(false)
                .on_navigation(is_shell_origin)
                .on_new_window(deny_new_window);
            window.add_child(
                shell,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(1440.0, SHELL_HEIGHT),
            )?;

            let profile_root = get_profile_root().map_err(std::io::Error::other)?;
            let boot_id = new_boot_id();
            for index in 0..SITE_COUNT {
                add_test_site(&window, index, &profile_root, &boot_id)?;
            }

            let resize_window = window.clone();
            let resize_state = Arc::clone(&setup_state);
            window.on_window_event(move |event| {
                if matches!(event, tauri::WindowEvent::Resized(_)) {
                    let snapshot = resize_state
                        .lock()
                        .map(|state| *state)
                        .unwrap_or(LayoutState {
                            visible_count: 4,
                            selected: 0,
                            order: [0, 1, 2, 3],
                        });
                    if let Err(error) = apply_layout(&resize_window, snapshot) {
                        eprintln!("resize layout failed: {error}");
                    }
                }
            });

            let snapshot = *setup_state
                .lock()
                .map_err(|_| std::io::Error::other("layout state unavailable"))?;
            apply_layout(&window, snapshot)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Polydeck+ technical spike failed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_urls_are_normalized_and_restricted_to_http_s() {
        assert_eq!(
            parse_site_url("example.org").unwrap().as_str(),
            "https://example.org/"
        );
        assert_eq!(
            parse_site_url("http://example.org/path").unwrap().as_str(),
            "http://example.org/path"
        );
        assert!(parse_site_url("file:///C:/secret.txt").is_err());
        assert!(parse_site_url("javascript:alert(1)").is_err());
        assert!(parse_site_url("https://user:pass@example.org").is_err());
    }

    #[test]
    fn shell_origin_is_exact_and_https_only() {
        assert!(is_shell_origin(
            &url::Url::parse("https://tauri.localhost/").unwrap()
        ));
        assert!(!is_shell_origin(
            &url::Url::parse("http://tauri.localhost/").unwrap()
        ));
        assert!(!is_shell_origin(
            &url::Url::parse("https://tauri.localhost.evil.example/").unwrap()
        ));
        assert!(!is_shell_origin(
            &url::Url::parse("https://user@tauri.localhost/").unwrap()
        ));
    }

    #[test]
    fn test_fixture_exception_is_limited_to_the_exact_local_route() {
        assert!(is_test_fixture_url(
            &url::Url::parse("https://tauri.localhost/site-probe.html").unwrap()
        ));
        assert!(!is_test_fixture_url(
            &url::Url::parse("https://tauri.localhost:444/site-probe.html").unwrap()
        ));
        assert!(!is_test_fixture_url(
            &url::Url::parse("https://tauri.localhost/other.html").unwrap()
        ));
    }

    #[test]
    fn site_reordering_moves_one_slot_without_losing_the_others() {
        let mut order = [0, 1, 2, 3];
        assert!(move_site(&mut order, 2, 0));
        assert_eq!(order, [2, 0, 1, 3]);
        assert!(move_site(&mut order, 2, 3));
        assert_eq!(order, [0, 1, 3, 2]);
        assert!(!move_site(&mut order, 4, 0));
    }
}
