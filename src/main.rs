mod native_views;

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tauri::{LogicalPosition, LogicalSize, Rect, WebviewUrl, Window, window::WindowBuilder};
use url::Url;

const MAX_COLUMNS: usize = 4;
const SHELL_HEIGHT: f64 = 68.0;
const SHELL_PANEL_HEIGHT: f64 = 320.0;
const NARROW_WIDTH: f64 = 900.0;
const MIN_COLUMN_WIDTH: f64 = 220.0;
const PROFILE_ROOT_ARG: &str = "--phase-c-test-profile-root";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Column {
    id: String,
    title: String,
    url: String,
    width: f64,
    profile_id: String,
    #[serde(skip_serializing)]
    view_label: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LayoutSnapshot {
    columns: Vec<Column>,
    closed_columns: Vec<Column>,
    selected_id: String,
    focused_id: Option<String>,
}

#[derive(Clone)]
struct LayoutState {
    columns: Vec<Column>,
    closed_columns: Vec<Column>,
    selected_id: String,
    focused_id: Option<String>,
    panel_open: bool,
    next_id: u64,
    next_view_id: u64,
}

fn snapshot(state: &LayoutState) -> LayoutSnapshot {
    LayoutSnapshot {
        columns: state.columns.clone(),
        closed_columns: state.closed_columns.clone(),
        selected_id: state.selected_id.clone(),
        focused_id: state.focused_id.clone(),
    }
}

fn profile_root() -> Result<PathBuf, String> {
    if is_external_profile_probe_binary() {
        let root = std::env::temp_dir().join("PolydeckPlus-PhaseC-ExternalProfile");
        fs::create_dir_all(&root).map_err(|error| error.to_string())?;
        return Ok(root);
    }
    if let Some(root) = std::env::args_os()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == PROFILE_ROOT_ARG)
        .map(|pair| PathBuf::from(pair[1].clone()))
    {
        fs::create_dir_all(&root).map_err(|error| error.to_string())?;
        return Ok(root);
    }
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "Windows LOCALAPPDATA is unavailable.".to_owned())?;
    let root = PathBuf::from(local_app_data)
        .join("PolydeckPlus")
        .join("phase-c")
        .join("webview-data");
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    Ok(root)
}

fn is_external_profile_probe_binary() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .is_some_and(|stem| stem.eq_ignore_ascii_case("polydeck-plus-external-profile-probe"))
}

fn external_security_probe_enabled() -> bool {
    std::env::args().any(|arg| arg == "--phase-c-external-security-probe")
}

fn external_profile_probe_enabled() -> bool {
    std::env::args().any(|arg| arg == "--phase-c-external-profile-probe")
        || is_external_profile_probe_binary()
}

fn new_boot_id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .to_string()
}

fn initialization_script(id: &str, profile: &str, boot_id: &str) -> String {
    let mut script = format!(
        "window.__POLYDECK_SLOT__ = '{id}'; window.__POLYDECK_PROFILE__ = '{profile}'; window.__POLYDECK_BOOT_ID__ = '{boot_id}';"
    );
    if external_profile_probe_enabled() {
        script.push_str(r#";
(() => {
  if (location.protocol !== 'https:' || location.host === 'tauri.localhost') return;
  const group = window.__POLYDECK_PROFILE__ || 'isolated';
  const key = `polydeck-phase-c-profile-marker-${window.__POLYDECK_BOOT_ID__ || 'run'}`;
  const previous = localStorage.getItem(key);
  const expected = previous === null ? (group === 'shared' ? 'first shared view' : 'isolated from shared')
    : previous === group ? (group === 'shared' ? 'shared marker visible' : 'isolated marker visible')
    : 'FAIL: marker leaked across profile groups';
  localStorage.setItem(key, group);
  const show = () => {
    const report = document.createElement('pre');
    report.id = 'polydeck-profile-isolation-probe-report';
    report.setAttribute('role', 'status');
    report.textContent = `EXTERNAL HTTPS PROFILE PROBE\n${group}\n${expected.startsWith('FAIL') ? expected : `PASS: ${expected}`}`;
    report.style.cssText = 'position:fixed;z-index:2147483647;top:8px;left:8px;margin:0;padding:12px;background:#171d27;color:#c8f7d5;border:2px solid #58d68d;border-radius:8px;font:14px/1.5 monospace;white-space:pre-wrap;pointer-events:none';
    (document.body || document.documentElement).appendChild(report);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', show, { once: true }); else show();
})();"#);
    }
    if external_security_probe_enabled() {
        script.push_str(r#";
(() => {
  if (location.protocol !== 'https:' || location.host === 'tauri.localhost') return;
  const results = [];
  const bridge = window.__TAURI__?.core?.invoke;
  const report = document.createElement('pre');
  report.id = 'polydeck-security-probe-report';
  report.setAttribute('role', 'status');
  report.style.cssText = 'position:fixed;z-index:2147483647;top:8px;left:8px;margin:0;padding:12px;background:#171d27;color:#c8f7d5;border:2px solid #58d68d;border-radius:8px;font:14px/1.5 monospace;white-space:pre-wrap;pointer-events:none';
  const update = () => report.textContent = `EXTERNAL ORIGIN SECURITY PROBE\n${results.join('\n')}`;
  const run = async () => {
    (document.body || document.documentElement).appendChild(report);
    try { await bridge('shell_probe'); results.push('shell command: UNEXPECTEDLY ALLOWED'); }
    catch (_) { results.push('shell command: DENIED'); }
    try { results.push(`popup: ${window.open('https://example.com/') ? 'UNEXPECTEDLY OPENED' : 'DENIED'}`); }
    catch (_) { results.push('popup: DENIED'); }
    try { await new Promise((resolve, reject) => navigator.geolocation.getCurrentPosition(resolve, reject, {timeout: 1500})); results.push('permission: UNEXPECTEDLY GRANTED'); }
    catch (_) { results.push('permission: DENIED'); }
    update();
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', run, {once:true}); else run();
})();"#);
    }
    script
}

fn validate_url(value: &str) -> Result<Url, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("Enter a URL between 1 and 2048 characters.".into());
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let url = Url::parse(&candidate).map_err(|_| "The URL is malformed.".to_owned())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.host_str() == Some("tauri.localhost")
    {
        return Err("Only external HTTP(S) URLs without embedded credentials are allowed.".into());
    }
    Ok(url)
}

fn initial_column(
    id: u64,
    index: usize,
    url: String,
    title: &str,
    profile: &str,
    width: f64,
) -> Column {
    Column {
        id: format!("column-{id}"),
        title: title.to_owned(),
        url,
        width,
        profile_id: profile.to_owned(),
        view_label: format!("site-{}", char::from(b'a' + index as u8)),
    }
}

fn new_runtime_label(state: &mut LayoutState) -> String {
    let label = format!("view-{}", state.next_view_id);
    state.next_view_id += 1;
    label
}

fn normalize_widths(columns: &mut [Column]) {
    let sum: f64 = columns.iter().map(|column| column.width).sum();
    if sum > f64::EPSILON {
        for column in columns {
            column.width /= sum;
        }
    }
}

fn apply_layout(window: &Window, state: &LayoutState) -> tauri::Result<()> {
    let physical = window.inner_size()?;
    let scale = window.scale_factor()?;
    let client = physical.to_logical::<f64>(scale);
    let shell_height = if state.panel_open {
        SHELL_PANEL_HEIGHT
    } else {
        SHELL_HEIGHT
    };
    native_views::set_bounds(
        window,
        "shell",
        Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(client.width, shell_height.min(client.height)).into(),
        },
    )?;
    window.set_title("Polydeck+")?;
    let area_height = (client.height - shell_height).max(1.0);
    let area_width = client.width.max(1.0);
    let narrow = client.width < NARROW_WIDTH;
    let focused_id = state.focused_id.as_deref();
    let total_width: f64 = state.columns.iter().map(|column| column.width).sum();
    let mut x = 0.0;
    for column in &state.columns {
        let focus_only = focused_id.is_some();
        let visible = if let Some(focused_id) = focused_id {
            column.id == focused_id
        } else if narrow {
            column.id == state.selected_id
        } else {
            true
        };
        if !visible {
            native_views::set_visible(window, &column.view_label, false)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            continue;
        }
        let width = if focus_only || narrow {
            area_width
        } else {
            area_width * column.width / total_width
        };
        native_views::set_bounds(
            window,
            &column.view_label,
            Rect {
                position: LogicalPosition::new(
                    if focus_only || narrow { 0.0 } else { x },
                    shell_height,
                )
                .into(),
                size: LogicalSize::new(width.max(1.0), area_height).into(),
            },
        )?;
        native_views::set_visible(window, &column.view_label, true)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        if !focus_only && !narrow {
            x += width;
        }
    }
    Ok(())
}

fn find_column(state: &LayoutState, id: &str) -> Result<usize, String> {
    state
        .columns
        .iter()
        .position(|column| column.id == id)
        .ok_or_else(|| "Column no longer exists.".into())
}

fn new_column_state(
    state: &mut LayoutState,
    url: String,
    title: String,
    profile_id: String,
    width: f64,
) -> Column {
    let id_num = state.next_id;
    state.next_id += 1;
    Column {
        id: format!("column-{id_num}"),
        title,
        url,
        width,
        profile_id,
        view_label: new_runtime_label(state),
    }
}

fn create_column_view(
    window: &Window,
    column: &Column,
    root: &std::path::Path,
) -> tauri::Result<()> {
    let url = if external_profile_probe_enabled() {
        Url::parse("https://example.com/").expect("static probe URL")
    } else {
        Url::parse(&column.url).map_err(std::io::Error::other)?
    };
    let target = if url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.path() == "/site-probe.html"
        && !external_profile_probe_enabled()
    {
        WebviewUrl::App("site-probe.html".into())
    } else {
        WebviewUrl::External(url)
    };
    native_views::create(
        window,
        &column.view_label,
        target,
        &column.profile_id,
        root,
        initialization_script(&column.id, &column.profile_id, &new_boot_id()),
    )
}

fn update_layout(
    window: &Window,
    state: &tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<LayoutSnapshot, String> {
    let layout = state
        .lock()
        .map_err(|_| "Layout state unavailable.")?
        .clone();
    apply_layout(window, &layout).map_err(|error| error.to_string())?;
    Ok(snapshot(&layout))
}

#[tauri::command]
fn shell_probe() -> &'static str {
    "shell capability active"
}

#[tauri::command]
fn get_layout(state: tauri::State<'_, Arc<Mutex<LayoutState>>>) -> Result<LayoutSnapshot, String> {
    let state = state.lock().map_err(|_| "Layout state unavailable.")?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_shell_panel(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    open: bool,
) -> Result<(), String> {
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    state.panel_open = open;
    apply_layout(&window, &state).map_err(|error| error.to_string())
}

#[tauri::command]
fn select_column(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let column = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let index = find_column(&state, &id)?;
        state.selected_id = id.clone();
        if state.focused_id.is_some() {
            state.focused_id = Some(id.clone());
        }
        state.columns[index].clone()
    };
    update_layout(&window, &state)?;
    native_views::focus(&window, &column.view_label)?;
    let state = state.lock().map_err(|_| "Layout state unavailable.")?;
    Ok(snapshot(&state))
}

#[tauri::command]
async fn add_column(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<LayoutSnapshot, String> {
    let root = profile_root()?;
    let new_column = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        if state.columns.len() >= MAX_COLUMNS {
            return Err("The PoC supports at most four columns.".into());
        }
        let selected = state.columns[find_column(&state, &state.selected_id)?].clone();
        let url = native_views::current_url(&window, &selected.view_label)
            .map(|url| url.to_string())
            .unwrap_or(selected.url);
        let old_count = state.columns.len();
        let new_width = 1.0 / (old_count + 1) as f64;
        for column in &mut state.columns {
            column.width *= old_count as f64 / (old_count + 1) as f64;
        }
        let column = new_column_state(
            &mut state,
            url.clone(),
            "New column".into(),
            selected.profile_id.clone(),
            new_width,
        );
        column
    };
    create_column_view(&window, &new_column, &root).map_err(|error| error.to_string())?;
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    state.columns.push(new_column.clone());
    state.selected_id = new_column.id;
    state.focused_id = None;
    normalize_widths(&mut state.columns);
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
async fn duplicate_column(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let root = profile_root()?;
    let duplicate = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        if state.columns.len() >= MAX_COLUMNS {
            return Err("The PoC supports at most four columns.".into());
        }
        let source = state.columns[find_column(&state, &id)?].clone();
        let url = native_views::current_url(&window, &source.view_label)
            .map(|url| url.to_string())
            .unwrap_or(source.url.clone());
        let old_count = state.columns.len();
        let width = 1.0 / (old_count + 1) as f64;
        for column in &mut state.columns {
            column.width *= old_count as f64 / (old_count + 1) as f64;
        }
        new_column_state(
            &mut state,
            url,
            format!("Copy of {}", source.title),
            source.profile_id,
            width,
        )
    };
    create_column_view(&window, &duplicate, &root).map_err(|error| error.to_string())?;
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    state.columns.push(duplicate.clone());
    state.selected_id = duplicate.id;
    state.focused_id = None;
    normalize_widths(&mut state.columns);
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
async fn close_column(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let column = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        if state.columns.len() <= 1 {
            return Err("At least one column must remain open.".into());
        }
        state.columns[find_column(&state, &id)?].clone()
    };
    native_views::close(&window, &column.view_label)?;
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    let index = find_column(&state, &id)?;
    state.columns.remove(index);
    state.closed_columns.push(column.clone());
    if state.closed_columns.len() > MAX_COLUMNS {
        state.closed_columns.remove(0);
    }
    if state.selected_id == id {
        state.selected_id = state.columns[index.min(state.columns.len() - 1)].id.clone();
    }
    if state.focused_id.as_deref() == Some(&id) {
        state.focused_id = None;
    }
    normalize_widths(&mut state.columns);
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
async fn restore_last_column(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<LayoutSnapshot, String> {
    let root = profile_root()?;
    let column = {
        let mut state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        if state.columns.len() >= MAX_COLUMNS {
            return Err("Close a column before restoring another.".into());
        }
        let mut column = state
            .closed_columns
            .pop()
            .ok_or_else(|| "No recently closed column is available.".to_owned())?;
        let restored_width = column.width;
        for existing in &mut state.columns {
            existing.width *= 1.0 - restored_width;
        }
        column.width = restored_width;
        column.view_label = new_runtime_label(&mut state);
        column
    };
    if let Err(error) = create_column_view(&window, &column, &root) {
        let mut state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        state.closed_columns.push(column);
        return Err(error.to_string());
    }
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    state.columns.push(column.clone());
    state.selected_id = column.id;
    state.focused_id = None;
    normalize_widths(&mut state.columns);
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn move_column(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    target_index: usize,
) -> Result<LayoutSnapshot, String> {
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    let current = find_column(&state, &id)?;
    if target_index >= state.columns.len() {
        return Err("Target column position is invalid.".into());
    }
    if current != target_index {
        let column = state.columns.remove(current);
        state.columns.insert(target_index, column);
    }
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn resize_boundary(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    boundary: usize,
    left_share: f64,
) -> Result<LayoutSnapshot, String> {
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    if !left_share.is_finite() || boundary + 1 >= state.columns.len() {
        return Err("Resize boundary is invalid.".into());
    }
    let client = window
        .inner_size()
        .map_err(|error| error.to_string())?
        .to_logical::<f64>(window.scale_factor().map_err(|error| error.to_string())?)
        .width;
    let pair = state.columns[boundary].width + state.columns[boundary + 1].width;
    let pair_pixels = (client * pair).max(1.0);
    let min_share = (MIN_COLUMN_WIDTH / pair_pixels).min(0.49);
    let left = left_share.clamp(min_share, 1.0 - min_share);
    state.columns[boundary].width = pair * left;
    state.columns[boundary + 1].width = pair * (1.0 - left);
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn equalize_columns(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<LayoutSnapshot, String> {
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    let width = 1.0 / state.columns.len() as f64;
    for column in &mut state.columns {
        column.width = width;
    }
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn equalize_boundary(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    boundary: usize,
) -> Result<LayoutSnapshot, String> {
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    if boundary + 1 >= state.columns.len() {
        return Err("Resize boundary is invalid.".into());
    }
    let half = (state.columns[boundary].width + state.columns[boundary + 1].width) / 2.0;
    state.columns[boundary].width = half;
    state.columns[boundary + 1].width = half;
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_focus_mode(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: Option<String>,
) -> Result<LayoutSnapshot, String> {
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    if let Some(id) = &id {
        find_column(&state, id)?;
        state.selected_id = id.clone();
    }
    state.focused_id = id;
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn rename_column(
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    title: String,
) -> Result<LayoutSnapshot, String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 48 {
        return Err("Column titles must contain 1–48 characters.".into());
    }
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    let index = find_column(&state, &id)?;
    state.columns[index].title = title.to_owned();
    Ok(snapshot(&state))
}

#[tauri::command]
fn navigate_column(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    url: String,
) -> Result<LayoutSnapshot, String> {
    let url = validate_url(&url)?;
    let label = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        state.columns[find_column(&state, &id)?].view_label.clone()
    };
    native_views::navigate(&window, &label, url.clone())?;
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    let index = find_column(&state, &id)?;
    state.columns[index].url = url.to_string();
    Ok(snapshot(&state))
}

#[tauri::command]
fn navigate_history(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    action: String,
) -> Result<(), String> {
    let label = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        state.columns[find_column(&state, &id)?].view_label.clone()
    };
    match action.as_str() {
        "back" => native_views::go_back(&window, &label),
        "forward" => native_views::go_forward(&window, &label),
        "reload" => native_views::reload(&window, &label),
        _ => Err("Unknown navigation action.".into()),
    }
}

#[tauri::command]
fn open_external(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<(), String> {
    let label = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        state.columns[find_column(&state, &id)?].view_label.clone()
    };
    let url = native_views::current_url(&window, &label)?.to_string();
    let url = validate_url(&url)?;
    native_views::open_external(url.as_str())
}

#[tauri::command]
async fn set_profile(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    profile_id: String,
) -> Result<LayoutSnapshot, String> {
    native_views::profile_identifier(&profile_id)?;
    let root = profile_root()?;
    let (mut replacement, old_label) = {
        let mut state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        let index = find_column(&state, &id)?;
        let mut replacement = state.columns[index].clone();
        let old_label = replacement.view_label.clone();
        replacement.view_label = new_runtime_label(&mut state);
        replacement.profile_id = profile_id;
        (replacement, old_label)
    };
    let current = native_views::current_url(&window, &old_label)
        .map(|url| url.to_string())
        .unwrap_or(replacement.url.clone());
    if let Ok(url) = Url::parse(&current) {
        replacement.url = url.to_string();
    }
    create_column_view(&window, &replacement, &root).map_err(|error| error.to_string())?;
    if let Err(error) = native_views::close(&window, &old_label) {
        let _ = native_views::close(&window, &replacement.view_label);
        return Err(error);
    }
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    let index = find_column(&state, &id)?;
    state.columns[index] = replacement;
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

fn shutdown_trace(event: &str) {
    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let path = PathBuf::from(local_app_data)
        .join("PolydeckPlus")
        .join("phase-c")
        .join("diagnostics");
    if fs::create_dir_all(&path).is_err() {
        return;
    }
    let file = path.join("shutdown-lifecycle.log");
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let line = format!("{timestamp} pid={} {event}\n", std::process::id());
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut file| std::io::Write::write_all(&mut file, line.as_bytes()));
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let initial_count = args
        .windows(2)
        .find(|pair| pair[0] == "--phase-c-native-views")
        .and_then(|pair| pair[1].parse::<usize>().ok())
        .filter(|count| matches!(count, 1 | 2 | 4))
        .unwrap_or(MAX_COLUMNS);
    let window_width = args
        .windows(2)
        .find(|pair| pair[0] == "--phase-d1-window-width")
        .and_then(|pair| pair[1].parse::<f64>().ok())
        .filter(|width| (600.0..=1200.0).contains(width))
        .unwrap_or(1200.0);
    let route = if external_profile_probe_enabled() {
        "https://example.com/".to_owned()
    } else {
        "https://tauri.localhost/site-probe.html".to_owned()
    };
    let state = Arc::new(Mutex::new(LayoutState {
        columns: (0..initial_count)
            .map(|index| {
                let (title, profile) = match index {
                    0 => ("Bluesky", "shared"),
                    1 => ("Bluesky list", "shared"),
                    2 => ("Reddit home", "isolated"),
                    _ => ("Subreddit", "isolated"),
                };
                initial_column(
                    (index + 1) as u64,
                    index,
                    route.clone(),
                    title,
                    profile,
                    1.0 / initial_count as f64,
                )
            })
            .collect(),
        closed_columns: Vec::new(),
        selected_id: "column-1".into(),
        focused_id: None,
        panel_open: false,
        next_id: initial_count as u64 + 1,
        next_view_id: initial_count as u64 + 1,
    }));
    shutdown_trace("startup");

    tauri::Builder::default()
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            shell_probe,
            get_layout,
            set_shell_panel,
            select_column,
            add_column,
            duplicate_column,
            close_column,
            restore_last_column,
            move_column,
            resize_boundary,
            equalize_columns,
            equalize_boundary,
            set_focus_mode,
            rename_column,
            navigate_column,
            navigate_history,
            open_external,
            set_profile,
        ])
        .setup(move |app| {
            let window = WindowBuilder::new(app, "workspace")
                .title("Polydeck+")
                .inner_size(window_width, 740.0)
                .center()
                .build()?;
            let root = profile_root().map_err(std::io::Error::other)?;
            native_views::create_shell(&window, window_width, SHELL_HEIGHT)?;
            let columns = state
                .lock()
                .map_err(|_| std::io::Error::other("layout state unavailable"))?
                .columns
                .clone();
            for column in &columns {
                create_column_view(&window, column, &root)?;
            }
            let resize_window = window.clone();
            let resize_state = Arc::clone(&state);
            window.on_window_event(move |event| {
                if matches!(event, tauri::WindowEvent::Resized(_)) {
                    if let Ok(snapshot) = resize_state.lock().map(|state| state.clone()) {
                        if let Err(error) = apply_layout(&resize_window, &snapshot) {
                            eprintln!("resize layout failed: {error}");
                        }
                    }
                }
            });
            let layout = state
                .lock()
                .map_err(|_| std::io::Error::other("layout state unavailable"))?
                .clone();
            apply_layout(&window, &layout)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Polydeck+ D2 PoC failed to initialize")
        .run(|_app_handle, event| match event {
            tauri::RunEvent::ExitRequested { code, .. } => {
                shutdown_trace(&format!("exit-requested code={code:?}"))
            }
            tauri::RunEvent::Exit => shutdown_trace("exit"),
            _ => {}
        });
}
