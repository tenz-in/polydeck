mod native_views;
mod workspace;

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{LogicalPosition, LogicalSize, Rect, WebviewUrl, Window, window::WindowBuilder};
use url::Url;

const MAX_COLUMNS: usize = 4;
const SHELL_HEIGHT: f64 = 68.0;
const SHELL_PANEL_HEIGHT: f64 = 470.0;
const NARROW_WIDTH: f64 = 900.0;
const MIN_COLUMN_WIDTH: f64 = 220.0;
const PROFILE_ROOT_ARG: &str = "--phase-c-test-profile-root";

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Column {
    id: String,
    title: String,
    url: String,
    width: f64,
    profile_id: String,
    #[serde(skip)]
    view_label: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LayoutSnapshot {
    columns: Vec<Column>,
    closed_columns: Vec<Column>,
    selected_id: String,
    focused_id: Option<String>,
    workspaces: Vec<workspace::Workspace>,
    active_workspace_id: String,
    theme: String,
    theme_migration_pending: bool,
    recovery_notice: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ColumnDefaults {
    url: &'static str,
    title: &'static str,
    profile_id: &'static str,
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
    workspaces: Vec<workspace::Workspace>,
    active_workspace_id: String,
    theme: String,
    theme_migration_pending: bool,
    config_path: PathBuf,
    recovery_notice: Option<String>,
}

fn snapshot(state: &LayoutState) -> LayoutSnapshot {
    LayoutSnapshot {
        columns: state.columns.clone(),
        closed_columns: state.closed_columns.clone(),
        selected_id: state.selected_id.clone(),
        focused_id: state.focused_id.clone(),
        workspaces: state.workspaces.clone(),
        active_workspace_id: state.active_workspace_id.clone(),
        theme: state.theme.clone(),
        theme_migration_pending: state.theme_migration_pending,
        recovery_notice: state.recovery_notice.clone(),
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

fn column_defaults_for(kind: &str) -> Result<ColumnDefaults, String> {
    match kind {
        "bluesky" => Ok(ColumnDefaults {
            url: "https://bsky.app/",
            title: "Bluesky main feed",
            profile_id: "shared",
        }),
        "reddit" => Ok(ColumnDefaults {
            url: "https://www.reddit.com/",
            title: "Reddit home",
            profile_id: "isolated",
        }),
        "website" => Ok(ColumnDefaults {
            url: "https://example.com/",
            title: "Website",
            profile_id: "generic",
        }),
        _ => Err("Choose Bluesky, Reddit, or Website.".into()),
    }
}

fn validate_column_title(value: &str) -> Result<String, String> {
    let title = value.trim();
    if title.is_empty() || title.chars().count() > 48 {
        return Err("Column titles must contain 1–48 characters.".into());
    }
    Ok(title.to_owned())
}

fn validate_column_profile(profile_id: &str) -> Result<(), String> {
    if !matches!(profile_id, "shared" | "isolated" | "generic") {
        return Err("Choose a supported browser profile.".into());
    }
    native_views::profile_identifier(profile_id).map(|_| ())
}

fn is_local_fixture(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.path() == "/site-probe.html"
        && url.username().is_empty()
        && url.password().is_none()
}

fn reorder_columns(columns: &mut Vec<Column>, current: usize, target: usize) -> Result<(), String> {
    if current >= columns.len() || target >= columns.len() {
        return Err("Target column position is invalid.".into());
    }
    if current != target {
        let item = columns.remove(current);
        columns.insert(target, item);
    }
    Ok(())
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

fn workspace_from_layout(
    id: String,
    name: String,
    columns: &[Column],
    selected_id: &str,
) -> workspace::Workspace {
    workspace::Workspace {
        id,
        name,
        columns: columns
            .iter()
            .map(|column| workspace::SavedColumn {
                id: column.id.clone(),
                title: column.title.clone(),
                url: column.url.clone(),
                width: column.width,
                profile_id: column.profile_id.clone(),
            })
            .collect(),
        selected_id: selected_id.to_owned(),
    }
}

fn sync_active_workspace(state: &mut LayoutState) {
    if let Some(index) = state
        .workspaces
        .iter()
        .position(|workspace| workspace.id == state.active_workspace_id)
    {
        let name = state.workspaces[index].name.clone();
        state.workspaces[index] = workspace_from_layout(
            state.active_workspace_id.clone(),
            name,
            &state.columns,
            &state.selected_id,
        );
    }
}

fn persist_state(state: &mut LayoutState) -> Result<(), String> {
    sync_active_workspace(state);
    workspace::save(
        &state.config_path,
        &workspace::Config {
            format_version: workspace::CONFIG_VERSION,
            theme: state.theme.clone(),
            workspaces: state.workspaces.clone(),
            active_workspace_id: state.active_workspace_id.clone(),
        },
    )
}

fn runtime_columns(saved: &[workspace::SavedColumn], next_view_id: &mut u64) -> Vec<Column> {
    saved
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let label = format!("workspace-view-{next_view_id}");
            *next_view_id += 1;
            Column {
                id: item.id.clone(),
                title: item.title.clone(),
                url: item.url.clone(),
                width: item.width,
                profile_id: item.profile_id.clone(),
                view_label: if index < 4 {
                    format!("workspace-view-{}", *next_view_id - 1)
                } else {
                    label
                },
            }
        })
        .collect()
}

fn new_stable_id(prefix: &str, counter: u64) -> String {
    format!("{prefix}-{}-{counter}", new_boot_id())
}

fn copy_name(name: &str) -> String {
    let suffix = " copy";
    let keep = 48usize.saturating_sub(suffix.chars().count());
    format!("{}{}", name.chars().take(keep).collect::<String>(), suffix)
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
        id: new_stable_id("column", id_num),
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
    let target = if is_local_fixture(&url) && !external_profile_probe_enabled() {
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
    {
        let mut current = state.lock().map_err(|_| "Layout state unavailable.")?;
        persist_state(&mut current)?;
    }
    update_layout(&window, &state)?;
    native_views::focus(&window, &column.view_label)?;
    let state = state.lock().map_err(|_| "Layout state unavailable.")?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn get_column_defaults(kind: String) -> Result<ColumnDefaults, String> {
    column_defaults_for(&kind)
}

#[tauri::command]
async fn add_column(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    url: String,
    title: String,
    profile_id: String,
) -> Result<LayoutSnapshot, String> {
    let url = validate_url(&url)?;
    let title = validate_column_title(&title)?;
    validate_column_profile(&profile_id)?;
    let root = profile_root()?;
    let (new_column, previous_widths) = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        if state.columns.len() >= MAX_COLUMNS {
            return Err("The PoC supports at most four columns.".into());
        }
        let old_count = state.columns.len();
        let previous_widths = state
            .columns
            .iter()
            .map(|column| (column.id.clone(), column.width))
            .collect::<Vec<_>>();
        let new_width = 1.0 / (old_count + 1) as f64;
        for column in &mut state.columns {
            column.width *= old_count as f64 / (old_count + 1) as f64;
        }
        let column = new_column_state(&mut state, url.to_string(), title, profile_id, new_width);
        (column, previous_widths)
    };
    if let Err(error) = create_column_view(&window, &new_column, &root) {
        let mut state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        for (id, width) in previous_widths {
            if let Some(column) = state.columns.iter_mut().find(|column| column.id == id) {
                column.width = width;
            }
        }
        return Err(error.to_string());
    }
    let mut state = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?;
    state.columns.push(new_column.clone());
    state.selected_id = new_column.id;
    state.focused_id = None;
    normalize_widths(&mut state.columns);
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    persist_state(&mut state)?;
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
    persist_state(&mut state)?;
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
    persist_state(&mut state)?;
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
    persist_state(&mut state)?;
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
    reorder_columns(&mut state.columns, current, target_index)?;
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn resize_boundary(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    boundary: usize,
    left_share: f64,
    persist: Option<bool>,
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
    if persist.unwrap_or(true) {
        persist_state(&mut state)?;
    }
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
    persist_state(&mut state)?;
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
    persist_state(&mut state)?;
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
    persist_state(&mut state)?;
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
    persist_state(&mut state)?;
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
    persist_state(&mut state)?;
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
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

fn switch_workspace_views(
    window: &Window,
    state: &Arc<Mutex<LayoutState>>,
    id: &str,
    root: &std::path::Path,
) -> Result<LayoutSnapshot, String> {
    let (target, old) = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        sync_active_workspace(&mut state);
        let target = state
            .workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .cloned()
            .ok_or("Workspace no longer exists.")?;
        let old = state.columns.clone();
        let columns = runtime_columns(&target.columns, &mut state.next_view_id);
        (columns, old)
    };
    let mut created: Vec<String> = Vec::new();
    for column in &target {
        if let Err(error) = create_column_view(window, column, root) {
            for label in &created {
                let _ = native_views::close(window, label);
            }
            return Err(error.to_string());
        }
        created.push(column.view_label.clone());
    }
    for column in &old {
        if let Err(error) = native_views::close(window, &column.view_label) {
            for label in &created {
                let _ = native_views::close(window, label);
            }
            return Err(error);
        }
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    state.columns = target;
    state.active_workspace_id = id.to_owned();
    state.selected_id = state
        .workspaces
        .iter()
        .find(|workspace| workspace.id == id)
        .and_then(|workspace| {
            workspace
                .columns
                .iter()
                .any(|column| column.id == workspace.selected_id)
                .then(|| workspace.selected_id.clone())
        })
        .unwrap_or_else(|| state.columns[0].id.clone());
    state.closed_columns.clear();
    state.focused_id = None;
    persist_state(&mut state)?;
    apply_layout(window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_theme(
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    theme: String,
) -> Result<LayoutSnapshot, String> {
    if !matches!(theme.as_str(), "light" | "dark" | "system") {
        return Err("Invalid theme preference.".into());
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    state.theme = theme;
    state.theme_migration_pending = false;
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn create_workspace(
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    name: String,
) -> Result<LayoutSnapshot, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 48 {
        return Err("Workspace names must contain 1–48 characters.".into());
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    if state.workspaces.len() >= workspace::MAX_WORKSPACES {
        return Err("The PoC supports at most 32 workspaces.".into());
    }
    sync_active_workspace(&mut state);
    let selected = state.columns[find_column(&state, &state.selected_id)?].clone();
    let id = new_stable_id("workspace", state.next_id);
    state.next_id += 1;
    let column_id = new_stable_id("column", state.next_id);
    state.next_id += 1;
    let item = workspace::Workspace {
        id: id.clone(),
        name: name.to_owned(),
        columns: vec![workspace::SavedColumn {
            id: column_id.clone(),
            title: selected.title,
            url: selected.url,
            width: 1.0,
            profile_id: selected.profile_id,
        }],
        selected_id: column_id,
    };
    state.workspaces.push(item);
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn rename_workspace(
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    name: String,
) -> Result<LayoutSnapshot, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 48 {
        return Err("Workspace names must contain 1–48 characters.".into());
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let workspace = state
        .workspaces
        .iter_mut()
        .find(|workspace| workspace.id == id)
        .ok_or("Workspace no longer exists.")?;
    workspace.name = name.to_owned();
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn duplicate_workspace(
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    if state.workspaces.len() >= workspace::MAX_WORKSPACES {
        return Err("The PoC supports at most 32 workspaces.".into());
    }
    sync_active_workspace(&mut state);
    let mut copy = state
        .workspaces
        .iter()
        .find(|workspace| workspace.id == id)
        .cloned()
        .ok_or("Workspace no longer exists.")?;
    copy.id = new_stable_id("workspace", state.next_id);
    state.next_id += 1;
    copy.name = copy_name(&copy.name);
    for column in &mut copy.columns {
        column.id = new_stable_id("column", state.next_id);
        state.next_id += 1;
    }
    copy.selected_id = copy.columns[0].id.clone();
    state.workspaces.push(copy);
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

#[tauri::command]
async fn select_workspace(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let root = profile_root()?;
    switch_workspace_views(&window, state.inner(), &id, &root)
}

#[tauri::command]
async fn delete_workspace(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let root = profile_root()?;
    let active = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        if state.workspaces.len() <= 1 {
            return Err("The last workspace cannot be deleted.".into());
        }
        let index = state
            .workspaces
            .iter()
            .position(|workspace| workspace.id == id)
            .ok_or("Workspace no longer exists.")?;
        if id == state.active_workspace_id {
            let next = state.workspaces[(index + 1) % state.workspaces.len()]
                .id
                .clone();
            Some(next)
        } else {
            state.workspaces.remove(index);
            persist_state(&mut state)?;
            return Ok(snapshot(&state));
        }
    };
    let next = active.expect("active workspace branch selected");
    switch_workspace_views(&window, state.inner(), &next, &root)?;
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    state.workspaces.retain(|workspace| workspace.id != id);
    persist_state(&mut state)?;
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
    let default_columns = (0..initial_count)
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
        .collect::<Vec<_>>();
    let default_id = "workspace-personal".to_owned();
    let default_workspace = workspace_from_layout(
        default_id.clone(),
        "Personal".into(),
        &default_columns,
        "column-1",
    );
    let config_path = workspace::config_path().expect("workspace configuration path");
    let mut workspaces = vec![default_workspace];
    let mut active_workspace_id = default_id.clone();
    let mut theme = "system".to_owned();
    let mut theme_migration_pending = true;
    let mut columns = default_columns;
    let mut selected_id = "column-1".to_owned();
    let mut recovery_notice = None;
    match workspace::load(&config_path) {
        Ok(config) => {
            theme = config.theme;
            theme_migration_pending = false;
            workspaces = config.workspaces;
            active_workspace_id = config.active_workspace_id;
            let saved = workspaces
                .iter()
                .find(|workspace| workspace.id == active_workspace_id)
                .expect("validated active workspace");
            selected_id = saved.selected_id.clone();
            let mut next_view_id = 1;
            columns = runtime_columns(&saved.columns, &mut next_view_id);
        }
        Err(error) if error.starts_with("No workspace configuration") => {}
        Err(error) => match workspace::preserve_corrupt(&config_path) {
            Ok(Some(backup)) => {
                recovery_notice = Some(format!(
                    "Configuration was invalid and preserved as {}. A safe default workspace is active.",
                    backup.file_name().unwrap_or_default().to_string_lossy()
                ))
            }
            Ok(None) => {
                recovery_notice =
                    Some("Configuration was invalid; the safe default workspace is active.".into())
            }
            Err(preserve_error) => {
                recovery_notice = Some(format!(
                    "{error} Recovery copy failed: {preserve_error}. The original file was left in place; a safe default workspace is active."
                ))
            }
        },
    }
    let state = Arc::new(Mutex::new(LayoutState {
        columns,
        closed_columns: Vec::new(),
        selected_id,
        focused_id: None,
        panel_open: false,
        next_id: 100,
        next_view_id: initial_count as u64 + 1,
        workspaces,
        active_workspace_id,
        theme,
        theme_migration_pending,
        config_path,
        recovery_notice,
    }));
    shutdown_trace("startup");

    tauri::Builder::default()
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            shell_probe,
            get_layout,
            set_shell_panel,
            select_column,
            get_column_defaults,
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
            set_theme,
            create_workspace,
            rename_workspace,
            duplicate_workspace,
            select_workspace,
            delete_workspace,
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
            {
                let mut current = state
                    .lock()
                    .map_err(|_| std::io::Error::other("layout state unavailable"))?;
                persist_state(&mut current).map_err(std::io::Error::other)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture_column(id: &str) -> Column {
        Column {
            id: id.into(),
            title: id.into(),
            url: "https://example.com/".into(),
            width: 1.0,
            profile_id: "shared".into(),
            view_label: id.into(),
        }
    }
    #[test]
    fn external_urls_are_http_or_https_without_credentials_or_shell_origin() {
        assert!(validate_url("https://example.com/path").is_ok());
        assert!(validate_url("http://localhost:8080").is_ok());
        assert!(validate_url("javascript:alert(1)").is_err());
        assert!(validate_url("https://user:pass@example.com").is_err());
        assert!(validate_url("https://tauri.localhost/").is_err());
    }
    #[test]
    fn platform_presets_use_the_existing_persistent_site_profiles() {
        let bluesky = column_defaults_for("bluesky").unwrap();
        assert_eq!(bluesky.url, "https://bsky.app/");
        assert_eq!(bluesky.profile_id, "shared");

        let reddit = column_defaults_for("reddit").unwrap();
        assert_eq!(reddit.url, "https://www.reddit.com/");
        assert_eq!(reddit.profile_id, "isolated");

        let website = column_defaults_for("website").unwrap();
        assert_eq!(website.url, "https://example.com/");
        assert_eq!(website.profile_id, "generic");
        assert!(column_defaults_for("linkedin").is_err());
    }
    #[test]
    fn new_column_inputs_validate_url_title_and_profile_selection() {
        assert_eq!(
            validate_url("bsky.app/profile/test").unwrap().as_str(),
            "https://bsky.app/profile/test"
        );
        assert!(validate_url("file:///C:/Windows/win.ini").is_err());
        assert!(validate_url("https://user:pass@example.com").is_err());
        assert_eq!(validate_column_title("  Reading  ").unwrap(), "Reading");
        assert!(validate_column_title(" ").is_err());
        assert!(validate_column_title(&"x".repeat(49)).is_err());
        assert!(validate_column_profile("shared").is_ok());
        assert!(validate_column_profile("isolated").is_ok());
        assert!(validate_column_profile("generic").is_ok());
        assert!(validate_column_profile("unknown").is_err());
    }
    #[test]
    fn fixture_exception_matches_only_the_exact_local_route() {
        assert!(is_local_fixture(
            &Url::parse("https://tauri.localhost/site-probe.html").unwrap()
        ));
        assert!(!is_local_fixture(
            &Url::parse("https://tauri.localhost/other").unwrap()
        ));
        assert!(!is_local_fixture(
            &Url::parse("http://tauri.localhost/site-probe.html").unwrap()
        ));
        assert!(is_local_fixture(
            &Url::parse("https://tauri.localhost:443/site-probe.html").unwrap()
        ));
    }
    #[test]
    fn column_reordering_moves_identity_without_rebuilding_records() {
        let mut columns = vec![
            fixture_column("a"),
            fixture_column("b"),
            fixture_column("c"),
        ];
        reorder_columns(&mut columns, 0, 2).unwrap();
        assert_eq!(
            columns.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            vec!["b", "c", "a"]
        );
        assert_eq!(columns[2].view_label, "a");
        assert!(reorder_columns(&mut columns, 0, 9).is_err());
    }
}
