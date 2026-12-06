mod native_views;
mod rss;
mod workspace;

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::webview::{PageLoadEvent, ScrollBarStyle};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl, Window,
    window::WindowBuilder,
};
use url::Url;

const MAX_COLUMNS: usize = 4;
// D5 remains conditionally accepted; D6 must clear helper/security/lifecycle gates first.
const RSS_ORDINARY_USE_ENABLED: bool = false;
const SHELL_HEIGHT: f64 = 68.0;
const HIDDEN_SHELL_SIZE: f64 = 36.0;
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
    kind: String,
    refresh_minutes: Option<u16>,
    article_active: bool,
    #[serde(skip)]
    view_label: String,
    #[serde(skip)]
    article_view_label: String,
    #[serde(skip)]
    rss_generation: u64,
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
    toolbar_visible: bool,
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
    next_id: u64,
    next_view_id: u64,
    workspaces: Vec<workspace::Workspace>,
    active_workspace_id: String,
    theme: String,
    toolbar_visible: bool,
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
        toolbar_visible: state.toolbar_visible,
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

fn validate_rss_url(value: &str) -> Result<String, String> {
    if value.trim().is_empty() || value.trim().len() > 2048 {
        return Err("RSS/Atom feed URLs must contain 1–2048 characters.".into());
    }
    d5_rss::parse_https_uri(value.trim())
        .map(|uri| uri.to_string())
        .map_err(|_| "RSS/Atom columns require an HTTPS feed URL on a public destination.".into())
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
        "rss" => Ok(ColumnDefaults {
            url: "https://example.com/feed.xml",
            title: "RSS feed",
            profile_id: "generic",
        }),
        _ => Err("Choose Bluesky, Reddit, Website, or RSS/Atom.".into()),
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
        kind: "website".into(),
        refresh_minutes: None,
        article_active: false,
        view_label: format!("site-{}", char::from(b'a' + index as u8)),
        article_view_label: format!("article-site-{}", char::from(b'a' + index as u8)),
        rss_generation: 0,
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
                kind: column.kind.clone(),
                refresh_minutes: column.refresh_minutes,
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
            toolbar_visible: state.toolbar_visible,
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
                kind: item.kind.clone(),
                refresh_minutes: item.refresh_minutes,
                article_active: false,
                view_label: if index < 4 {
                    format!("workspace-view-{}", *next_view_id - 1)
                } else {
                    label
                },
                article_view_label: format!("article-workspace-view-{next_view_id}"),
                rss_generation: 0,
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
    let shell_height = if state.toolbar_visible {
        SHELL_HEIGHT
    } else {
        HIDDEN_SHELL_SIZE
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
            if column.kind == "rss" {
                native_views::set_visible(window, &column.article_view_label, false)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
            }
            continue;
        }
        let width = if focus_only || narrow {
            area_width
        } else {
            area_width * column.width / total_width
        };
        let active_label = if column.kind == "rss" && column.article_active {
            &column.article_view_label
        } else {
            &column.view_label
        };
        if column.kind == "rss" {
            native_views::set_visible(window, &column.view_label, !column.article_active)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            native_views::set_visible(window, &column.article_view_label, column.article_active)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
        }
        native_views::set_bounds(
            window,
            active_label,
            Rect {
                position: LogicalPosition::new(
                    if focus_only || narrow { 0.0 } else { x },
                    shell_height,
                )
                .into(),
                size: LogicalSize::new(width.max(1.0), area_height).into(),
            },
        )?;
        native_views::set_visible(window, active_label, true)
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
    let view_label = new_runtime_label(state);
    Column {
        id: new_stable_id("column", id_num),
        title,
        url,
        width,
        profile_id,
        kind: "website".into(),
        refresh_minutes: None,
        article_active: false,
        article_view_label: format!("article-{view_label}"),
        rss_generation: 0,
        view_label,
    }
}

fn new_rss_column_state(state: &mut LayoutState, url: String, title: String, width: f64) -> Column {
    let mut column = new_column_state(state, url, title, "generic".into(), width);
    column.kind = "rss".into();
    column.refresh_minutes = Some(30);
    column
}

fn create_column_view(
    window: &Window,
    column: &Column,
    root: &std::path::Path,
) -> tauri::Result<()> {
    if column.kind == "rss" {
        return native_views::create_rss_reader(
            window,
            &column.view_label,
            &column.id,
            column.rss_generation,
        );
    }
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

fn prepare_rss_generation(column: &mut Column, rss: &rss::RssRuntime) -> Result<(), String> {
    if column.kind == "rss" {
        column.rss_generation = rss.register(&column.id, &column.url)?;
    }
    Ok(())
}

fn deliver_rss_snapshot(
    window: &Window,
    column: &Column,
    runtime: &rss::RssRuntime,
    theme: &str,
) -> Result<(), String> {
    if column.kind != "rss" {
        return Ok(());
    }
    if !RSS_ORDINARY_USE_ENABLED {
        return Ok(());
    }
    let payload = runtime.payload(&column.id, column.rss_generation, false, theme)?;
    native_views::deliver_rss_payload(
        window,
        &column.view_label,
        &column.id,
        column.rss_generation,
        &payload,
    )
}

fn article_profile_id(id: &str) -> [u8; 16] {
    let mut a = 0xcbf29ce484222325u64;
    let mut b = 0x84222325cbf29ce4u64;
    for byte in id.bytes() {
        a = (a ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        b = (b ^ u64::from(byte.rotate_left(1))).wrapping_mul(0x100000001b3);
    }
    let mut result = [0u8; 16];
    result[..8].copy_from_slice(&a.to_le_bytes());
    result[8..].copy_from_slice(&b.to_le_bytes());
    result
}

fn rss_cache_root() -> Result<PathBuf, String> {
    if let Some(root) = std::env::args_os()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == "--phase-d-test-rss-cache-root")
        .map(|pair| PathBuf::from(pair[1].clone()))
    {
        fs::create_dir_all(&root).map_err(|error| error.to_string())?;
        return Ok(root);
    }
    let root = std::env::var_os("LOCALAPPDATA").ok_or("Windows LOCALAPPDATA is unavailable.")?;
    Ok(PathBuf::from(root)
        .join("PolydeckPlus")
        .join("cache")
        .join("rss"))
}

fn rss_article_root() -> Result<PathBuf, String> {
    let root = std::env::temp_dir()
        .join("PolydeckPlus")
        .join("rss-articles");
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    // Profiles are namespaced by this process and never overlap the persistent
    // website profiles. Cleanup is deferred until a later startup can safely
    // confirm that the old WebView2 profile lock has been released.
    let current = root.join(std::process::id().to_string());
    fs::create_dir_all(&current).map_err(|error| error.to_string())?;
    Ok(current)
}

fn refresh_feed_blocking(
    window: Window,
    state: Arc<Mutex<LayoutState>>,
    runtime: Arc<rss::RssRuntime>,
    id: String,
) -> Result<(), String> {
    let (url, generation, label, theme) = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let column = &state.columns[find_column(&state, &id)?];
        if column.kind != "rss" {
            return Err("Column is not an RSS/Atom reader.".into());
        }
        (
            column.url.clone(),
            column.rss_generation,
            column.view_label.clone(),
            state.theme.clone(),
        )
    };
    let mut payload = runtime.refresh(&id, &url)?;
    payload.generation = generation;
    payload.theme = theme;
    native_views::deliver_rss_payload(&window, &label, &id, generation, &payload)
}

#[tauri::command]
async fn refresh_feed(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
) -> Result<(), String> {
    if !RSS_ORDINARY_USE_ENABLED {
        return Err(
            "RSS/Atom remains unavailable until its D6 runtime security and lifecycle checks pass."
                .into(),
        );
    }
    let state = state.inner().clone();
    let runtime = runtime.inner().clone();
    tauri::async_runtime::spawn_blocking(move || refresh_feed_blocking(window, state, runtime, id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn refresh_active_feeds(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
) -> Result<(), String> {
    if !RSS_ORDINARY_USE_ENABLED {
        return Ok(());
    }
    let (due, layout, runtime) = {
        let state = state.inner().clone();
        let runtime = runtime.inner().clone();
        let ids = {
            let state_guard = state.lock().map_err(|_| "Layout state unavailable.")?;
            state_guard
                .columns
                .iter()
                .filter(|column| column.kind == "rss")
                .filter_map(|column| {
                    column
                        .refresh_minutes
                        .map(|minutes| (column.id.clone(), minutes))
                })
                .collect::<Vec<_>>()
        };
        let mut due = Vec::new();
        for (id, minutes) in ids {
            if runtime.due(&id, minutes)? {
                due.push(id);
            }
        }
        (due, state, runtime)
    };
    tauri::async_runtime::spawn_blocking(move || {
        for id in due {
            refresh_feed_blocking(
                window.clone(),
                Arc::clone(&layout),
                Arc::clone(&runtime),
                id,
            )?;
        }
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArticleRequest {
    column_id: String,
    entry_id: String,
    generation: u64,
}

#[tauri::command]
async fn open_article(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    request: ArticleRequest,
) -> Result<LayoutSnapshot, String> {
    if !RSS_ORDINARY_USE_ENABLED {
        return Err(
            "RSS/Atom article navigation remains unavailable pending D6 runtime validation.".into(),
        );
    }
    let (url, label, data_dir, needs_create) = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let index = find_column(&state, &request.column_id)?;
        let column = &state.columns[index];
        if column.kind != "rss" || column.rss_generation != request.generation {
            return Err("Stale RSS reader action was rejected.".into());
        }
        let url = runtime.article_url(&request.column_id, &request.entry_id)?;
        let url = Url::parse(&url).map_err(|_| "Unsafe article URL.")?;
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.host_str() == Some("tauri.localhost")
        {
            return Err("Unsafe article URL.".into());
        }
        let label = column.article_view_label.clone();
        let data_dir = rss_article_root()?.join(&request.column_id);
        let needs_create = window.get_webview(&label).is_none();
        (url, label, data_dir, needs_create)
    };
    if needs_create {
        fs::create_dir_all(&data_dir).map_err(|error| error.to_string())?;
        native_views::create_article(
            &window,
            &label,
            url,
            article_profile_id(&request.column_id),
            &data_dir,
        )
        .map_err(|error| error.to_string())?;
    } else {
        native_views::navigate(&window, &label, url)?;
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let index = find_column(&state, &request.column_id)?;
    if state.columns[index].rss_generation != request.generation {
        return Err("Stale RSS reader action was rejected.".into());
    }
    state.columns[index].article_active = true;
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn back_to_feed(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let index = find_column(&state, &id)?;
    if state.columns[index].kind != "rss" {
        return Err("Column is not an RSS/Atom reader.".into());
    }
    state.columns[index].article_active = false;
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn toggle_feed_refresh(
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    if !RSS_ORDINARY_USE_ENABLED {
        return Err(
            "RSS/Atom refresh scheduling remains unavailable pending D6 runtime validation.".into(),
        );
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let index = find_column(&state, &id)?;
    if state.columns[index].kind != "rss" {
        return Err("Column is not an RSS/Atom reader.".into());
    }
    state.columns[index].refresh_minutes = if state.columns[index].refresh_minutes.is_some() {
        None
    } else {
        Some(30)
    };
    persist_state(&mut state)?;
    Ok(snapshot(&state))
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

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct OptionsAction {
    action: String,
    value: Option<String>,
}

fn is_settings_document(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/settings-popup.html"
}

fn parse_settings_action(url: &Url) -> Option<OptionsAction> {
    if url.scheme() != "https"
        || url.host_str() != Some("tauri.localhost")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/settings-action"
    {
        return None;
    }
    let pairs: Vec<_> = url.query_pairs().collect();
    let action = pairs
        .iter()
        .find(|(key, _)| key == "action")
        .map(|(_, value)| value.to_string())?;
    let value = pairs
        .iter()
        .find(|(key, _)| key == "value")
        .map(|(_, value)| value.to_string());
    let valid = matches!(
        action.as_str(),
        "theme" | "hide-toolbar" | "show-toolbar" | "close"
    ) && (action != "theme"
        || matches!(
            value.as_deref(),
            Some("light") | Some("dark") | Some("system")
        ));
    valid.then_some(OptionsAction { action, value })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShellPopupAction {
    kind: String,
    action: String,
    id: Option<String>,
    value: Option<String>,
    column_kind: Option<String>,
    url: Option<String>,
    title: Option<String>,
    profile_id: Option<String>,
    return_focus_id: Option<String>,
}

fn is_shell_popup_document(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/shell-popup.html"
        && url.query().is_none()
}

fn parse_shell_popup_action(url: &Url) -> Option<ShellPopupAction> {
    if url.as_str().len() > 8192
        || url.scheme() != "https"
        || url.host_str() != Some("tauri.localhost")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/shell-popup-action"
    {
        return None;
    }
    let mut fields = std::collections::BTreeMap::new();
    for (key, value) in url.query_pairs() {
        if fields.insert(key.to_string(), value.to_string()).is_some() {
            return None;
        }
    }
    if fields.keys().any(|key| {
        !matches!(
            key.as_str(),
            "kind" | "action" | "id" | "value" | "columnKind" | "url" | "title" | "profileId"
        )
    }) {
        return None;
    }
    let kind = fields.remove("kind")?;
    let action = fields.remove("action")?;
    let id = fields.remove("id");
    let value = fields.remove("value");
    let column_kind = fields.remove("columnKind");
    let url_value = fields.remove("url");
    let title = fields.remove("title");
    let profile_id = fields.remove("profileId");
    let valid_id = |value: &str| {
        !value.is_empty()
            && value.len() <= 80
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    };
    let has_id = id.as_deref().is_some_and(valid_id);
    let valid = match (kind.as_str(), action.as_str()) {
        (
            "column-menu" | "workspace-select" | "column-select" | "workspace-manager"
            | "add-column" | "column-edit" | "shell-popup",
            "dismiss",
        ) => true,
        ("column-menu", "duplicate" | "focus" | "external" | "close-column") => has_id,
        ("column-menu", "rename" | "url") => {
            has_id && value.as_deref().is_some_and(|value| value.len() <= 2048)
        }
        ("column-menu", "profile") => {
            has_id
                && matches!(
                    profile_id.as_deref(),
                    Some("shared") | Some("isolated") | Some("generic")
                )
        }
        ("workspace-select" | "column-select", "select") => has_id,
        ("workspace-manager", "create") => value
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty() && value.len() <= 192),
        ("workspace-manager", "rename") => {
            has_id
                && value
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty() && value.len() <= 192)
        }
        ("workspace-manager", "duplicate" | "delete") => has_id,
        ("add-column", "add") => {
            matches!(
                column_kind.as_deref(),
                Some("bluesky" | "reddit" | "website")
            ) && url_value
                .as_deref()
                .is_some_and(|value| value.len() <= 2048)
                && title.as_deref().is_some_and(|value| value.len() <= 192)
                && matches!(
                    profile_id.as_deref(),
                    Some("shared") | Some("isolated") | Some("generic")
                )
        }
        ("column-edit", "rename" | "url") => {
            has_id && value.as_deref().is_some_and(|value| value.len() <= 2048)
        }
        _ => false,
    };
    valid.then_some(ShellPopupAction {
        kind,
        action,
        id,
        value,
        column_kind,
        url: url_value,
        title,
        profile_id,
        return_focus_id: None,
    })
}

fn popup_dimensions(
    kind: &str,
    item_count: usize,
    has_hint: bool,
    available_width: f64,
    available_height: f64,
) -> Result<(f64, f64), String> {
    let (width, height): (f64, f64) = match kind {
        "column-menu" => (280.0, 336.0 + if has_hint { 44.0 } else { 0.0 }),
        "workspace-select" | "column-select" => {
            (280.0, (58.0 + item_count as f64 * 38.0).clamp(92.0, 360.0))
        }
        "workspace-manager" => (320.0, 230.0),
        "add-column" => (340.0, 370.0),
        "column-edit" => (340.0, 218.0),
        _ => return Err("Unknown workspace popup.".into()),
    };
    Ok((width.min(available_width), height.min(available_height)))
}

fn watch_popup_initialization(
    app: AppHandle,
    popup: Window,
    settled: Arc<std::sync::atomic::AtomicBool>,
    message: &'static str,
) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        if settled.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let timeout_app = app.clone();
        let timeout_popup = popup.clone();
        let _ = app.run_on_main_thread(move || {
            if settled.swap(true, std::sync::atomic::Ordering::AcqRel) {
                return;
            }
            let _ = timeout_popup.close();
            let _ = timeout_app.emit_to(
                tauri::EventTarget::webview("shell"),
                "shell-popup-error",
                message,
            );
        });
    });
}

#[tauri::command]
fn open_shell_popup(
    app: AppHandle,
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    kind: String,
    id: Option<String>,
    mode: Option<String>,
    anchor_x: f64,
    anchor_top: f64,
    anchor_bottom: f64,
    align_right: bool,
    return_focus_id: String,
) -> Result<(), String> {
    if ![anchor_x, anchor_top, anchor_bottom]
        .iter()
        .all(|value| value.is_finite())
        || anchor_x < 0.0
        || anchor_top < 0.0
        || anchor_bottom < anchor_top
        || return_focus_id.len() > 96
    {
        return Err("Invalid popup anchor.".into());
    }
    let (theme, mut data) = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let mut data = serde_json::Map::new();
        data.insert("kind".into(), serde_json::Value::String(kind.clone()));
        match kind.as_str() {
            "column-menu" | "column-edit" => {
                let id = id.as_deref().ok_or("Column selection is missing.")?;
                let column = &state.columns[find_column(&state, id)?];
                data.insert("id".into(), column.id.clone().into());
                data.insert("title".into(), column.title.clone().into());
                data.insert("url".into(), column.url.clone().into());
                data.insert("profileId".into(), column.profile_id.clone().into());
                data.insert("mode".into(), mode.clone().unwrap_or_default().into());
                data.insert("columnCount".into(), state.columns.len().into());
                data.insert(
                    "profileChoices".into(),
                    serde_json::json!([
                        {"id":"shared","name":"Bluesky session (shared)"},
                        {"id":"isolated","name":"Reddit session (shared)"},
                        {"id":"generic","name":"Generic session"}
                    ]),
                );
                data.insert(
                    "focused".into(),
                    (state.focused_id.as_deref() == Some(id)).into(),
                );
                let client_width = window
                    .inner_size()
                    .map_err(|error| error.to_string())?
                    .to_logical::<f64>(window.scale_factor().map_err(|error| error.to_string())?)
                    .width;
                let effective_width =
                    if client_width < NARROW_WIDTH || state.focused_id.as_deref() == Some(id) {
                        client_width
                    } else {
                        client_width * column.width
                    };
                let host = Url::parse(&column.url)
                    .ok()
                    .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
                    .unwrap_or_default();
                data.insert(
                    "redditWidthHint".into(),
                    ((host == "reddit.com" || host.ends_with(".reddit.com"))
                        && effective_width < 520.0)
                        .into(),
                );
            }
            "workspace-select" | "column-select" => {
                let choices = if kind == "column-select" {
                    state
                        .columns
                        .iter()
                        .map(|item| serde_json::json!({"id": item.id, "name": item.title}))
                        .collect::<Vec<_>>()
                } else {
                    state
                        .workspaces
                        .iter()
                        .map(|item| serde_json::json!({"id": item.id, "name": item.name}))
                        .collect::<Vec<_>>()
                };
                let selected = if kind == "column-select" {
                    state.focused_id.as_deref().unwrap_or(&state.selected_id)
                } else {
                    &state.active_workspace_id
                };
                data.insert("selectedId".into(), selected.into());
                data.insert("items".into(), serde_json::Value::Array(choices));
            }
            "workspace-manager" => {
                let workspace = state
                    .workspaces
                    .iter()
                    .find(|workspace| workspace.id == state.active_workspace_id)
                    .ok_or("Active workspace is unavailable.")?;
                data.insert("id".into(), workspace.id.clone().into());
                data.insert("name".into(), workspace.name.clone().into());
                data.insert("canDelete".into(), (state.workspaces.len() > 1).into());
                data.insert(
                    "canCreate".into(),
                    (state.workspaces.len() < workspace::MAX_WORKSPACES).into(),
                );
            }
            "add-column" => {
                let defaults = column_defaults_for("bluesky")?;
                let presets = ["bluesky", "reddit", "website"]
                    .into_iter()
                    .filter_map(|key| {
                        column_defaults_for(key).ok().map(|defaults| {
                            (
                                key.to_owned(),
                                serde_json::json!({
                                    "url": defaults.url,
                                    "title": defaults.title,
                                    "profileId": defaults.profile_id
                                }),
                            )
                        })
                    })
                    .collect::<serde_json::Map<_, _>>();
                data.insert("presets".into(), serde_json::Value::Object(presets));
                data.insert("url".into(), defaults.url.into());
                data.insert("title".into(), defaults.title.into());
                data.insert("profileId".into(), defaults.profile_id.into());
                data.insert(
                    "profileChoices".into(),
                    serde_json::json!([
                        {"id":"shared","name":"Bluesky session (shared)"},
                        {"id":"isolated","name":"Reddit session (shared)"},
                        {"id":"generic","name":"Generic session"}
                    ]),
                );
            }
            _ => return Err("Unknown workspace popup.".into()),
        }
        (state.theme.clone(), serde_json::Value::Object(data))
    };
    data["theme"] = serde_json::Value::String(theme);
    let item_count = data
        .get("items")
        .and_then(serde_json::Value::as_array)
        .map_or(0, Vec::len);
    let has_hint = data
        .get("redditWidthHint")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let origin = window.inner_position().map_err(|error| error.to_string())?;
    let monitor = window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Could not identify the window's monitor.".to_owned())?;
    let area = monitor.work_area();
    let available_width = area.size.width as f64 / scale;
    let available_height = area.size.height as f64 / scale;
    let (width, height) = popup_dimensions(
        &kind,
        item_count,
        has_hint,
        available_width,
        available_height,
    )?;
    let physical_width = (width * scale).round() as i32;
    let physical_height = (height * scale).round() as i32;
    let left = area.position.x;
    let top = area.position.y;
    let right = area.position.x + area.size.width as i32;
    let bottom = area.position.y + area.size.height as i32;
    let anchor_x_physical = origin.x + (anchor_x * scale).round() as i32;
    let anchor_top_physical = origin.y + (anchor_top * scale).round() as i32;
    let anchor_bottom_physical = origin.y + (anchor_bottom * scale).round() as i32;
    let target_x = if align_right {
        anchor_x_physical - physical_width
    } else {
        anchor_x_physical
    };
    let below_y = anchor_bottom_physical;
    let above_y = anchor_top_physical - physical_height;
    let target_y = if below_y + physical_height <= bottom {
        below_y
    } else if above_y >= top {
        above_y
    } else {
        below_y
    };
    let x = target_x.clamp(left, (right - physical_width).max(left)) as f64 / scale;
    let y = target_y.clamp(top, (bottom - physical_height).max(top)) as f64 / scale;
    let id_number = OPTIONS_POPUP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let label = format!("shell-popup-{id_number}");
    let document = "https://tauri.localhost/shell-popup.html";
    let initializer = format!(
        "if(location.href==={})window.__POLYDECK_POPUP_DATA__={};",
        serde_json::to_string(document).map_err(|error| error.to_string())?,
        serde_json::to_string(&data).map_err(|error| error.to_string())?
    );
    let action_app = app.clone();
    let action_parent = window.clone();
    let action_label = label.clone();
    let focus_id_for_navigation = return_focus_id.clone();
    let popup = WindowBuilder::new(&app, &label)
        .title("Polydeck+")
        .parent(&window)
        .map_err(|error| error.to_string())?
        .decorations(false)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .inner_size(width, height)
        .position(x, y)
        .build()
        .map_err(|error| error.to_string())?;
    let action_app_for_route = action_app.clone();
    let return_focus = return_focus_id.clone();
    let popup_for_load = popup.clone();
    let app_for_load = app.clone();
    let popup_load_settled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let settled_on_load = Arc::clone(&popup_load_settled);
    let settled_on_route = Arc::clone(&popup_load_settled);
    let builder = tauri::webview::WebviewBuilder::new(
        format!("shell-popup-view-{id_number}"),
        WebviewUrl::App("shell-popup.html".into()),
    )
    .use_https_scheme(true)
    .scroll_bar_style(ScrollBarStyle::FluentOverlay)
    .initialization_script(initializer)
    .devtools(false)
    .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
    .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
    .on_page_load(move |view, payload| {
        if payload.event() != PageLoadEvent::Finished || !is_shell_popup_document(payload.url()) {
            return;
        }
        let settled_on_callback = Arc::clone(&settled_on_load);
        let popup_on_load = popup_for_load.clone();
        let app_on_load = app_for_load.clone();
        let view_for_callback = view.clone();
        let popup_for_error = popup_for_load.clone();
        let app_for_error = app_for_load.clone();
        let view_for_error = view.clone();
        let eval_result = view.eval_with_callback(
            "window.__POLYDECK_POPUP_READY__ === true",
            move |result| {
                settled_on_callback.store(true, std::sync::atomic::Ordering::Release);
                let initialized = result.trim() == "true";
                if !initialized {
                    let _ = view_for_callback.eval(
                        "(()=>{const f=document.querySelector('#popup-fallback');const c=document.querySelector('#menu-content');if(f){f.hidden=false;f.textContent='The menu could not initialize. Close this window and try again.';}if(c)c.hidden=true;})()",
                    );
                    let _ = app_on_load.emit_to(
                        tauri::EventTarget::webview("shell"),
                        "shell-popup-error",
                        "The menu did not initialize correctly.",
                    );
                }
                if popup_on_load.show().is_err() {
                    let _ = app_on_load.emit_to(
                        tauri::EventTarget::webview("shell"),
                        "shell-popup-error",
                        "The menu window could not be displayed.",
                    );
                    let _ = popup_on_load.close();
                    return;
                }
                let _ = popup_on_load.set_focus();
            },
        );
        if eval_result.is_err() {
            settled_on_load.store(true, std::sync::atomic::Ordering::Release);
            let _ = view_for_error.eval(
                "(()=>{const f=document.querySelector('#popup-fallback');const c=document.querySelector('#menu-content');if(f){f.hidden=false;f.textContent='The menu could not initialize. Close this window and try again.';}if(c)c.hidden=true;})()",
            );
            if popup_for_error.show().is_err() {
                let _ = app_for_error.emit_to(
                    tauri::EventTarget::webview("shell"),
                    "shell-popup-error",
                    "The menu window could not be displayed.",
                );
                let _ = popup_for_error.close();
            } else {
                let _ = popup_for_error.set_focus();
            }
        }
    })
    .on_navigation(move |url| {
        if is_shell_popup_document(&url) {
            return true;
        }
        if let Some(mut action) = parse_shell_popup_action(&url) {
            settled_on_route.store(true, std::sync::atomic::Ordering::Release);
            let is_close = action.action == "dismiss";
            action.return_focus_id = Some(focus_id_for_navigation.clone());
            let _ = action_app_for_route.emit_to(
                tauri::EventTarget::webview("shell"),
                "shell-popup-action",
                action,
            );
            let _ = action_app_for_route.emit_to(
                tauri::EventTarget::webview("shell"),
                "shell-popup-closed",
                &focus_id_for_navigation,
            );
            if let Some(popup) = action_app_for_route.get_window(&action_label) {
                let _ = popup.close();
            }
            if is_close {
                let _ = action_parent.set_focus();
            }
        }
        false
    });
    if let Err(error) = popup.add_child(
        builder,
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(width, height),
    ) {
        let _ = popup.close();
        return Err(error.to_string());
    }
    let settled_on_blur = Arc::clone(&popup_load_settled);
    let popup_on_blur = popup.clone();
    let focus_app = app.clone();
    popup.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Focused(false)) {
            settled_on_blur.store(true, std::sync::atomic::Ordering::Release);
            let _ = popup_on_blur.close();
            let _ = focus_app.emit_to(
                tauri::EventTarget::webview("shell"),
                "shell-popup-closed",
                &return_focus,
            );
        }
    });
    watch_popup_initialization(
        app,
        popup.clone(),
        popup_load_settled,
        "The menu did not finish loading and was closed.",
    );
    Ok(())
}

static OPTIONS_POPUP_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[tauri::command]
fn open_settings_popup(
    app: AppHandle,
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    anchor_x: f64,
    anchor_top: f64,
    anchor_bottom: f64,
    return_focus_id: String,
) -> Result<(), String> {
    if !anchor_x.is_finite()
        || !anchor_top.is_finite()
        || !anchor_bottom.is_finite()
        || anchor_x < 0.0
        || anchor_top < 0.0
        || anchor_bottom < anchor_top
        || return_focus_id.len() > 96
    {
        return Err("Invalid settings anchor.".into());
    }
    let (theme, toolbar_visible) = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        (state.theme.clone(), state.toolbar_visible)
    };
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let origin = window.inner_position().map_err(|error| error.to_string())?;
    let monitor = window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Could not identify the window's monitor.".to_owned())?;
    let area = monitor.work_area();
    let width = 280.0;
    let height = 188.0;
    let physical_width = (width * scale).round() as i32;
    let physical_height = (height * scale).round() as i32;
    let target_x = origin.x + (anchor_x * scale).round() as i32 - physical_width;
    let anchor_top = origin.y + (anchor_top * scale).round() as i32;
    let anchor_bottom = origin.y + (anchor_bottom * scale).round() as i32;
    let min_x = area.position.x;
    let min_y = area.position.y;
    let max_x = (area.position.x + area.size.width as i32 - physical_width).max(min_x);
    let bottom = area.position.y + area.size.height as i32;
    let max_y = (bottom - physical_height).max(min_y);
    let target_y = if anchor_bottom + physical_height <= bottom {
        anchor_bottom
    } else if anchor_top - physical_height >= min_y {
        anchor_top - physical_height
    } else {
        anchor_bottom
    };
    let x = target_x.clamp(min_x, max_x) as f64 / scale;
    let y = target_y.clamp(min_y, max_y) as f64 / scale;
    let id = OPTIONS_POPUP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let label = format!("settings-popup-{id}");
    let popup = WindowBuilder::new(&app, &label)
        .title("Polydeck+ Settings")
        .parent(&window)
        .map_err(|error| error.to_string())?
        .decorations(false)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .inner_size(width, height)
        .position(x, y)
        .build()
        .map_err(|error| error.to_string())?;

    let action_app = app.clone();
    let action_label = label.clone();
    let action_parent = window.clone();
    let focus_id_for_navigation = return_focus_id.clone();
    let focus_id_for_blur = return_focus_id;
    let popup_for_load = popup.clone();
    let app_for_load = app.clone();
    let popup_load_settled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let settled_on_load = Arc::clone(&popup_load_settled);
    let settled_on_route = Arc::clone(&popup_load_settled);
    let builder = tauri::webview::WebviewBuilder::new(
        format!("settings-popup-view-{id}"),
        WebviewUrl::App(
            format!("settings-popup.html?theme={theme}&toolbar={toolbar_visible}").into(),
        ),
    )
    .use_https_scheme(true)
    .scroll_bar_style(ScrollBarStyle::FluentOverlay)
    .devtools(false)
    .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
    .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
    .on_page_load(move |view, payload| {
        if payload.event() != PageLoadEvent::Finished || !is_settings_document(payload.url()) {
            return;
        }
        let settled_on_callback = Arc::clone(&settled_on_load);
        let popup_on_load = popup_for_load.clone();
        let app_on_load = app_for_load.clone();
        let view_for_callback = view.clone();
        let popup_for_error = popup_for_load.clone();
        let app_for_error = app_for_load.clone();
        let view_for_error = view.clone();
        let eval_result = view.eval_with_callback(
            "window.__POLYDECK_SETTINGS_READY__ === true",
            move |result| {
                settled_on_callback.store(true, std::sync::atomic::Ordering::Release);
                if result.trim() != "true" {
                    let _ = view_for_callback.eval(
                        "(()=>{const f=document.querySelector('#settings-fallback');const c=document.querySelector('#settings-content');if(f){f.hidden=false;f.textContent='Settings could not initialize. Close this window and try again.';}if(c)c.hidden=true;})()",
                    );
                    let _ = app_on_load.emit_to(
                        tauri::EventTarget::webview("shell"),
                        "shell-popup-error",
                        "Settings did not initialize correctly.",
                    );
                }
                if popup_on_load.show().is_err() {
                    let _ = app_on_load.emit_to(
                        tauri::EventTarget::webview("shell"),
                        "shell-popup-error",
                        "The settings window could not be displayed.",
                    );
                    let _ = popup_on_load.close();
                    return;
                }
                let _ = popup_on_load.set_focus();
            },
        );
        if eval_result.is_err() {
            settled_on_load.store(true, std::sync::atomic::Ordering::Release);
            let _ = view_for_error.eval(
                "(()=>{const f=document.querySelector('#settings-fallback');const c=document.querySelector('#settings-content');if(f){f.hidden=false;f.textContent='Settings could not initialize. Close this window and try again.';}if(c)c.hidden=true;})()",
            );
            if popup_for_error.show().is_err() {
                let _ = app_for_error.emit_to(
                    tauri::EventTarget::webview("shell"),
                    "shell-popup-error",
                    "The settings window could not be displayed.",
                );
                let _ = popup_for_error.close();
            } else {
                let _ = popup_for_error.set_focus();
            }
        }
    })
    .on_navigation(move |url| {
        if is_settings_document(&url) {
            return true;
        }
        if let Some(action) = parse_settings_action(&url) {
            settled_on_route.store(true, std::sync::atomic::Ordering::Release);
            let is_close = action.action == "close";
            let _ = action_app.emit_to(
                tauri::EventTarget::webview("shell"),
                "options-action",
                serde_json::json!({
                    "action": action.action,
                    "value": action.value,
                    "returnFocusId": focus_id_for_navigation.clone()
                }),
            );
            if is_close {
                let _ = action_parent.set_focus();
            }
        }
        if let Some(popup) = action_app.get_window(&action_label) {
            let _ = popup.close();
        }
        false
    });
    if let Err(error) = popup.add_child(
        builder,
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(width, height),
    ) {
        let _ = popup.close();
        return Err(error.to_string());
    }
    let settled_on_blur = Arc::clone(&popup_load_settled);
    let close_on_blur = popup.clone();
    let focus_app = app.clone();
    popup.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Focused(false)) {
            settled_on_blur.store(true, std::sync::atomic::Ordering::Release);
            let _ = close_on_blur.close();
            let _ = focus_app.emit_to(
                tauri::EventTarget::webview("shell"),
                "shell-popup-closed",
                &focus_id_for_blur,
            );
        }
    });
    watch_popup_initialization(
        app,
        popup.clone(),
        popup_load_settled,
        "Settings did not finish loading and were closed.",
    );
    Ok(())
}

#[tauri::command]
fn set_toolbar_visibility(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    visible: bool,
) -> Result<LayoutSnapshot, String> {
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    state.toolbar_visible = visible;
    persist_state(&mut state)?;
    apply_layout(&window, &state).map_err(|error| error.to_string())?;
    Ok(snapshot(&state))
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
    let active_view = if column.kind == "rss" && column.article_active {
        &column.article_view_label
    } else {
        &column.view_label
    };
    native_views::focus(&window, active_view)?;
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
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    kind: String,
    url: String,
    title: String,
    profile_id: String,
) -> Result<LayoutSnapshot, String> {
    if kind == "rss" {
        return Err("RSS/Atom columns are temporarily unavailable pending essential D6 runtime security and lifecycle checks.".into());
    }
    let is_rss = kind == "rss";
    if !matches!(kind.as_str(), "website" | "rss") {
        return Err("Choose Website or RSS/Atom.".into());
    }
    let url = if is_rss {
        validate_rss_url(&url)?
    } else {
        validate_url(&url)?.to_string()
    };
    let title = validate_column_title(&title)?;
    if is_rss {
        if profile_id != "generic" {
            return Err(
                "RSS columns use the local reader and do not assign a website profile.".into(),
            );
        }
    } else {
        validate_column_profile(&profile_id)?;
    }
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
        let mut column = if is_rss {
            new_rss_column_state(&mut state, url, title, new_width)
        } else {
            new_column_state(&mut state, url, title, profile_id, new_width)
        };
        prepare_rss_generation(&mut column, rss_runtime.inner())?;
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
    let theme = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?
        .theme
        .clone();
    if let Err(error) = deliver_rss_snapshot(&window, &new_column, rss_runtime.inner(), &theme) {
        let _ = native_views::close(&window, &new_column.view_label);
        let mut state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        for (id, width) in previous_widths {
            if let Some(column) = state.columns.iter_mut().find(|column| column.id == id) {
                column.width = width;
            }
        }
        return Err(error);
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
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let root = profile_root()?;
    let duplicate = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        if state.columns.len() >= MAX_COLUMNS {
            return Err("The PoC supports at most four columns.".into());
        }
        let source = state.columns[find_column(&state, &id)?].clone();
        if source.kind == "rss" && !RSS_ORDINARY_USE_ENABLED {
            return Err(
                "RSS/Atom duplication remains unavailable pending D6 runtime validation.".into(),
            );
        }
        let url = if source.kind == "rss" {
            source.url.clone()
        } else {
            native_views::current_url(&window, &source.view_label)
                .map(|url| url.to_string())
                .unwrap_or(source.url.clone())
        };
        let old_count = state.columns.len();
        let width = 1.0 / (old_count + 1) as f64;
        for column in &mut state.columns {
            column.width *= old_count as f64 / (old_count + 1) as f64;
        }
        let mut duplicate = if source.kind == "rss" {
            new_rss_column_state(&mut state, url, format!("Copy of {}", source.title), width)
        } else {
            new_column_state(
                &mut state,
                url,
                format!("Copy of {}", source.title),
                source.profile_id,
                width,
            )
        };
        if source.kind == "rss" {
            rss_runtime.copy_cache(&source.id, &duplicate.id, &source.url)?;
            prepare_rss_generation(&mut duplicate, rss_runtime.inner())?;
        }
        duplicate
    };
    create_column_view(&window, &duplicate, &root).map_err(|error| error.to_string())?;
    let theme = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?
        .theme
        .clone();
    deliver_rss_snapshot(&window, &duplicate, rss_runtime.inner(), &theme)?;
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
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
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
    if column.kind == "rss" {
        let _ = native_views::close(&window, &column.article_view_label);
        rss_runtime.forget(&column.id);
    }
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
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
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
        column.article_view_label = format!("article-{}", column.view_label);
        prepare_rss_generation(&mut column, rss_runtime.inner())?;
        column
    };
    if let Err(error) = create_column_view(&window, &column, &root) {
        let mut state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        state.closed_columns.push(column);
        return Err(error.to_string());
    }
    let theme = state
        .lock()
        .map_err(|_| "Layout state unavailable.".to_owned())?
        .theme
        .clone();
    if let Err(error) = deliver_rss_snapshot(&window, &column, rss_runtime.inner(), &theme) {
        let _ = native_views::close(&window, &column.view_label);
        let mut state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        state.closed_columns.push(column);
        return Err(error);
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
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
    url: String,
) -> Result<LayoutSnapshot, String> {
    let (kind, label) = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        let column = &state.columns[find_column(&state, &id)?];
        (column.kind.clone(), column.view_label.clone())
    };
    let url = if kind == "rss" {
        validate_rss_url(&url)?
    } else {
        validate_url(&url)?.to_string()
    };
    let url = Url::parse(&url).map_err(|_| "Invalid URL.")?;
    if kind == "rss" {
        rss_runtime.reset_feed(&id, url.as_str())?;
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let index = find_column(&state, &id)?;
        state.columns[index].url = url.to_string();
        persist_state(&mut state)?;
        return Ok(snapshot(&state));
    }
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
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
    action: String,
) -> Result<(), String> {
    let (label, kind) = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        let column = &state.columns[find_column(&state, &id)?];
        (column.view_label.clone(), column.kind.clone())
    };
    if kind == "rss" {
        if action == "reload" {
            return refresh_feed_blocking(
                window,
                state.inner().clone(),
                rss_runtime.inner().clone(),
                id,
            );
        }
        return Err("RSS columns have no website navigation history.".into());
    }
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
    let (label, kind, stored_url) = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        let column = &state.columns[find_column(&state, &id)?];
        (
            column.view_label.clone(),
            column.kind.clone(),
            column.url.clone(),
        )
    };
    let url = if kind == "rss" {
        stored_url
    } else {
        native_views::current_url(&window, &label)?.to_string()
    };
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
        if state.columns[index].kind == "rss" {
            return Err("RSS readers do not use website profiles.".into());
        }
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
    rss_runtime: &rss::RssRuntime,
) -> Result<LayoutSnapshot, String> {
    let (target, old, theme) = {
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
        (columns, old, state.theme.clone())
    };
    let mut target = target;
    for column in &mut target {
        prepare_rss_generation(column, rss_runtime)?;
    }
    let mut created: Vec<(String, String, bool)> = Vec::new();
    for column in &target {
        if let Err(error) = create_column_view(window, column, root) {
            for (reader, article, has_article) in &created {
                let _ = native_views::close(window, reader);
                if *has_article {
                    let _ = native_views::close(window, article);
                }
            }
            return Err(error.to_string());
        }
        if let Err(error) = deliver_rss_snapshot(window, column, rss_runtime, &theme) {
            let _ = native_views::close(window, &column.view_label);
            for (reader, article, has_article) in &created {
                let _ = native_views::close(window, reader);
                if *has_article {
                    let _ = native_views::close(window, article);
                }
            }
            return Err(error);
        }
        created.push((
            column.view_label.clone(),
            column.article_view_label.clone(),
            false,
        ));
    }
    for column in &old {
        if let Err(error) = native_views::close(window, &column.view_label) {
            for (reader, article, has_article) in &created {
                let _ = native_views::close(window, reader);
                if *has_article {
                    let _ = native_views::close(window, article);
                }
            }
            return Err(error);
        }
        if column.kind == "rss" {
            let _ = native_views::close(window, &column.article_view_label);
        }
        rss_runtime.forget(&column.id);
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
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    theme: String,
) -> Result<LayoutSnapshot, String> {
    if !matches!(theme.as_str(), "light" | "dark" | "system") {
        return Err("Invalid theme preference.".into());
    }
    let (result, readers) = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        state.theme = theme;
        state.theme_migration_pending = false;
        persist_state(&mut state)?;
        let readers = state
            .columns
            .iter()
            .filter(|column| column.kind == "rss")
            .map(|column| (column.id.clone(), column.rss_generation))
            .collect::<Vec<_>>();
        (snapshot(&state), readers)
    };
    for (id, generation) in readers {
        if let Ok(payload) = rss_runtime.payload(&id, generation, false, &result.theme) {
            let label = {
                let state = state.lock().map_err(|_| "Layout state unavailable.")?;
                state.columns[find_column(&state, &id)?].view_label.clone()
            };
            let _ = native_views::deliver_rss_payload(&window, &label, &id, generation, &payload);
        }
    }
    Ok(result)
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
            kind: selected.kind,
            refresh_minutes: selected.refresh_minutes,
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
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let root = profile_root()?;
    switch_workspace_views(&window, state.inner(), &id, &root, rss_runtime.inner())
}

#[tauri::command]
async fn delete_workspace(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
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
    switch_workspace_views(&window, state.inner(), &next, &root, rss_runtime.inner())?;
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    state.workspaces.retain(|workspace| workspace.id != id);
    persist_state(&mut state)?;
    Ok(snapshot(&state))
}

fn shutdown_trace(event: &str) {
    let args = std::env::args_os().collect::<Vec<_>>();
    let path = args
        .windows(2)
        .find(|pair| pair[0] == "--phase-d-test-diagnostics-root")
        .map(|pair| PathBuf::from(pair[1].clone()))
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|local| {
                PathBuf::from(local)
                    .join("PolydeckPlus")
                    .join("phase-c")
                    .join("diagnostics")
            })
        });
    let Some(path) = path else {
        return;
    };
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

fn test_stage_trace(stage: &str) {
    let has_disposable_diagnostics = std::env::args_os()
        .collect::<Vec<_>>()
        .windows(2)
        .any(|pair| pair[0] == "--phase-d-test-diagnostics-root");
    if has_disposable_diagnostics {
        shutdown_trace(&format!("setup-stage {stage}"));
    }
}

#[cfg(windows)]
fn run_dns_helper() -> bool {
    use std::io::BufRead;
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() != 4 || args[1] != "--resolve" {
        return false;
    }
    let mut token = String::new();
    if std::io::stdin().lock().read_line(&mut token).is_err() || token != "GO\n" {
        std::process::exit(2);
    }
    let port = match args[3].parse::<u16>() {
        Ok(port) => port,
        Err(_) => std::process::exit(2),
    };
    match d5_rss::resolve_dns_locally(&args[2], port, std::time::Duration::from_secs(30)) {
        Ok(addresses) if !addresses.is_empty() && addresses.len() <= d5_rss::MAX_DNS_ANSWERS => {
            for address in addresses {
                println!("{}", address.ip());
            }
            std::process::exit(0);
        }
        Ok(_) => {
            eprintln!("empty or excessive address result");
            std::process::exit(1);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn run_dns_helper() -> bool {
    false
}

fn main() {
    if run_dns_helper() {
        return;
    }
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
    let mut toolbar_visible = true;
    let mut theme_migration_pending = true;
    let mut columns = default_columns;
    let mut selected_id = "column-1".to_owned();
    let mut recovery_notice = None;
    match workspace::load(&config_path) {
        Ok(config) => {
            theme = config.theme;
            toolbar_visible = config.toolbar_visible;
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
        next_id: 100,
        next_view_id: initial_count as u64 + 1,
        workspaces,
        active_workspace_id,
        theme,
        toolbar_visible,
        theme_migration_pending,
        config_path,
        recovery_notice,
    }));
    let rss_runtime = Arc::new(rss::RssRuntime::new(
        rss_cache_root().expect("RSS cache path"),
    ));
    {
        let mut layout = state.lock().expect("workspace state");
        for column in &mut layout.columns {
            prepare_rss_generation(column, &rss_runtime).expect("RSS reader initialization");
        }
    }
    shutdown_trace("startup");

    tauri::Builder::default()
        .manage(state.clone())
        .manage(rss_runtime.clone())
        .invoke_handler(tauri::generate_handler![
            shell_probe,
            get_layout,
            open_settings_popup,
            open_shell_popup,
            set_toolbar_visibility,
            select_column,
            get_column_defaults,
            refresh_feed,
            refresh_active_feeds,
            open_article,
            back_to_feed,
            toggle_feed_refresh,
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
            test_stage_trace("begin");
            test_stage_trace("window-create-begin");
            let window = WindowBuilder::new(app, "workspace")
                .title("Polydeck+")
                .icon(tauri::image::Image::new(
                    include_bytes!("../icons/icon_32.rgba"),
                    32,
                    32,
                ))?
                .inner_size(window_width, 740.0)
                .center()
                .build()
                .map_err(|error| {
                    test_stage_trace("window-create-error");
                    error
                })?;
            test_stage_trace("window-created");
            let root = profile_root().map_err(|error| {
                test_stage_trace("profile-root-error");
                std::io::Error::other(error)
            })?;
            test_stage_trace("profile-root-ready");
            native_views::create_shell(&window, window_width, SHELL_HEIGHT).map_err(|error| {
                test_stage_trace("shell-create-error");
                error
            })?;
            test_stage_trace("shell-created");
            let columns = state
                .lock()
                .map_err(|_| std::io::Error::other("layout state unavailable"))?
                .columns
                .clone();
            let theme = state
                .lock()
                .map_err(|_| std::io::Error::other("layout state unavailable"))?
                .theme
                .clone();
            for (index, column) in columns.iter().enumerate() {
                create_column_view(&window, column, &root)?;
                test_stage_trace(&format!("column-view-created index={index}"));
                if column.kind == "rss" {
                    deliver_rss_snapshot(&window, column, &rss_runtime, &theme)
                        .map_err(std::io::Error::other)?;
                }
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
            test_stage_trace("complete");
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
            kind: "website".into(),
            refresh_minutes: None,
            article_active: false,
            view_label: id.into(),
            article_view_label: format!("article-{id}"),
            rss_generation: 0,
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
    fn settings_popup_accepts_only_its_bundled_route_and_allowlisted_actions() {
        assert!(is_settings_document(
            &Url::parse("https://tauri.localhost/settings-popup.html?theme=dark").unwrap()
        ));
        assert!(!is_settings_document(
            &Url::parse("https://example.com/settings-popup.html").unwrap()
        ));
        assert_eq!(
            parse_settings_action(
                &Url::parse("https://tauri.localhost/settings-action?action=theme&value=dark")
                    .unwrap()
            )
            .map(|action| action.value),
            Some(Some("dark".into()))
        );
        assert!(
            parse_settings_action(
                &Url::parse("https://tauri.localhost/settings-action?action=theme&value=blue")
                    .unwrap()
            )
            .is_none()
        );
        assert!(
            parse_settings_action(
                &Url::parse(
                    "https://tauri.localhost/settings-action?action=open-url&value=file%3A%2F%2F%2F"
                )
                .unwrap()
            )
            .is_none()
        );
        assert!(
            parse_settings_action(
                &Url::parse("http://tauri.localhost/settings-action?action=hide-toolbar").unwrap()
            )
            .is_none()
        );
    }

    #[test]
    fn shell_popup_accepts_only_its_exact_document_and_allowlisted_routes() {
        assert!(is_shell_popup_document(
            &Url::parse("https://tauri.localhost/shell-popup.html").unwrap()
        ));
        assert!(!is_shell_popup_document(
            &Url::parse("https://tauri.localhost/shell-popup.html?redirect=https://evil.test")
                .unwrap()
        ));
        assert!(!is_shell_popup_document(
            &Url::parse("https://example.com/shell-popup.html").unwrap()
        ));

        let close = parse_shell_popup_action(
            &Url::parse(
                "https://tauri.localhost/shell-popup-action?kind=add-column&action=dismiss",
            )
            .unwrap(),
        );
        assert_eq!(close.map(|action| action.action), Some("dismiss".into()));
        assert!(
            parse_shell_popup_action(
                &Url::parse(
                    "https://tauri.localhost/shell-popup-action?kind=shell-popup&action=dismiss"
                )
                .unwrap()
            )
            .is_some()
        );
        assert!(
            parse_shell_popup_action(
                &Url::parse(
                    "https://tauri.localhost/shell-popup-action?kind=unknown&action=dismiss"
                )
                .unwrap()
            )
            .is_none()
        );
        assert!(parse_shell_popup_action(
            &Url::parse(
                "https://tauri.localhost/shell-popup-action?kind=column-menu&action=profile&id=c-1&profileId=admin"
            )
            .unwrap()
        )
        .is_none());
        assert!(parse_shell_popup_action(
            &Url::parse(
                "https://tauri.localhost/shell-popup-action?kind=column-menu&action=close-column&id=c-1"
            )
            .unwrap()
        )
        .is_some());
        assert!(parse_shell_popup_action(
            &Url::parse(
                "https://tauri.localhost/shell-popup-action?kind=column-menu&action=external&id=c-1&unexpected=1"
            )
            .unwrap()
        )
        .is_none());
        assert!(parse_shell_popup_action(
            &Url::parse(
                "http://tauri.localhost/shell-popup-action?kind=column-menu&action=external&id=c-1"
            )
            .unwrap()
        )
        .is_none());
    }

    #[test]
    fn popup_dimensions_follow_content_and_fit_the_available_monitor() {
        assert_eq!(
            popup_dimensions("workspace-select", 1, false, 1200.0, 900.0).unwrap(),
            (280.0, 96.0)
        );
        assert_eq!(
            popup_dimensions("column-select", 4, false, 1200.0, 900.0).unwrap(),
            (280.0, 210.0)
        );
        assert_eq!(
            popup_dimensions("column-menu", 0, true, 1200.0, 900.0).unwrap(),
            (280.0, 380.0)
        );
        assert_eq!(
            popup_dimensions("add-column", 0, false, 300.0, 250.0).unwrap(),
            (300.0, 250.0)
        );
        assert!(popup_dimensions("unknown", 0, false, 1200.0, 900.0).is_err());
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
