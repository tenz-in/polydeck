#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adblock_filter;
mod feed_rewind;
mod instance_guard;
#[cfg(windows)]
mod native_overlay;
mod native_views;
mod profile_catalog;
mod rss;
mod startup_diagnostics;
#[cfg(windows)]
mod window_state;
mod workspace;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl, Window,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    window::WindowBuilder,
};
use url::Url;

// D5 remains conditionally accepted; D6 must clear helper/security/lifecycle gates first.
const RSS_ORDINARY_USE_ENABLED: bool = false;
const SHELL_HEIGHT: f64 = 68.0;
const OVERFLOW_SHELL_HEIGHT: f64 = 82.0;
const HIDDEN_SHELL_SIZE: f64 = 36.0;
const NARROW_WIDTH: f64 = 900.0;
const MIN_COLUMN_WIDTH: f64 = 220.0;
const PROFILE_ROOT_ARG: &str = "--phase-d-test-profile-root";
const LEGACY_PROFILE_ROOT_ARG: &str = "--phase-c-test-profile-root";
const EDIT_DIALOG_LABEL: &str = "app-dialog-edit-column";
static APP_DIALOG_OPEN: AtomicBool = AtomicBool::new(false);
static APP_DIALOG_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn native_window_theme(theme: &str) -> Option<tauri::Theme> {
    match theme {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    }
}

#[cfg(windows)]
fn capture_initial_window_state(window: &Window) -> window_state::SavedWindowState {
    let scale = window.scale_factor().unwrap_or(1.0).max(0.1);
    let position = window.outer_position().unwrap_or_default();
    let size = window.inner_size().ok();
    window_state::SavedWindowState {
        x: position.x,
        y: position.y,
        width: size.map(|size| size.width as f64 / scale).unwrap_or(1200.0),
        height: size.map(|size| size.height as f64 / scale).unwrap_or(740.0),
        maximized: false,
    }
}

#[cfg(windows)]
fn persist_window_geometry(
    window: &Window,
    saved: &Arc<Mutex<window_state::SavedWindowState>>,
    config_dir: &std::path::Path,
) {
    if window.is_minimized().unwrap_or(false) {
        return;
    }
    let maximized = window.is_maximized().unwrap_or(false);
    if let Ok(mut state) = saved.lock() {
        state.maximized = maximized;
        if !maximized {
            if let (Ok(position), Ok(size), Ok(scale)) = (
                window.outer_position(),
                window.inner_size(),
                window.scale_factor(),
            ) {
                if scale.is_finite() && scale > 0.0 {
                    state.x = position.x;
                    state.y = position.y;
                    state.width = size.width as f64 / scale;
                    state.height = size.height as f64 / scale;
                }
            }
        }
        if let Err(error) = window_state::save(config_dir, &state) {
            eprintln!("Could not save the window geometry: {error}");
        }
    }
}

fn new_navigation_generation() -> Arc<AtomicU64> {
    Arc::new(AtomicU64::new(0))
}

fn new_document_ready() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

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
    #[serde(default = "default_column_filter_policy")]
    filter_policy: String,
    article_active: bool,
    #[serde(skip)]
    view_label: String,
    #[serde(skip)]
    article_view_label: String,
    #[serde(skip)]
    rss_generation: u64,
    #[serde(skip, default = "new_navigation_generation")]
    navigation_generation: Arc<AtomicU64>,
    #[serde(skip, default = "new_document_ready")]
    document_ready: Arc<AtomicBool>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LayoutSnapshot {
    columns: Vec<Column>,
    closed_columns: Vec<Column>,
    profiles: Vec<profile_catalog::BrowserProfile>,
    default_profile_id: &'static str,
    selected_id: String,
    focused_id: Option<String>,
    workspaces: Vec<workspace::Workspace>,
    active_workspace_id: String,
    theme: String,
    darken_website_content: bool,
    toolbar_visible: bool,
    theme_migration_pending: bool,
    recovery_notice: Option<String>,
    column_geometry: Vec<ColumnGeometry>,
    horizontal_viewport: HorizontalViewportSnapshot,
    review_mode: bool,
    column_limit: usize,
    can_add_column: bool,
    filtering: workspace::FilterPreferences,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ColumnGeometry {
    id: String,
    x: f64,
    width: f64,
    visible: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HorizontalViewportSnapshot {
    viewport_width: f64,
    content_width: f64,
    offset: f64,
    max_offset: f64,
    overflow: bool,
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
    darken_website_content: bool,
    toolbar_visible: bool,
    filtering: workspace::FilterPreferences,
    theme_migration_pending: bool,
    config_path: PathBuf,
    profile_catalog_path: PathBuf,
    profiles: profile_catalog::ProfileCatalog,
    recovery_notice: Option<String>,
    horizontal_viewport: workspace::HorizontalViewport,
    rewind: Arc<feed_rewind::RewindRuntime>,
    viewport_width: f64,
    scale_factor: f64,
    review_mode: bool,
}

fn snapshot(state: &LayoutState) -> LayoutSnapshot {
    let (column_geometry, horizontal_viewport) = calculate_geometry(state);
    LayoutSnapshot {
        columns: state.columns.clone(),
        closed_columns: state.closed_columns.clone(),
        profiles: state.profiles.profiles.clone(),
        default_profile_id: profile_catalog::DEFAULT_PROFILE_ID,
        selected_id: state.selected_id.clone(),
        focused_id: state.focused_id.clone(),
        workspaces: state.workspaces.clone(),
        active_workspace_id: state.active_workspace_id.clone(),
        theme: state.theme.clone(),
        darken_website_content: state.darken_website_content,
        toolbar_visible: state.toolbar_visible,
        theme_migration_pending: state.theme_migration_pending,
        recovery_notice: state.recovery_notice.clone(),
        column_geometry,
        horizontal_viewport,
        review_mode: state.review_mode,
        column_limit: column_limit(state),
        can_add_column: can_add_columns(state),
        filtering: state.filtering.clone(),
    }
}

fn default_column_filter_policy() -> String {
    "inherit".to_owned()
}

fn column_limit(state: &LayoutState) -> usize {
    workspace::column_limit(state.review_mode)
}

fn column_limit_for_mode(review_mode: bool) -> usize {
    workspace::column_limit(review_mode)
}

fn can_add_columns(state: &LayoutState) -> bool {
    state.columns.len() < column_limit(state)
}

fn calculate_geometry(state: &LayoutState) -> (Vec<ColumnGeometry>, HorizontalViewportSnapshot) {
    let viewport_width = state.viewport_width.max(1.0);
    let scale = state.scale_factor.max(0.25);
    let narrow = viewport_width < NARROW_WIDTH;
    if state.focused_id.is_some() || narrow {
        let visible_id = state.focused_id.as_deref().unwrap_or(&state.selected_id);
        return (
            state
                .columns
                .iter()
                .map(|column| ColumnGeometry {
                    id: column.id.clone(),
                    x: 0.0,
                    width: viewport_width,
                    visible: column.id == visible_id,
                })
                .collect(),
            HorizontalViewportSnapshot {
                viewport_width,
                content_width: viewport_width,
                offset: 0.0,
                max_offset: 0.0,
                overflow: false,
            },
        );
    }

    let total: f64 = state.columns.iter().map(|column| column.width).sum();
    let virtual_base = viewport_width
        * (state
            .columns
            .len()
            .max(workspace::DEFAULT_COLUMNS_PER_VIEWPORT) as f64
            / workspace::DEFAULT_COLUMNS_PER_VIEWPORT as f64);
    let desired = state
        .columns
        .iter()
        .map(|column| virtual_base * column.width / total.max(f64::EPSILON))
        .collect::<Vec<_>>();
    let enforce_minimum = state.columns.len() > workspace::DEFAULT_COLUMNS_PER_VIEWPORT
        || desired.iter().any(|width| *width < MIN_COLUMN_WIDTH);
    let widths = desired
        .iter()
        .map(|width| {
            if enforce_minimum {
                width.max(MIN_COLUMN_WIDTH)
            } else {
                *width
            }
        })
        .collect::<Vec<_>>();
    let mut edges_px = Vec::with_capacity(widths.len() + 1);
    edges_px.push(0i64);
    let mut cumulative = 0.0;
    for (index, width) in widths.iter().enumerate() {
        cumulative += *width;
        let edge = if !enforce_minimum && index + 1 == widths.len() {
            viewport_width
        } else {
            cumulative
        };
        edges_px.push((edge * scale).round() as i64);
    }
    let content_width_px = *edges_px.last().unwrap_or(&0);
    let content_width = content_width_px as f64 / scale;
    let max_offset = (content_width - viewport_width).max(0.0);
    let anchor_index = state
        .horizontal_viewport
        .anchor_column_id
        .as_ref()
        .and_then(|id| state.columns.iter().position(|column| &column.id == id));
    let raw_offset = anchor_index
        .map(|index| {
            let start = edges_px[index] as f64 / scale;
            let width = (edges_px[index + 1] - edges_px[index]) as f64 / scale;
            start
                + width
                    * state
                        .horizontal_viewport
                        .intra_column_fraction
                        .clamp(0.0, 1.0)
        })
        .unwrap_or(0.0);
    let offset = (raw_offset.clamp(0.0, max_offset) * scale).round() / scale;
    let offset_px = (offset * scale).round() as i64;
    let geometries = state
        .columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let start = edges_px[index];
            let end = edges_px[index + 1];
            ColumnGeometry {
                id: column.id.clone(),
                x: (start - offset_px) as f64 / scale,
                width: (end - start).max(1) as f64 / scale,
                visible: true,
            }
        })
        .collect();
    (
        geometries,
        HorizontalViewportSnapshot {
            viewport_width,
            content_width,
            offset,
            max_offset,
            overflow: max_offset > 0.5 / scale,
        },
    )
}

fn set_viewport_offset(state: &mut LayoutState, requested: f64) {
    let (geometries, viewport) = calculate_geometry(state);
    let offset = requested.clamp(0.0, viewport.max_offset);
    let scale = state.scale_factor.max(0.25);
    let rounded = (offset * scale).round() / scale;
    if rounded <= 0.5 / scale {
        state.horizontal_viewport = workspace::HorizontalViewport::default();
        return;
    }
    let anchor = geometries
        .iter()
        .zip(&state.columns)
        .find(|(geometry, _)| {
            let start = geometry.x + viewport.offset;
            start <= rounded && rounded < start + geometry.width
        })
        .or_else(|| {
            geometries
                .iter()
                .zip(&state.columns)
                .find(|(geometry, _)| geometry.x + viewport.offset >= rounded)
        });
    if let Some((geometry, column)) = anchor {
        let original_x = geometry.x + viewport.offset;
        state.horizontal_viewport.anchor_column_id = Some(column.id.clone());
        state.horizontal_viewport.intra_column_fraction =
            ((rounded - original_x) / geometry.width.max(1.0)).clamp(0.0, 1.0);
    } else {
        state.horizontal_viewport = workspace::HorizontalViewport::default();
    }
}

#[tauri::command]
fn set_horizontal_viewport(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    offset: f64,
    persist: Option<bool>,
    command_id: Option<u64>,
    source: Option<String>,
) -> Result<LayoutSnapshot, String> {
    if !offset.is_finite() {
        return Err("Horizontal position must be finite.".into());
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    if !matches!(source.as_deref(), None | Some("scrollbar") | Some("direct")) {
        return Err("Invalid horizontal navigation source.".into());
    }
    if let (Ok(physical), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
        state.viewport_width = physical.to_logical::<f64>(scale).width.max(1.0);
        state.scale_factor = scale;
    }
    if state.focused_id.is_some() || state.viewport_width < NARROW_WIDTH {
        return Err("Horizontal scrolling is unavailable in focus or narrow mode.".into());
    }
    let requested = offset;
    set_viewport_offset(&mut state, offset);
    let (geometry, viewport) = calculate_geometry(&state);
    append_review_horizontal_native_trace(
        &window,
        &state,
        "rust-command-accepted",
        requested,
        command_id.unwrap_or(0),
        source.as_deref().unwrap_or("scrollbar"),
        &geometry,
        &viewport,
    );
    if persist.unwrap_or(true) {
        persist_state(&mut state)?;
    }
    if let Err(error) = apply_layout(&window, &state) {
        append_review_horizontal_native_trace(
            &window,
            &state,
            "native-apply-error",
            requested,
            command_id.unwrap_or(0),
            source.as_deref().unwrap_or("scrollbar"),
            &geometry,
            &viewport,
        );
        return Err(error.to_string());
    }
    append_review_horizontal_native_trace(
        &window,
        &state,
        "native-bounds-applied",
        requested,
        command_id.unwrap_or(0),
        source.as_deref().unwrap_or("scrollbar"),
        &geometry,
        &viewport,
    );
    Ok(snapshot(&state))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReviewHorizontalTrace {
    stage: String,
    sequence: u64,
    command_id: Option<u64>,
    pointer_x: Option<f64>,
    pointer_y: Option<f64>,
    track_left: Option<f64>,
    track_width: Option<f64>,
    range_value: Option<f64>,
    range_max: Option<f64>,
    requested_offset: Option<f64>,
    trusted: Option<bool>,
    error_category: Option<String>,
    source: Option<String>,
    #[serde(default)]
    shell_headers: Vec<ReviewHeaderTrace>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReviewHeaderTrace {
    index: usize,
    x: f64,
    width: f64,
}

#[tauri::command]
fn record_review_horizontal_trace(
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    record: ReviewHorizontalTrace,
) -> Result<(), String> {
    let state = state.lock().map_err(|_| "Layout state unavailable.")?;
    if !state.review_mode {
        return Err("Review diagnostics are available only in the isolated review build.".into());
    }
    const STAGES: &[&str] = &[
        "pointerdown",
        "pointermove",
        "pointerup",
        "pointercancel",
        "input",
        "change",
        "command-start",
        "command-response",
        "command-error",
        "command-rejected",
        "direct-navigation",
    ];
    if !STAGES.contains(&record.stage.as_str())
        || !matches!(
            record.source.as_deref(),
            None | Some("scrollbar") | Some("direct")
        )
        || !matches!(
            record.error_category.as_deref(),
            None | Some("invoke-error")
                | Some("permission-denied")
                | Some("command-registration")
                | Some("command-rejected")
                | Some("native-apply-error")
                | Some("persistence-error")
        )
        || record.shell_headers.len() > 3
        || record.shell_headers.iter().any(|header| {
            header.index >= 256
                || !header.x.is_finite()
                || !header.width.is_finite()
                || header.x.abs() > 1_000_000.0
                || !(0.0..=1_000_000.0).contains(&header.width)
        })
    {
        return Err("Invalid review diagnostic event.".into());
    }
    for value in [
        record.pointer_x,
        record.pointer_y,
        record.track_left,
        record.track_width,
        record.range_value,
        record.range_max,
        record.requested_offset,
    ]
    .into_iter()
    .flatten()
    {
        if !value.is_finite() || value.abs() > 1_000_000.0 {
            return Err("Review diagnostic values must be finite and bounded.".into());
        }
    }
    let (column_geometry, viewport) = calculate_geometry(&state);
    let record = serde_json::json!({
        "timeMs": SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis(),
        "stage": record.stage,
        "sequence": record.sequence,
        "commandId": record.command_id,
        "source": record.source,
        "pointerX": record.pointer_x,
        "pointerY": record.pointer_y,
        "trackLeft": record.track_left,
        "trackWidth": record.track_width,
        "rangeValue": record.range_value,
        "rangeMax": record.range_max,
        "requestedOffset": record.requested_offset,
        "trustedPointerEvent": record.trusted,
        "errorCategory": record.error_category,
        "columnCount": state.columns.len(),
        "selectedColumnIndex": state.columns.iter().position(|column| column.id == state.selected_id),
        "viewportWidth": viewport.viewport_width,
        "contentWidth": viewport.content_width,
        "currentOffset": viewport.offset,
        "maximumOffset": viewport.max_offset,
        "scaleFactor": state.scale_factor,
        "headers": edge_geometry(&column_geometry),
        "shellHeaders": record.shell_headers.iter().map(|header| serde_json::json!({
            "index": header.index, "x": header.x, "width": header.width
        })).collect::<Vec<_>>(),
    });
    append_review_horizontal_record(&state, record)
}

fn edge_geometry(geometry: &[ColumnGeometry]) -> serde_json::Value {
    let indices = [0, geometry.len() / 2, geometry.len().saturating_sub(1)];
    serde_json::Value::Array(
        indices
            .into_iter()
            .filter_map(|index| geometry.get(index))
            .map(|item| serde_json::json!({"x": item.x, "width": item.width, "visible": item.visible}))
            .collect(),
    )
}

fn append_review_horizontal_native_trace(
    window: &Window,
    state: &LayoutState,
    stage: &str,
    requested: f64,
    command_id: u64,
    source: &str,
    geometry: &[ColumnGeometry],
    viewport: &HorizontalViewportSnapshot,
) {
    if !state.review_mode {
        return;
    }
    let indices = [
        0,
        state.columns.len() / 2,
        state.columns.len().saturating_sub(1),
    ];
    let native = indices
        .into_iter()
        .filter_map(|index| state.columns.get(index).map(|column| (index, column)))
        .map(|(index, column)| {
            let bounds = native_views::applied_bounds(window, &column.view_label)
                .ok()
                .flatten();
            let scale = state.scale_factor.max(0.25);
            let expected = geometry.get(index);
            serde_json::json!({
                "index": index,
                "expectedX": expected.map(|item| item.x),
                "expectedWidth": expected.map(|item| item.width),
                "actualX": bounds.map(|value| value.0 as f64 / scale),
                "actualY": bounds.map(|value| value.1 as f64 / scale),
                "actualWidth": bounds.map(|value| value.2 as f64 / scale),
                "actualHeight": bounds.map(|value| value.3 as f64 / scale),
            })
        })
        .collect::<Vec<_>>();
    let record = serde_json::json!({
        "timeMs": SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis(),
        "stage": stage,
        "sequence": command_id,
        "commandId": command_id,
        "source": source,
        "requestedOffset": requested,
        "columnCount": state.columns.len(),
        "selectedColumnIndex": state.columns.iter().position(|column| column.id == state.selected_id),
        "viewportWidth": viewport.viewport_width,
        "contentWidth": viewport.content_width,
        "currentOffset": viewport.offset,
        "maximumOffset": viewport.max_offset,
        "scaleFactor": state.scale_factor,
        "headers": edge_geometry(geometry),
        "nativeViews": native,
    });
    let _ = append_review_horizontal_record(state, record);
}

fn append_review_horizontal_record(
    state: &LayoutState,
    record: serde_json::Value,
) -> Result<(), String> {
    if !state.review_mode {
        return Ok(());
    }
    let Some(root) = diagnostics_root() else {
        return Err("Review diagnostics root is unavailable.".into());
    };
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let path = root.join("horizontal-interaction.jsonl");
    if fs::metadata(&path)
        .map(|meta| meta.len() > 524_288)
        .unwrap_or(false)
    {
        let previous = root.join("horizontal-interaction.previous.jsonl");
        let _ = fs::remove_file(&previous);
        fs::rename(&path, previous).map_err(|error| error.to_string())?;
    }
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    serde_json::to_writer(&mut file, &record).map_err(|error| error.to_string())?;
    file.write_all(b"\n").map_err(|error| error.to_string())
}

fn profile_root() -> Result<PathBuf, String> {
    if review_mode_enabled() {
        let root = argument_path(PROFILE_ROOT_ARG)
            .ok_or("F4.2D review requires an explicit disposable profile root.")?;
        fs::create_dir_all(&root).map_err(|error| error.to_string())?;
        return Ok(root);
    }
    if is_external_profile_probe_binary() {
        let root = std::env::temp_dir().join("PolydeckPlus-PhaseC-ExternalProfile");
        fs::create_dir_all(&root).map_err(|error| error.to_string())?;
        return Ok(root);
    }
    if let Some(root) =
        argument_path(PROFILE_ROOT_ARG).or_else(|| argument_path(LEGACY_PROFILE_ROOT_ARG))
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

fn argument_path(flag: &str) -> Option<PathBuf> {
    std::env::args_os()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| PathBuf::from(pair[1].clone()))
}

fn review_mode_enabled() -> bool {
    std::env::args()
        .any(|arg| arg == "--phase-f4-review-mode" || arg == "--phase-f4-eval-eight-columns")
}

fn review_initial_column_count(args: &[String]) -> Result<usize, String> {
    let Some(value) = args
        .windows(2)
        .find(|pair| pair[0] == "--phase-f7-review-columns")
        .map(|pair| pair[1].as_str())
    else {
        return Ok(2);
    };
    value
        .parse::<usize>()
        .ok()
        .filter(|count| (1..=workspace::DEFAULT_COLUMNS_PER_VIEWPORT).contains(count))
        .ok_or_else(|| {
            format!(
                "F7 review column count must be between 1 and {}.",
                workspace::DEFAULT_COLUMNS_PER_VIEWPORT
            )
        })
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
    !review_mode_enabled()
        && (std::env::args().any(|arg| arg == "--phase-c-external-profile-probe")
            || is_external_profile_probe_binary())
}

fn new_boot_id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .to_string()
}

fn rewind_fixture_mode_for_review() -> &'static str {
    let args = std::env::args().collect::<Vec<_>>();
    match args
        .windows(2)
        .find(|pair| pair[0] == "--phase-f6-rewind-fixture")
        .map(|pair| pair[1].as_str())
    {
        Some("dynamic") => "dynamic",
        Some("nested") => "nested",
        _ => "static",
    }
}

fn initialization_script(
    id: &str,
    profile: &str,
    boot_id: &str,
    rewind_fixture_mode: Option<&str>,
) -> String {
    let mut script = format!(
        "window.__POLYDECK_SLOT__ = '{id}'; window.__POLYDECK_PROFILE__ = '{profile}'; window.__POLYDECK_BOOT_ID__ = '{boot_id}';"
    );
    // This marker is added only to the bundled local fixture during an isolated
    // review launch. External website documents never receive review controls.
    if let Some(mode) = rewind_fixture_mode {
        let mode = match mode {
            "dynamic" | "nested" => mode,
            _ => "static",
        };
        script.push_str(&format!(
            " window.__POLYDECK_REWIND_FIXTURE_MODE__ = '{mode}';"
        ));
    }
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

fn validate_column_url(value: &str, allow_local_fixture: bool) -> Result<String, String> {
    if allow_local_fixture {
        let candidate = if value.trim().contains("://") {
            value.trim().to_owned()
        } else {
            format!("https://{}", value.trim())
        };
        if let Ok(url) = Url::parse(&candidate) {
            if is_local_fixture(&url) && url.query().is_none() && url.fragment().is_none() {
                return Ok(url.to_string());
            }
        }
    }
    validate_url(value).map(|url| url.to_string())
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
            profile_id: profile_catalog::DEFAULT_PROFILE_ID,
        }),
        "reddit" => Ok(ColumnDefaults {
            url: "https://www.reddit.com/",
            title: "Reddit home",
            profile_id: profile_catalog::DEFAULT_PROFILE_ID,
        }),
        "website" => Ok(ColumnDefaults {
            url: "https://example.com/",
            title: "Website",
            profile_id: profile_catalog::DEFAULT_PROFILE_ID,
        }),
        "rss" => Ok(ColumnDefaults {
            url: "https://example.com/feed.xml",
            title: "RSS feed",
            profile_id: profile_catalog::DEFAULT_PROFILE_ID,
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
        filter_policy: "inherit".into(),
        article_active: false,
        view_label: format!("site-{}", char::from(b'a' + index as u8)),
        article_view_label: format!("article-site-{}", char::from(b'a' + index as u8)),
        rss_generation: 0,
        navigation_generation: new_navigation_generation(),
        document_ready: new_document_ready(),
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
    horizontal_viewport: &workspace::HorizontalViewport,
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
                filter_policy: column.filter_policy.clone(),
            })
            .collect(),
        selected_id: selected_id.to_owned(),
        horizontal_viewport: horizontal_viewport.clone(),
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
            &state.horizontal_viewport,
        );
    }
}

fn persist_state(state: &mut LayoutState) -> Result<(), String> {
    sync_active_workspace(state);
    let config = workspace::Config {
        format_version: workspace::CONFIG_VERSION,
        theme: state.theme.clone(),
        darken_website_content: state.darken_website_content,
        toolbar_visible: state.toolbar_visible,
        filtering: state.filtering.clone(),
        workspaces: state.workspaces.clone(),
        active_workspace_id: state.active_workspace_id.clone(),
    };
    if state.review_mode {
        workspace::save_with_column_limit(&state.config_path, &config, column_limit(state))
    } else {
        workspace::save(&state.config_path, &config)
    }
}

fn apply_active_website_appearance(
    window: &Window,
    state: &LayoutState,
    system_theme: Option<tauri::Theme>,
) {
    for column in state
        .columns
        .iter()
        .filter(|column| column.kind == "website")
    {
        if let Some(view) = window.get_webview(&column.view_label) {
            if let Err(error) = native_views::apply_website_appearance(
                &view,
                &state.theme,
                state.darken_website_content,
                system_theme,
            ) {
                eprintln!(
                    "WebView2 appearance update failed for {}: {error}",
                    column.view_label
                );
            }
        }
    }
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
                filter_policy: item.filter_policy.clone(),
                article_active: false,
                view_label: if index < 4 {
                    format!("workspace-view-{}", *next_view_id - 1)
                } else {
                    label
                },
                article_view_label: format!("article-workspace-view-{next_view_id}"),
                rss_generation: 0,
                navigation_generation: new_navigation_generation(),
                document_ready: new_document_ready(),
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
    let mut geometry_state = state.clone();
    geometry_state.viewport_width = client.width.max(1.0);
    geometry_state.scale_factor = scale;
    let (geometries, viewport) = calculate_geometry(&geometry_state);
    let shell_height = if !state.toolbar_visible {
        HIDDEN_SHELL_SIZE
    } else if viewport.overflow {
        OVERFLOW_SHELL_HEIGHT
    } else {
        SHELL_HEIGHT
    };
    let rewind_geometry = state.rewind.active_target().and_then(|target| {
        geometries
            .iter()
            .find(|geometry| geometry.id == target)
            .map(|geometry| (geometry.x, geometry.width, geometry.visible))
    });
    native_views::set_bounds(
        window,
        "shell",
        Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(client.width, shell_height.min(client.height)).into(),
        },
    )?;
    window.set_title(if state.review_mode {
        "Polydeck+ — F4.2D Review"
    } else {
        "Polydeck+"
    })?;
    let area_height = (client.height - shell_height).max(1.0);
    for (column, geometry) in state.columns.iter().zip(geometries) {
        let visible = geometry.visible;
        if !visible {
            native_views::set_visible(window, &column.view_label, false)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            if column.kind == "rss" {
                native_views::set_visible(window, &column.article_view_label, false)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
            }
            continue;
        }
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
                position: LogicalPosition::new(geometry.x, shell_height).into(),
                size: LogicalSize::new(geometry.width.max(1.0), area_height).into(),
            },
        )?;
        native_views::set_visible(window, active_label, true)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
    }
    state
        .rewind
        .update_layout(rewind_geometry, shell_height, area_height, scale);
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
        filter_policy: "inherit".into(),
        article_active: false,
        article_view_label: format!("article-{view_label}"),
        rss_generation: 0,
        view_label,
        navigation_generation: new_navigation_generation(),
        document_ready: new_document_ready(),
    }
}

fn next_review_column_id(state: &LayoutState) -> String {
    let highest = state
        .columns
        .iter()
        .chain(state.closed_columns.iter())
        .filter_map(|column| {
            column
                .id
                .strip_prefix("review-column-")?
                .parse::<u32>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    format!("review-column-{}", highest.saturating_add(1))
}

fn new_rss_column_state(state: &mut LayoutState, url: String, title: String, width: f64) -> Column {
    let mut column = new_column_state(
        state,
        url,
        title,
        profile_catalog::DEFAULT_PROFILE_ID.into(),
        width,
    );
    column.kind = "rss".into();
    column.refresh_minutes = Some(30);
    column
}

fn create_column_view(
    window: &Window,
    column: &Column,
    root: &std::path::Path,
    theme: &str,
    darken_website_content: bool,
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
    let local_fixture = is_local_fixture(&url) && !external_profile_probe_enabled();
    let target = if local_fixture {
        WebviewUrl::App("site-probe.html".into())
    } else {
        WebviewUrl::External(url)
    };
    let review_fixture_mode =
        (local_fixture && review_mode_enabled()).then(rewind_fixture_mode_for_review);
    native_views::create(
        window,
        &column.view_label,
        target,
        &column.profile_id,
        root,
        initialization_script(
            &column.id,
            &column.profile_id,
            &new_boot_id(),
            review_fixture_mode,
        ),
        &column.filter_policy,
        theme,
        darken_website_content,
        Arc::clone(&column.navigation_generation),
        Arc::clone(&column.document_ready),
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
    if review_mode_enabled() {
        return Err("F4.2D review requires an explicit disposable RSS cache root.".into());
    }
    let root = std::env::var_os("LOCALAPPDATA").ok_or("Windows LOCALAPPDATA is unavailable.")?;
    Ok(PathBuf::from(root)
        .join("PolydeckPlus")
        .join("cache")
        .join("rss"))
}

fn validate_review_roots() -> Result<(), String> {
    let paths = [
        "--phase-d-test-config-root",
        PROFILE_ROOT_ARG,
        "--phase-d-test-rss-cache-root",
        "--phase-d-test-diagnostics-root",
    ]
    .into_iter()
    .map(|flag| argument_path(flag).ok_or_else(|| format!("missing {flag}")))
    .collect::<Result<Vec<_>, _>>()?;
    validate_review_root_paths(&paths)
}

fn validate_review_root_paths(paths: &[PathBuf]) -> Result<(), String> {
    if paths.len() != 4 {
        return Err("exactly four independent disposable roots are required".into());
    }
    let expected_names = ["config", "profiles", "rss-cache", "diagnostics"];
    let parents = paths
        .iter()
        .map(|path| path.parent().ok_or("review root has no parent".to_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    let normalized_parent = |path: &std::path::Path| {
        let value = if path.exists() {
            fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        } else {
            path.to_path_buf()
        };
        value
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    if paths.iter().zip(expected_names).any(|(path, expected)| {
        path.file_name()
            .is_none_or(|name| !name.to_string_lossy().eq_ignore_ascii_case(expected))
    }) || parents
        .iter()
        .any(|path| normalized_parent(path) != normalized_parent(parents[0]))
        || !parents[0]
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("run-"))
    {
        return Err("Review roots must be sibling config, profiles, rss-cache, and diagnostics folders inside a unique run-* directory.".into());
    }
    let normalized = paths
        .iter()
        .map(|path| {
            let value = if path.exists() {
                fs::canonicalize(path).unwrap_or_else(|_| path.clone())
            } else {
                path.clone()
            };
            value
                .to_string_lossy()
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase()
        })
        .collect::<Vec<_>>();
    for left in 0..normalized.len() {
        for right in left + 1..normalized.len() {
            if normalized[left] == normalized[right]
                || normalized[left].starts_with(&(normalized[right].clone() + "\\"))
                || normalized[right].starts_with(&(normalized[left].clone() + "\\"))
            {
                return Err(
                    "the four disposable roots must be distinct and non-overlapping".into(),
                );
            }
        }
    }
    let mut has_existing_data = false;
    for (flag, path) in [
        "--phase-d-test-config-root",
        PROFILE_ROOT_ARG,
        "--phase-d-test-rss-cache-root",
        "--phase-d-test-diagnostics-root",
    ]
    .into_iter()
    .zip(paths.iter())
    {
        if !path.is_absolute()
            || path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("--"))
        {
            return Err(format!(
                "{flag} must be an absolute disposable directory path"
            ));
        }
        if path.exists() {
            let mut entries = fs::read_dir(path).map_err(|error| format!("{flag}: {error}"))?;
            has_existing_data |= entries.next().is_some();
        }
    }
    if has_existing_data {
        let manifest_path = paths[3].join("review-run.json");
        let bytes = fs::read(&manifest_path).map_err(|_| {
            "Non-empty review roots are accepted only when they match a previous F4.2D review run. Use a fresh unique root set.".to_owned()
        })?;
        let manifest: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| {
            "The previous review-root binding is malformed. Use fresh roots.".to_owned()
        })?;
        if manifest.get("mode").and_then(serde_json::Value::as_str)
            != Some("editable-eight-column-review")
        {
            return Err(
                "Existing roots are not bound to an F4.2D review run. Use fresh roots.".into(),
            );
        }
        let stored = manifest
            .get("effectiveRoots")
            .ok_or("The review-root binding is incomplete.")?;
        let keys = ["configuration", "profiles", "rssCache", "diagnostics"];
        for (path, key) in paths.iter().zip(keys) {
            let stored_path = stored
                .get(key)
                .and_then(serde_json::Value::as_str)
                .ok_or("The review-root binding is incomplete.")?;
            let stored_path = PathBuf::from(stored_path);
            let normalize = |candidate: &PathBuf| {
                let value = if candidate.exists() {
                    fs::canonicalize(candidate).unwrap_or_else(|_| candidate.clone())
                } else {
                    candidate.clone()
                };
                value
                    .to_string_lossy()
                    .replace('/', "\\")
                    .trim_end_matches('\\')
                    .to_lowercase()
            };
            if normalize(path) != normalize(&stored_path) {
                return Err("Existing review data does not match the supplied disposable root set. Use its original paths or create fresh roots.".into());
            }
        }
    }
    Ok(())
}

fn write_review_manifest(
    config_root: &std::path::Path,
    profile_root: &std::path::Path,
    rss_cache_root: &std::path::Path,
    diagnostics_root: &std::path::Path,
    columns: &[Column],
) -> Result<(), String> {
    let manifest = serde_json::json!({
        "applicationVersion": env!("CARGO_PKG_VERSION"),
        "processId": std::process::id(),
        "executable": std::env::current_exe().map_err(|error| error.to_string())?,
        "mode": "editable-eight-column-review",
        "requiredArguments": {
            "reviewMode": true,
            "initialViews": 2,
            "maximumColumns": 8,
            "disposableRootCount": 4
        },
        "effectiveRoots": {
            "configuration": config_root,
            "profiles": profile_root,
            "rssCache": rss_cache_root,
            "diagnostics": diagnostics_root
        },
        "instanceGuard": "configuration-and-profile-locks-acquired",
        "columns": columns.iter().enumerate().map(|(index, column)| serde_json::json!({
            "index": index + 1,
            "profile": &column.profile_id,
            "route": "bundled-synthetic-site-probe"
        })).collect::<Vec<_>>()
    });
    let path = diagnostics_root.join("review-run.json");
    fs::create_dir_all(diagnostics_root).map_err(|error| error.to_string())?;
    fs::write(
        path,
        serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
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

fn append_ui_failure(surface: &str) {
    if !ui_failure_surface_is_allowed(surface) {
        return;
    }
    let Some(root) = diagnostics_root() else {
        return;
    };
    if fs::create_dir_all(&root).is_err() {
        return;
    }
    let file = root.join("ui-failures.log");
    if fs::metadata(&file).is_ok_and(|metadata| metadata.len() > 32 * 1024) {
        let _ = fs::rename(&file, root.join("ui-failures.previous.log"));
    }
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let line = format!("{timestamp} pid={} surface={surface}\n", std::process::id());
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut file| std::io::Write::write_all(&mut file, line.as_bytes()));
}

fn ui_failure_surface_is_allowed(surface: &str) -> bool {
    const ALLOWED: &[&str] = &[
        "workspace-menu",
        "column-menu",
        "dialog-open",
        "edit-dialog-open",
        "dialog-initialize",
        "edit-dialog-initialize",
        "workspace-select",
        "native-workspace-menu-dispatch",
        "native-column-menu-dispatch",
        "native-workspace-select-dispatch",
        "app-dialog-watchdog",
        "edit-dialog-watchdog",
        "rewind-overlay-init",
    ];
    ALLOWED.contains(&surface)
}

#[tauri::command]
fn record_ui_failure(_state: tauri::State<'_, Arc<Mutex<LayoutState>>>, surface: String) {
    append_ui_failure(&surface);
}

#[tauri::command]
fn record_column_location(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    view_label: String,
    url: String,
) -> Result<(), String> {
    let parsed = Url::parse(&url).map_err(|_| "Invalid visited URL.")?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.host_str() == Some("tauri.localhost")
    {
        return Err("Visited URL is not allowed.".into());
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let column = state
        .columns
        .iter_mut()
        .find(|column| column.view_label == view_label)
        .ok_or("Column view is no longer active.")?;
    if column.kind != "website" {
        return Ok(());
    }
    column.url = parsed.to_string();
    persist_state(&mut state)?;
    let _ = window;
    Ok(())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ColumnMenuAction {
    column_id: String,
    action: String,
    value: Option<String>,
}

fn parse_column_menu_action(id: &str) -> Option<ColumnMenuAction> {
    let mut parts = id.split('|');
    if parts.next()? != "polydeck-column-menu" {
        return None;
    }
    let column_id = parts.next()?;
    let action = parts.next()?;
    let value = parts.next();
    if parts.next().is_some()
        || column_id.is_empty()
        || !column_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return None;
    }
    let valid = match action {
        "rename" | "url" | "external" | "article-back" | "feed-refresh" | "feed-interval"
        | "focus" | "duplicate" | "close" | "rewind-cancel" => value.is_none(),
        "rewind" => {
            value.is_some_and(|level| matches!(level, "soft" | "medium" | "strong" | "extreme"))
        }
        "profile" => value.is_some_and(|profile| profile_identifier_is_valid(profile)),
        "filter-policy" => {
            value.is_some_and(|policy| matches!(policy, "inherit" | "enabled" | "disabled"))
        }
        "allow-site" => value.is_none(),
        _ => false,
    };
    valid.then(|| ColumnMenuAction {
        column_id: column_id.to_owned(),
        action: action.to_owned(),
        value: value.map(str::to_owned),
    })
}

fn profile_identifier_is_valid(profile: &str) -> bool {
    native_views::profile_identifier(profile).is_ok()
}

#[tauri::command]
fn open_column_menu(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    column_id: String,
    anchor_x: f64,
    anchor_bottom: f64,
) -> Result<(), String> {
    if !anchor_x.is_finite() || !anchor_bottom.is_finite() || anchor_x < 0.0 || anchor_bottom < 0.0
    {
        return Err("The menu anchor is outside the workspace.".into());
    }
    let (
        focused,
        kind,
        article_active,
        filter_policy,
        filter_preferences,
        view_label,
        stored_url,
        rewind_active,
        rewind_available,
    ) = {
        let state = state
            .lock()
            .map_err(|_| "Workspace state is unavailable.")?;
        let column = state
            .columns
            .iter()
            .find(|column| column.id == column_id)
            .ok_or_else(|| "The selected column no longer exists.".to_string())?;
        (
            state.focused_id.as_deref() == Some(&column_id),
            column.kind.clone(),
            column.article_active,
            column.filter_policy.clone(),
            state.filtering.clone(),
            column.view_label.clone(),
            column.url.clone(),
            state.rewind.is_active(),
            state.rewind.overlay_available(),
        )
    };
    let column_url = native_views::current_url(&window, &view_label)
        .map(|url| url.to_string())
        .unwrap_or(stored_url);

    let make_item = |action: &str, value: Option<&str>, label: &str| {
        let value_part = value.map(|value| format!("|{value}")).unwrap_or_default();
        MenuItem::with_id(
            &window,
            format!("polydeck-column-menu|{column_id}|{action}{value_part}"),
            label,
            true,
            None::<&str>,
        )
    };
    let rename = make_item("rename", None, "Rename column…").map_err(|e| e.to_string())?;
    let change_url = make_item("url", None, "Change URL…").map_err(|e| e.to_string())?;
    let external =
        make_item("external", None, "Open in external browser").map_err(|e| e.to_string())?;
    let rewind_soft =
        make_item("rewind", Some("soft"), "Soft — 5 viewports").map_err(|e| e.to_string())?;
    let rewind_medium =
        make_item("rewind", Some("medium"), "Medium — 15 viewports").map_err(|e| e.to_string())?;
    let rewind_strong =
        make_item("rewind", Some("strong"), "Strong — 30 viewports").map_err(|e| e.to_string())?;
    let rewind_extreme = make_item("rewind", Some("extreme"), "Extreme — 60 viewports")
        .map_err(|e| e.to_string())?;
    let rewind_menu = Submenu::with_items(
        &window,
        "Feed Rewind",
        kind == "website" && rewind_available && !rewind_active,
        &[
            &rewind_soft,
            &rewind_medium,
            &rewind_strong,
            &rewind_extreme,
        ],
    )
    .map_err(|e| e.to_string())?;
    let cancel_rewind =
        make_item("rewind-cancel", None, "Cancel Rewind").map_err(|e| e.to_string())?;
    let focus = make_item(
        "focus",
        None,
        if focused {
            "Restore all columns"
        } else {
            "Focus column"
        },
    )
    .map_err(|e| e.to_string())?;
    let duplicate = make_item("duplicate", None, "Duplicate column").map_err(|e| e.to_string())?;
    let close = make_item("close", None, "Close column").map_err(|e| e.to_string())?;
    let policy_label = |value: &str, label: &str| {
        let prefix = if filter_policy == value {
            "✓ "
        } else {
            "   "
        };
        make_item("filter-policy", Some(value), &format!("{prefix}{label}"))
    };
    let filter_inherit =
        policy_label("inherit", "Blocking: use global setting").map_err(|e| e.to_string())?;
    let filter_enabled =
        policy_label("enabled", "Blocking: enable for this column").map_err(|e| e.to_string())?;
    let filter_disabled =
        policy_label("disabled", "Blocking: pause for this column").map_err(|e| e.to_string())?;
    let site_exception = if kind == "website"
        && Url::parse(&column_url)
            .ok()
            .and_then(|url| adblock_filter::canonical_origin(&url.origin().ascii_serialization()))
            .is_some_and(|origin| !filter_preferences.site_exceptions.contains(&origin))
    {
        Some(
            make_item("allow-site", None, "Allow this site and reload")
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    let separator = PredefinedMenuItem::separator(&window).map_err(|e| e.to_string())?;
    let filter_separator = PredefinedMenuItem::separator(&window).map_err(|e| e.to_string())?;
    let article_back = if article_active {
        Some(make_item("article-back", None, "Back to feed").map_err(|e| e.to_string())?)
    } else {
        None
    };
    let feed_refresh = if kind == "rss" {
        Some(make_item("feed-refresh", None, "Refresh feed now").map_err(|e| e.to_string())?)
    } else {
        None
    };
    let feed_interval = if kind == "rss" {
        Some(
            make_item("feed-interval", None, "Toggle automatic refresh")
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    let mut items: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> =
        vec![&rename, &change_url, &external];
    if kind == "website" {
        items.push(&rewind_menu);
        if rewind_active {
            items.push(&cancel_rewind);
        }
    }
    if let Some(item) = &article_back {
        items.push(item);
    }
    if let Some(item) = &feed_refresh {
        items.push(item);
    }
    if let Some(item) = &feed_interval {
        items.push(item);
    }
    items.push(&separator);
    items.push(&filter_inherit);
    items.push(&filter_enabled);
    items.push(&filter_disabled);
    if let Some(item) = &site_exception {
        items.push(item);
    }
    items.push(&filter_separator);
    items.push(&focus);
    items.push(&duplicate);
    let profile_catalog = state
        .lock()
        .map_err(|_| "Layout state unavailable.")?
        .profiles
        .clone();
    let mut profile_items = Vec::new();
    for profile in profile_catalog.profiles {
        let menu_item = make_item(
            "profile",
            Some(&profile.id),
            &format!("Use {} profile", profile.name),
        )
        .map_err(|error| error.to_string())?;
        profile_items.push(menu_item);
    }
    for profile in &profile_items {
        items.push(profile);
    }
    items.push(&close);
    let menu = Menu::with_items(&window, &items).map_err(|e| e.to_string())?;
    window
        .popup_menu_at(&menu, LogicalPosition::new(anchor_x, anchor_bottom))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn start_feed_rewind(
    app: AppHandle,
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    level: String,
) -> Result<(), String> {
    let physical = window
        .inner_size()
        .map_err(|_| "Could not read workspace size.")?;
    let scale = window
        .scale_factor()
        .map_err(|_| "Could not read display scale.")?;
    let (runtime, column, index, bounds) = {
        let mut state = state
            .lock()
            .map_err(|_| "Workspace state is unavailable.")?;
        let index = find_column(&state, &id)?;
        let column = state.columns[index].clone();
        if column.kind != "website" {
            return Err("Feed Rewind is available for website columns only.".into());
        }
        let logical = physical.to_logical::<f64>(scale);
        state.viewport_width = logical.width.max(1.0);
        state.scale_factor = scale;
        let (mut geometries, mut viewport) = calculate_geometry(&state);
        if !geometries
            .iter()
            .any(|geometry| geometry.id == id && geometry.visible)
        {
            reveal_column(&mut state, &id);
            (geometries, viewport) = calculate_geometry(&state);
        }
        let geometry = geometries
            .iter()
            .find(|geometry| geometry.id == id && geometry.visible)
            .ok_or("The selected website column is not visible.")?;
        let shell_height = if !state.toolbar_visible {
            HIDDEN_SHELL_SIZE
        } else if viewport.overflow {
            OVERFLOW_SHELL_HEIGHT
        } else {
            SHELL_HEIGHT
        };
        let content_height = (logical.height - shell_height).max(1.0);
        apply_layout(&window, &state).map_err(|error| error.to_string())?;
        let bounds = (
            (geometry.x * scale).round() as i32,
            (shell_height * scale).round() as i32,
            (geometry.width * scale).round() as i32,
            (content_height * scale).round() as i32,
        );
        (Arc::clone(&state.rewind), column, index, bounds)
    };
    let view = native_views::get_view(&window, &column.view_label)?;
    runtime.start(
        app,
        view,
        column.id,
        index,
        column.navigation_generation,
        column.document_ready,
        bounds,
        scale as f32,
        &level,
    )
}

#[tauri::command]
fn cancel_feed_rewind(state: tauri::State<'_, Arc<Mutex<LayoutState>>>) -> Result<(), String> {
    state
        .lock()
        .map_err(|_| "Workspace state is unavailable.")?
        .rewind
        .cancel("shell-menu");
    Ok(())
}

#[derive(Clone, Serialize)]
struct WorkspaceMenuAction {
    action: String,
}

fn parse_workspace_menu_action(id: &str) -> Option<WorkspaceMenuAction> {
    let action = id.strip_prefix("polydeck-workspace-menu|")?;
    matches!(
        action,
        "manage" | "add" | "equalize" | "restore" | "profiles"
    )
    .then(|| WorkspaceMenuAction {
        action: action.to_owned(),
    })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceSelectAction {
    workspace_id: String,
}

fn parse_workspace_select_action(id: &str) -> Option<WorkspaceSelectAction> {
    let workspace_id = id.strip_prefix("polydeck-workspace-select|")?;
    (!workspace_id.is_empty()
        && workspace_id.len() <= 64
        && workspace_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'))
    .then(|| WorkspaceSelectAction {
        workspace_id: workspace_id.to_owned(),
    })
}

#[tauri::command]
fn open_workspace_menu(
    window: Window,
    anchor_x: f64,
    anchor_bottom: f64,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<(), String> {
    if !anchor_x.is_finite() || !anchor_bottom.is_finite() || anchor_x < 0.0 || anchor_bottom < 0.0
    {
        return Err("Invalid workspace menu anchor.".into());
    }
    let (can_restore, has_columns, can_add, count, limit, workspaces, active_workspace_id) = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        (
            !state.closed_columns.is_empty(),
            !state.columns.is_empty(),
            can_add_columns(&state),
            state.columns.len(),
            column_limit(&state),
            state.workspaces.clone(),
            state.active_workspace_id.clone(),
        )
    };
    let item = |action: &str, label: &str, enabled: bool| {
        MenuItem::with_id(
            &window,
            format!("polydeck-workspace-menu|{action}"),
            label,
            enabled,
            None::<&str>,
        )
    };
    let manage = item("manage", "Manage workspaces…", true).map_err(|error| error.to_string())?;
    let add_label = if can_add {
        "Add a column…".to_owned()
    } else {
        format!("Column limit reached ({count}/{limit})")
    };
    let add = item("add", &add_label, can_add).map_err(|error| error.to_string())?;
    let equalize = item("equalize", "Equalize column widths", has_columns)
        .map_err(|error| error.to_string())?;
    let restore = item("restore", "Restore recently closed column", can_restore)
        .map_err(|error| error.to_string())?;
    let profiles =
        item("profiles", "Manage browser profiles…", true).map_err(|error| error.to_string())?;
    let separator = PredefinedMenuItem::separator(&window).map_err(|error| error.to_string())?;
    let mut workspace_items = Vec::new();
    for workspace in workspaces {
        let label = if workspace.id == active_workspace_id {
            format!("✓ {}", workspace.name)
        } else {
            workspace.name
        };
        workspace_items.push(
            MenuItem::with_id(
                &window,
                format!("polydeck-workspace-select|{}", workspace.id),
                label,
                true,
                None::<&str>,
            )
            .map_err(|error| error.to_string())?,
        );
    }
    let mut items: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> =
        vec![&manage, &add, &profiles, &equalize, &restore, &separator];
    for item in &workspace_items {
        items.push(item);
    }
    let menu = Menu::with_items(&window, &items).map_err(|error| error.to_string())?;
    window
        .popup_menu_at(&menu, LogicalPosition::new(anchor_x, anchor_bottom))
        .map_err(|error| error.to_string())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EditColumnDialogData {
    id: String,
    title: String,
    url: String,
    theme: String,
}

fn is_edit_column_document(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/edit-column-dialog.html"
}

fn validate_edit_column_dialog(webview: &tauri::Webview) -> Result<(), String> {
    if webview.label() != EDIT_DIALOG_LABEL
        || !webview
            .url()
            .map_err(|error| error.to_string())
            .is_ok_and(|url| is_edit_column_document(&url))
    {
        return Err("This action is limited to the active Edit Column dialog document.".into());
    }
    Ok(())
}

fn build_owned_dialog(
    app: &AppHandle,
    owner_window: &Window,
    label: &'static str,
    route: String,
    title: &'static str,
    width: f64,
    height: f64,
    navigation_policy: fn(&Url) -> bool,
    timeout_event: &'static str,
    timeout_message: &'static str,
    generation: u64,
    native_theme: Option<tauri::Theme>,
) -> Result<(), String> {
    let scale = owner_window
        .scale_factor()
        .map_err(|error| error.to_string())?;
    let owner_position = owner_window
        .outer_position()
        .map_err(|error| error.to_string())?;
    let owner_size = owner_window
        .outer_size()
        .map_err(|error| error.to_string())?;
    let monitor = owner_window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .ok_or("Could not identify the workspace monitor.")?;
    let work = monitor.work_area();
    let physical_width = (width * scale).round() as i32;
    let physical_height = (height * scale).round() as i32;
    let centered_x = owner_position.x + (owner_size.width as i32 - physical_width) / 2;
    let centered_y = owner_position.y + (owner_size.height as i32 - physical_height) / 2;
    let min_x = work.position.x;
    let min_y = work.position.y;
    let max_x = (work.position.x + work.size.width as i32 - physical_width).max(min_x);
    let max_y = (work.position.y + work.size.height as i32 - physical_height).max(min_y);
    let x = centered_x.clamp(min_x, max_x) as f64 / scale;
    let y = centered_y.clamp(min_y, max_y) as f64 / scale;
    let owner = owner_window.hwnd().map_err(|error| error.to_string())?;
    let dialog = match tauri::WebviewWindowBuilder::new(app, label, WebviewUrl::App(route.into()))
        .title(title)
        .owner_raw(owner)
        .use_https_scheme(true)
        .theme(native_theme)
        .inner_size(width, height)
        .position(x, y)
        .resizable(false)
        .visible(false)
        .focused(false)
        .devtools(false)
        .on_navigation(navigation_policy)
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
        .build()
    {
        Ok(dialog) => dialog,
        Err(error) => {
            if let Some(partial) = app.get_window(label) {
                let _ = partial.close();
            }
            return Err(error.to_string());
        }
    };
    let app_for_events = app.clone();
    dialog.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
            if let Some(owner) = app_for_events.get_window("workspace") {
                let _ = owner.set_enabled(true);
                let _ = owner.set_focus();
            }
        } else if matches!(event, tauri::WindowEvent::Destroyed) {
            APP_DIALOG_OPEN.store(false, Ordering::Release);
        }
    });
    let watchdog_app = app.clone();
    let watchdog_label = label;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(10));
        if APP_DIALOG_GENERATION.load(Ordering::Acquire) != generation {
            return;
        }
        if let Some(dialog) = watchdog_app.get_webview_window(watchdog_label) {
            if !dialog.is_visible().unwrap_or(false) {
                let _ = dialog.close();
                if let Some(owner) = watchdog_app.get_window("workspace") {
                    let _ = owner.set_enabled(true);
                    let _ = owner.set_focus();
                }
                append_ui_failure(if watchdog_label == EDIT_DIALOG_LABEL {
                    "edit-dialog-watchdog"
                } else {
                    "app-dialog-watchdog"
                });
                let _ = watchdog_app.emit_to(
                    tauri::EventTarget::webview("shell"),
                    timeout_event,
                    timeout_message,
                );
            }
        }
    });
    Ok(())
}

#[tauri::command]
async fn open_edit_column_dialog(
    app: AppHandle,
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<(), String> {
    if APP_DIALOG_OPEN
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("An Edit Column dialog is already open.".into());
    }
    let dialog_generation = APP_DIALOG_GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    let result = (|| {
        let (theme, column_exists) = {
            let state = state.lock().map_err(|_| "Layout state unavailable.")?;
            (
                state.theme.clone(),
                state.columns.iter().any(|column| column.id == id),
            )
        };
        if !column_exists {
            return Err("The selected column no longer exists.".to_owned());
        }
        let encoded_id: String = url::form_urlencoded::byte_serialize(id.as_bytes()).collect();
        let route = format!("edit-column-dialog.html?id={encoded_id}&theme={theme}");
        build_owned_dialog(
            &app,
            &window,
            EDIT_DIALOG_LABEL,
            route,
            "Edit column — Polydeck+",
            520.0,
            340.0,
            is_edit_column_document,
            "edit-dialog-error",
            "Edit Column could not finish initializing. Close this window and try again.",
            dialog_generation,
            native_window_theme(&theme),
        )
    })();
    if result.is_err() {
        APP_DIALOG_OPEN.store(false, Ordering::Release);
    }
    result
}

#[tauri::command]
fn get_edit_column_dialog_data(
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<EditColumnDialogData, String> {
    validate_edit_column_dialog(&webview)?;
    let state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let column = state
        .columns
        .iter()
        .find(|column| column.id == id)
        .ok_or_else(|| "The selected column no longer exists.".to_owned())?;
    Ok(EditColumnDialogData {
        id,
        title: column.title.clone(),
        url: column.url.clone(),
        theme: state.theme.clone(),
    })
}

#[tauri::command]
fn edit_column_dialog_ready(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    validate_edit_column_dialog(&webview)?;
    let dialog = app
        .get_webview_window(EDIT_DIALOG_LABEL)
        .ok_or("Edit Column dialog is unavailable.")?;
    let owner = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
    owner
        .set_enabled(false)
        .map_err(|error| error.to_string())?;
    if let Err(error) = dialog.show().and_then(|_| dialog.set_focus()) {
        let _ = owner.set_enabled(true);
        let _ = owner.set_focus();
        let _ = dialog.close();
        return Err(error.to_string());
    }
    Ok(())
}

#[tauri::command]
fn close_edit_column_dialog(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    validate_edit_column_dialog(&webview)?;
    let owner = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
    if let Some(dialog) = app.get_webview_window(EDIT_DIALOG_LABEL) {
        dialog.close().map_err(|error| error.to_string())?;
    } else {
        APP_DIALOG_OPEN.store(false, Ordering::Release);
    }
    owner.set_enabled(true).map_err(|error| error.to_string())?;
    let _ = owner.set_focus();
    Ok(())
}

#[tauri::command]
fn save_edit_column_dialog(
    app: AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
    title: String,
    url: String,
) -> Result<LayoutSnapshot, String> {
    validate_edit_column_dialog(&webview)?;
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 48 {
        return Err("Column titles must contain 1–48 characters.".into());
    }
    let current = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let column = state
            .columns
            .iter()
            .find(|column| column.id == id)
            .ok_or("The selected column no longer exists.")?;
        (
            column.url.clone(),
            column.kind.clone(),
            column.view_label.clone(),
        )
    };
    let review_mode = state
        .lock()
        .map_err(|_| "Layout state unavailable.")?
        .review_mode;
    let normalized_url = if current.1 == "rss" {
        validate_rss_url(&url)?
    } else {
        validate_column_url(&url, review_mode)?
    };
    if current.0 != normalized_url {
        if current.1 == "rss" {
            rss_runtime.reset_feed(&id, &normalized_url)?;
        } else {
            let workspace_window = app
                .get_window("workspace")
                .ok_or("Workspace window is unavailable.")?;
            native_views::navigate(
                &workspace_window,
                &current.2,
                Url::parse(&normalized_url).map_err(|_| "Invalid URL.")?,
            )?;
        }
    }
    let snapshot = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let index = find_column(&state, &id)?;
        state.columns[index].title = title.to_owned();
        state.columns[index].url = normalized_url;
        persist_state(&mut state)?;
        snapshot(&state)
    };
    let _ = app.emit_to(
        tauri::EventTarget::webview("shell"),
        "edit-column-saved",
        snapshot.clone(),
    );
    close_edit_column_dialog(app, webview)?;
    Ok(snapshot)
}

fn is_app_dialog_document(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/app-dialog.html"
}

fn app_dialog_label(kind: &str) -> Option<&'static str> {
    match kind {
        "add-column" => Some("app-dialog-add-column"),
        "workspaces" => Some("app-dialog-workspaces"),
        "profiles" => Some("app-dialog-profiles"),
        "settings" => Some("app-dialog-settings"),
        _ => None,
    }
}

#[tauri::command]
async fn open_app_dialog(
    app: AppHandle,
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    kind: String,
) -> Result<(), String> {
    if !matches!(
        kind.as_str(),
        "add-column" | "workspaces" | "profiles" | "settings"
    ) {
        return Err("Unknown dialog type.".into());
    }
    if APP_DIALOG_OPEN
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("Another Polydeck dialog is already open.".into());
    }
    let dialog_generation = APP_DIALOG_GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    let result = (|| {
        let theme = state
            .lock()
            .map_err(|_| "Layout state unavailable.")?
            .theme
            .clone();
        let (width, height, title) = match kind.as_str() {
            "add-column" => (520.0, 520.0, "Add column — Polydeck+"),
            "workspaces" => (560.0, 460.0, "Manage workspaces — Polydeck+"),
            "profiles" => (560.0, 520.0, "Manage profiles — Polydeck+"),
            _ => (520.0, 590.0, "Settings — Polydeck+"),
        };
        let label = app_dialog_label(&kind).ok_or("Unknown dialog type.")?;
        let route = format!("app-dialog.html?kind={kind}&theme={theme}");
        build_owned_dialog(
            &app,
            &window,
            label,
            route,
            title,
            width,
            height,
            is_app_dialog_document,
            "app-dialog-error",
            "This dialog could not finish loading. Close the window and try again.",
            dialog_generation,
            native_window_theme(&theme),
        )
    })();
    if result.is_err() {
        APP_DIALOG_OPEN.store(false, Ordering::Release);
    }
    result
}

fn validate_app_dialog(webview: &tauri::Webview) -> Result<String, String> {
    let url = webview.url().map_err(|error| error.to_string())?;
    if !is_app_dialog_document(&url) {
        return Err("The dialog document is not active.".into());
    }
    let kind = url
        .query_pairs()
        .find(|(key, _)| key == "kind")
        .map(|(_, value)| value.to_string())
        .ok_or("The dialog type is missing.")?;
    if app_dialog_label(&kind) != Some(webview.label()) {
        return Err("The active dialog does not match this view's capability scope.".into());
    }
    Ok(kind)
}

#[tauri::command]
fn app_dialog_ready(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    validate_app_dialog(&webview)?;
    let dialog = app
        .get_webview_window(webview.label())
        .ok_or("Dialog is unavailable.")?;
    let owner = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
    owner
        .set_enabled(false)
        .map_err(|error| error.to_string())?;
    if let Err(error) = dialog.show().and_then(|_| dialog.set_focus()) {
        let _ = owner.set_enabled(true);
        let _ = owner.set_focus();
        let _ = dialog.close();
        return Err(error.to_string());
    }
    Ok(())
}

#[tauri::command]
fn close_app_dialog(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    validate_app_dialog(&webview)?;
    if let Some(dialog) = app.get_webview_window(webview.label()) {
        dialog.close().map_err(|error| error.to_string())?;
    }
    if let Some(owner) = app.get_window("workspace") {
        let _ = owner.set_enabled(true);
        let _ = owner.set_focus();
    }
    Ok(())
}

#[tauri::command]
fn get_app_dialog_layout(
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<LayoutSnapshot, String> {
    validate_app_dialog(&webview)?;
    let state = state.lock().map_err(|_| "Layout state unavailable.")?;
    Ok(snapshot(&state))
}

async fn ensure_filter_engine(config_path: PathBuf) -> Result<(), String> {
    let runtime = adblock_filter::global();
    if runtime.has_engines() {
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(move || {
        adblock_filter::ensure_configured_engines(&config_path)
    })
    .await
    .map_err(|error| format!("Filter initialization task failed: {error}"))?
}

#[tauri::command]
async fn set_filtering_preferences(
    app: AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    preferences: workspace::FilterPreferences,
) -> Result<LayoutSnapshot, String> {
    if validate_app_dialog(&webview)? != "settings" {
        return Err("Filtering preferences are available only in Settings.".into());
    }
    adblock_filter::validate_preferences(&preferences)?;
    let (active_override, config_path) = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        (
            state
                .columns
                .iter()
                .any(|column| column.filter_policy == "enabled"),
            state.config_path.clone(),
        )
    };
    if preferences.block_ads || preferences.block_trackers || active_override {
        ensure_filter_engine(config_path.clone()).await?;
    }
    let runtime = adblock_filter::global();
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let previous = state.filtering.clone();
    state.filtering = preferences.clone();
    if let Err(error) = persist_state(&mut state) {
        state.filtering = previous;
        return Err(error);
    }
    let auto_update_enabled = preferences.auto_update_filter_lists;
    runtime.set_preferences(preferences)?;
    if auto_update_enabled {
        adblock_filter::start_auto_update_worker(&config_path);
    }
    adblock_filter::notify_auto_update_worker();
    let active_views = state
        .columns
        .iter()
        .filter(|column| column.kind == "website")
        .map(|column| column.view_label.clone())
        .collect::<Vec<_>>();
    let result = snapshot(&state);
    drop(state);
    if let Some(window) = app.get_window("workspace") {
        for label in active_views {
            if let Some(view) = window.get_webview(&label) {
                native_views::refresh_cosmetic_filter(&view, &label);
            }
        }
    }
    Ok(result)
}

#[tauri::command]
fn get_filter_metrics(
    webview: tauri::Webview,
) -> Result<adblock_filter::FilterMetricsSnapshot, String> {
    if validate_app_dialog(&webview)? != "settings" {
        return Err("Filter diagnostics are available only in Settings.".into());
    }
    Ok(adblock_filter::global().metrics())
}

#[tauri::command]
fn get_filter_list_status(
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<adblock_filter::FilterListStatus, String> {
    if validate_app_dialog(&webview)? != "settings" {
        return Err("Filter-list status is available only in Settings.".into());
    }
    let config_path = state
        .lock()
        .map_err(|_| "Layout state unavailable.")?
        .config_path
        .clone();
    Ok(adblock_filter::filter_list_status(&config_path))
}

#[tauri::command]
async fn update_filter_lists(
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<adblock_filter::FilterListStatus, String> {
    if validate_app_dialog(&webview)? != "settings" {
        return Err("Filter-list updates are available only in Settings.".into());
    }
    let config_path = state
        .lock()
        .map_err(|_| "Layout state unavailable.")?
        .config_path
        .clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        adblock_filter::update_filter_lists(&config_path)
    })
    .await
    .map_err(|error| format!("Filter-list update task failed: {error}"))??;
    adblock_filter::notify_auto_update_worker();
    Ok(status)
}

#[tauri::command]
async fn set_column_filter_policy(
    app: AppHandle,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    policy: String,
) -> Result<LayoutSnapshot, String> {
    if !matches!(policy.as_str(), "inherit" | "enabled" | "disabled") {
        return Err("Unknown column filtering policy.".into());
    }
    let (view_label, kind, url, config_path) = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let column = state
            .columns
            .iter()
            .find(|column| column.id == id)
            .ok_or("Column no longer exists.")?;
        (
            column.view_label.clone(),
            column.kind.clone(),
            column.url.clone(),
            state.config_path.clone(),
        )
    };
    if policy == "enabled" {
        ensure_filter_engine(config_path).await?;
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let index = find_column(&state, &id)?;
    let previous = state.columns[index].filter_policy.clone();
    state.columns[index].filter_policy = policy.clone();
    if let Err(error) = persist_state(&mut state) {
        state.columns[index].filter_policy = previous;
        return Err(error);
    }
    let external =
        kind == "website" && Url::parse(&url).is_ok_and(|target| !is_local_fixture(&target));
    if external {
        adblock_filter::global().set_view_policy(&view_label, &policy)?;
        if let Some(window) = app.get_window("workspace") {
            native_views::reload(&window, &view_label).map_err(|error| {
                format!("Policy saved, but the column could not reload: {error}")
            })?;
        }
    }
    Ok(snapshot(&state))
}

#[tauri::command]
fn add_filter_site_exception(
    app: AppHandle,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let (view_label, kind, stored_url) = {
        let state = state.lock().map_err(|_| "Layout state unavailable.")?;
        let column = state
            .columns
            .iter()
            .find(|column| column.id == id)
            .ok_or("Column no longer exists.")?;
        (
            column.view_label.clone(),
            column.kind.clone(),
            column.url.clone(),
        )
    };
    if kind != "website" {
        return Err("Site exceptions apply only to website columns.".into());
    }
    let url = app
        .get_window("workspace")
        .and_then(|window| native_views::current_url(&window, &view_label).ok())
        .unwrap_or_else(|| Url::parse(&stored_url).expect("validated workspace URL"));
    let origin = adblock_filter::canonical_origin(&url.origin().ascii_serialization())
        .ok_or("The current page does not have a safe HTTP(S) origin.")?;
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    if !state.filtering.site_exceptions.contains(&origin) {
        state.filtering.site_exceptions.push(origin);
        state.filtering.site_exceptions.sort();
        adblock_filter::validate_preferences(&state.filtering)?;
        if let Err(error) = persist_state(&mut state) {
            state
                .filtering
                .site_exceptions
                .retain(|entry| entry != &url.origin().ascii_serialization());
            return Err(error);
        }
        adblock_filter::global().set_preferences(state.filtering.clone())?;
    }
    let layout = snapshot(&state);
    drop(state);
    if let Some(window) = app.get_window("workspace") {
        native_views::reload(&window, &view_label).map_err(|error| {
            format!("Site exception saved, but the column could not reload: {error}")
        })?;
    }
    Ok(layout)
}

#[tauri::command]
fn get_app_dialog_profiles(
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
) -> Result<Vec<profile_catalog::BrowserProfile>, String> {
    let kind = validate_app_dialog(&webview)?;
    if !matches!(kind.as_str(), "add-column" | "profiles") {
        return Err("Profile listing is not available in this dialog.".into());
    }
    let state = state.lock().map_err(|_| "Layout state unavailable.")?;
    Ok(state.profiles.profiles.clone())
}

#[tauri::command]
fn create_app_dialog_profile(
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    name: String,
) -> Result<Vec<profile_catalog::BrowserProfile>, String> {
    if validate_app_dialog(&webview)? != "profiles" {
        return Err("Profile creation is limited to profile management.".into());
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let mut catalog = state.profiles.clone();
    catalog.create(&name)?;
    profile_catalog::save(&state.profile_catalog_path, &catalog)?;
    state.profiles = catalog;
    Ok(state.profiles.profiles.clone())
}

#[tauri::command]
fn rename_app_dialog_profile(
    webview: tauri::Webview,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    name: String,
) -> Result<Vec<profile_catalog::BrowserProfile>, String> {
    if validate_app_dialog(&webview)? != "profiles" {
        return Err("Profile editing is limited to profile management.".into());
    }
    let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
    let mut catalog = state.profiles.clone();
    catalog.rename(&id, &name)?;
    profile_catalog::save(&state.profile_catalog_path, &catalog)?;
    state.profiles = catalog;
    Ok(state.profiles.profiles.clone())
}

#[tauri::command]
fn set_toolbar_visibility(
    app: AppHandle,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    visible: bool,
) -> Result<LayoutSnapshot, String> {
    let window = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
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
        reveal_column(&mut state, &id);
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

fn reveal_column(state: &mut LayoutState, id: &str) {
    if state.focused_id.is_some() || state.viewport_width < NARROW_WIDTH {
        return;
    }
    let (geometry, viewport) = calculate_geometry(state);
    let Some(item) = geometry.iter().find(|item| item.id == id) else {
        return;
    };
    let left = item.x;
    let right = left + item.width;
    let next = if left < 0.0 {
        viewport.offset + left
    } else if right > viewport.viewport_width {
        viewport.offset + right - viewport.viewport_width
    } else {
        viewport.offset
    };
    if (next - viewport.offset).abs() > f64::EPSILON {
        set_viewport_offset(state, next);
    }
}

#[tauri::command]
fn get_column_defaults(kind: String) -> Result<ColumnDefaults, String> {
    column_defaults_for(&kind)
}

#[tauri::command]
async fn add_column(
    app: AppHandle,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    kind: String,
    url: String,
    title: String,
    profile_id: String,
) -> Result<LayoutSnapshot, String> {
    let window = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
    if kind == "rss" {
        return Err("RSS/Atom columns are temporarily unavailable pending essential D6 runtime security and lifecycle checks.".into());
    }
    let is_rss = kind == "rss";
    if !matches!(kind.as_str(), "website" | "rss") {
        return Err("Choose Website or RSS/Atom.".into());
    }
    let review_mode = state
        .lock()
        .map_err(|_| "Layout state unavailable.")?
        .review_mode;
    let url = if is_rss {
        validate_rss_url(&url)?
    } else {
        validate_column_url(&url, review_mode)?
    };
    let title = validate_column_title(&title)?;
    if is_rss {
        if profile_id != profile_catalog::DEFAULT_PROFILE_ID {
            return Err(
                "RSS columns use the local reader and do not assign a website profile.".into(),
            );
        }
    } else {
        validate_column_profile(&profile_id)?;
        let catalog = state
            .lock()
            .map_err(|_| "Layout state unavailable.")?
            .profiles
            .clone();
        if !catalog
            .profiles
            .iter()
            .any(|profile| profile.id == profile_id)
        {
            return Err("Choose an existing browser profile.".into());
        }
    }
    let root = profile_root()?;
    let (new_column, previous_widths) = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        if state.columns.len() >= column_limit(&state) {
            return Err(format!(
                "Column capacity reached ({}/{}).",
                state.columns.len(),
                column_limit(&state)
            ));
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
        if state.review_mode && !is_rss {
            column.id = next_review_column_id(&state);
        }
        prepare_rss_generation(&mut column, rss_runtime.inner())?;
        (column, previous_widths)
    };
    let (theme, darken) = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        (state.theme.clone(), state.darken_website_content)
    };
    if let Err(error) = create_column_view(&window, &new_column, &root, &theme, darken) {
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
    let selected = state.selected_id.clone();
    reveal_column(&mut state, &selected);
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
        if state.columns.len() >= column_limit(&state) {
            return Err(format!(
                "Column capacity reached ({}/{}).",
                state.columns.len(),
                column_limit(&state)
            ));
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
        if state.review_mode && duplicate.kind == "website" {
            duplicate.id = next_review_column_id(&state);
        }
        if source.kind == "rss" {
            rss_runtime.copy_cache(&source.id, &duplicate.id, &source.url)?;
            prepare_rss_generation(&mut duplicate, rss_runtime.inner())?;
        }
        duplicate
    };
    let (theme, darken) = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        (state.theme.clone(), state.darken_website_content)
    };
    create_column_view(&window, &duplicate, &root, &theme, darken)
        .map_err(|error| error.to_string())?;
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
    let selected = state.selected_id.clone();
    reveal_column(&mut state, &selected);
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
    state
        .lock()
        .map_err(|_| "Workspace state is unavailable.")?
        .rewind
        .cancel_if_target(&id, "target-column-removed");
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
    if state.closed_columns.len() > column_limit(&state) {
        state.closed_columns.remove(0);
    }
    if state.selected_id == id {
        state.selected_id = state.columns[index.min(state.columns.len() - 1)].id.clone();
    }
    if state.focused_id.as_deref() == Some(&id) {
        state.focused_id = None;
    }
    if state.horizontal_viewport.anchor_column_id.as_deref() == Some(&id) {
        state.horizontal_viewport = workspace::HorizontalViewport::default();
    }
    let selected = state.selected_id.clone();
    reveal_column(&mut state, &selected);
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
        if state.columns.len() >= column_limit(&state) {
            return Err(format!(
                "Column capacity reached ({}/{}); close a column before restoring another.",
                state.columns.len(),
                column_limit(&state)
            ));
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
    let (theme, darken) = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        (state.theme.clone(), state.darken_website_content)
    };
    if let Err(error) = create_column_view(&window, &column, &root, &theme, darken) {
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
    let selected = state.selected_id.clone();
    reveal_column(&mut state, &selected);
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
    let (geometry, _) = calculate_geometry(&state);
    let pair = state.columns[boundary].width + state.columns[boundary + 1].width;
    let pair_pixels = (geometry[boundary].width + geometry[boundary + 1].width).max(1.0);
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
fn navigate_history(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
    action: String,
) -> Result<(), String> {
    let (label, kind, rewind) = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        let column = &state.columns[find_column(&state, &id)?];
        (
            column.view_label.clone(),
            column.kind.clone(),
            state.rewind.clone(),
        )
    };
    rewind.cancel_if_target(&id, "user-navigation");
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
    app: AppHandle,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    id: String,
    profile_id: String,
) -> Result<LayoutSnapshot, String> {
    native_views::profile_identifier(&profile_id)?;
    let profiles = state
        .lock()
        .map_err(|_| "Layout state unavailable.")?
        .profiles
        .clone();
    if !profiles
        .profiles
        .iter()
        .any(|profile| profile.id == profile_id)
    {
        return Err("Choose an existing browser profile.".into());
    }
    let window = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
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
    state
        .lock()
        .map_err(|_| "Workspace state is unavailable.")?
        .rewind
        .cancel_if_target(&id, "profile-replaced");
    let current = native_views::current_url(&window, &old_label)
        .map(|url| url.to_string())
        .unwrap_or(replacement.url.clone());
    if let Ok(url) = Url::parse(&current) {
        replacement.url = url.to_string();
    }
    let (theme, darken) = {
        let state = state
            .lock()
            .map_err(|_| "Layout state unavailable.".to_owned())?;
        (state.theme.clone(), state.darken_website_content)
    };
    create_column_view(&window, &replacement, &root, &theme, darken)
        .map_err(|error| error.to_string())?;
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
    if let Ok(layout) = state.lock() {
        layout.rewind.cancel("workspace-switch");
    }
    let (target, old, theme, darken) = {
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
        (
            columns,
            old,
            state.theme.clone(),
            state.darken_website_content,
        )
    };
    let mut target = target;
    for column in &mut target {
        prepare_rss_generation(column, rss_runtime)?;
    }
    let mut created: Vec<(String, String, bool)> = Vec::new();
    for column in &target {
        if let Err(error) = create_column_view(window, column, root, &theme, darken) {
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
    state.horizontal_viewport = state
        .workspaces
        .iter()
        .find(|workspace| workspace.id == id)
        .map(|workspace| workspace.horizontal_viewport.clone())
        .unwrap_or_default();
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
    app: AppHandle,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    theme: String,
) -> Result<LayoutSnapshot, String> {
    let window = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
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
    let native_theme = native_window_theme(&result.theme);
    if let Err(error) = window.set_theme(native_theme) {
        eprintln!("Could not apply the workspace native window theme: {error}");
    }
    for owned_window in app.webview_windows().into_values() {
        if let Err(error) = owned_window.set_theme(native_theme) {
            eprintln!(
                "Could not apply the native {0:?} window theme: {error}",
                result.theme
            );
        }
    }
    if let Ok(current) = state.lock() {
        apply_active_website_appearance(&window, &current, window.theme().ok());
    }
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
fn set_darken_website_content(
    window: Window,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    enabled: bool,
) -> Result<LayoutSnapshot, String> {
    let result = {
        let mut state = state.lock().map_err(|_| "Layout state unavailable.")?;
        state.darken_website_content = enabled;
        persist_state(&mut state)?;
        snapshot(&state)
    };
    if let Ok(current) = state.lock() {
        apply_active_website_appearance(&window, &current, window.theme().ok());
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
            filter_policy: selected.filter_policy,
        }],
        selected_id: column_id,
        horizontal_viewport: workspace::HorizontalViewport::default(),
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
    copy.horizontal_viewport = workspace::HorizontalViewport::default();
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
    app: AppHandle,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let window = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
    let root = profile_root()?;
    switch_workspace_views(&window, state.inner(), &id, &root, rss_runtime.inner())
}

#[tauri::command]
async fn delete_workspace(
    app: AppHandle,
    state: tauri::State<'_, Arc<Mutex<LayoutState>>>,
    rss_runtime: tauri::State<'_, Arc<rss::RssRuntime>>,
    id: String,
) -> Result<LayoutSnapshot, String> {
    let window = app
        .get_window("workspace")
        .ok_or("Workspace window is unavailable.")?;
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
    let Some(path) = diagnostics_root() else {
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

fn diagnostics_root() -> Option<PathBuf> {
    let args = std::env::args_os().collect::<Vec<_>>();
    args.windows(2)
        .find(|pair| pair[0] == "--phase-d-test-diagnostics-root")
        .map(|pair| PathBuf::from(pair[1].clone()))
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|local| {
                PathBuf::from(local)
                    .join("PolydeckPlus")
                    .join("phase-c")
                    .join("diagnostics")
            })
        })
}

pub(crate) fn record_startup_page_load(label: &str, event: tauri::webview::PageLoadEvent) {
    startup_diagnostics::StartupDiagnostics::record_page_load(label, event);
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
    let startup_began = Instant::now();
    if run_dns_helper() {
        return;
    }
    let args = std::env::args().collect::<Vec<_>>();
    let review_mode = review_mode_enabled();
    if review_mode {
        for flag in [
            "--phase-d-test-config-root",
            PROFILE_ROOT_ARG,
            "--phase-d-test-rss-cache-root",
            "--phase-d-test-diagnostics-root",
        ] {
            if argument_path(flag).is_none() {
                eprintln!(
                    "F4.2D review requires explicit disposable roots for config, profiles, RSS cache, and diagnostics."
                );
                return;
            }
        }
        if args
            .iter()
            .any(|arg| arg == "--phase-c-external-profile-probe")
            || is_external_profile_probe_binary()
        {
            eprintln!("F4.2D review cannot run with an external-profile probe.");
            return;
        }
        if let Err(error) = validate_review_roots() {
            eprintln!("F4.2D review roots were rejected: {error}");
            return;
        }
    }
    if let Some(root) = diagnostics_root() {
        startup_diagnostics::StartupDiagnostics::install(root, startup_began);
        startup_diagnostics::StartupDiagnostics::record_marker("process-start");
    }
    let initial_count = if review_mode {
        match review_initial_column_count(&args) {
            Ok(count) => count,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        }
    } else {
        args.windows(2)
            .find(|pair| pair[0] == "--phase-c-native-views")
            .and_then(|pair| pair[1].parse::<usize>().ok())
            .filter(|count| (1..=workspace::DEFAULT_COLUMNS_PER_VIEWPORT).contains(count))
            .unwrap_or(workspace::DEFAULT_COLUMNS)
    };
    let window_width = args
        .windows(2)
        .find(|pair| pair[0] == "--phase-d1-window-width")
        .and_then(|pair| pair[1].parse::<f64>().ok())
        .filter(|width| (600.0..=1200.0).contains(width))
        .unwrap_or(1200.0);
    let config_path = workspace::config_path().expect("workspace configuration path");
    #[cfg(windows)]
    let window_state_dir = config_path
        .parent()
        .expect("workspace config directory")
        .to_path_buf();
    let profile_root_started = Instant::now();
    let profile_root = profile_root().expect("browser profile root");
    startup_diagnostics::StartupDiagnostics::record_stage(
        "browser-profile-root-ready",
        profile_root_started.elapsed(),
        None,
    );
    let instance_guard_started = Instant::now();
    let _instance_guard = match instance_guard::InstanceGuard::acquire(&config_path, &profile_root)
    {
        Ok(guard) => guard,
        Err(instance_guard::GuardError::AlreadyInUse) => {
            instance_guard::show_already_in_use_notice();
            return;
        }
        Err(error) => {
            eprintln!("Could not protect the workspace/profile from another instance: {error:?}");
            return;
        }
    };
    startup_diagnostics::StartupDiagnostics::record_stage(
        "instance-locks-acquired",
        instance_guard_started.elapsed(),
        None,
    );
    // Catalog initialization and legacy-label migration write local JSON, so
    // do them only after this process owns the shared config/profile lock.
    let profile_catalog_path =
        profile_catalog::path_for_config(&config_path).expect("browser profile catalog path");
    let profiles = match profile_catalog::load(&profile_catalog_path) {
        Ok(profiles) => profiles,
        Err(error) => {
            eprintln!(
                "Browser profile catalog could not be loaded; the Default profile remains available in memory: {error}"
            );
            profile_catalog::ProfileCatalog::default()
        }
    };
    let route = if external_profile_probe_enabled() {
        "https://example.com/".to_owned()
    } else {
        "https://tauri.localhost/site-probe.html".to_owned()
    };
    let default_columns = (0..initial_count)
        .map(|index| {
            let title = if review_mode {
                format!("Synthetic fixture {}/8", index + 1)
            } else {
                match index {
                    0 => "Bluesky",
                    1 => "Bluesky list",
                    2 => "Reddit home",
                    _ => "Subreddit",
                }
                .to_owned()
            };
            let mut column = initial_column(
                (index + 1) as u64,
                index,
                route.clone(),
                &title,
                profile_catalog::DEFAULT_PROFILE_ID,
                1.0 / initial_count as f64,
            );
            if review_mode {
                column.id = format!("review-column-{}", index + 1);
            }
            column
        })
        .collect::<Vec<_>>();
    let default_id = if review_mode {
        "workspace-f4-review"
    } else {
        "workspace-personal"
    }
    .to_owned();
    let default_name = if review_mode {
        "F4.2D Review"
    } else {
        "Personal"
    };
    let default_selected_id = if review_mode {
        "review-column-1"
    } else {
        "column-1"
    };
    let default_workspace = workspace_from_layout(
        default_id.clone(),
        default_name.into(),
        &default_columns,
        default_selected_id,
        &workspace::HorizontalViewport::default(),
    );
    let config_load_started = Instant::now();
    let mut workspaces = vec![default_workspace];
    let mut active_workspace_id = default_id.clone();
    let mut theme = "system".to_owned();
    let mut darken_website_content = true;
    let mut toolbar_visible = true;
    let mut filtering = workspace::FilterPreferences::default();
    let mut theme_migration_pending = true;
    let mut columns = default_columns;
    let mut selected_id = default_selected_id.to_owned();
    let mut recovery_notice = None;
    match workspace::load_with_column_limit(&config_path, column_limit_for_mode(review_mode)) {
        Ok(config) => {
            theme = config.theme;
            darken_website_content = config.darken_website_content;
            toolbar_visible = config.toolbar_visible;
            filtering = config.filtering;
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
    startup_diagnostics::StartupDiagnostics::record_stage(
        "workspace-config-load-and-recovery",
        config_load_started.elapsed(),
        None,
    );
    if review_mode {
        if let Err(error) = write_review_manifest(
            config_path.parent().expect("configuration path has parent"),
            &profile_root,
            argument_path("--phase-d-test-rss-cache-root")
                .as_deref()
                .expect("validated disposable cache root"),
            diagnostics_root()
                .as_deref()
                .expect("validated disposable diagnostics root"),
            &columns,
        ) {
            eprintln!("Could not write isolated review manifest: {error}");
            return;
        }
    }
    let horizontal_viewport = workspaces
        .iter()
        .find(|workspace| workspace.id == active_workspace_id)
        .map(|workspace| workspace.horizontal_viewport.clone())
        .unwrap_or_default();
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
        darken_website_content,
        toolbar_visible,
        filtering,
        theme_migration_pending,
        config_path: config_path.clone(),
        profile_catalog_path,
        profiles,
        recovery_notice,
        horizontal_viewport,
        rewind: Arc::new(feed_rewind::RewindRuntime::new()),
        viewport_width: window_width,
        scale_factor: 1.0,
        review_mode,
    }));
    let filter_runtime = adblock_filter::global();
    let (filtering, active_filter_enabled) = {
        let state = state.lock().expect("workspace state");
        (
            state.filtering.clone(),
            state
                .columns
                .iter()
                .any(|column| column.filter_policy == "enabled"),
        )
    };
    filter_runtime
        .set_preferences(filtering.clone())
        .unwrap_or_else(|error| eprintln!("Filtering settings were rejected: {error}"));
    if filtering.block_ads || filtering.block_trackers || active_filter_enabled {
        let started = Instant::now();
        match adblock_filter::compile_configured_engines(&config_path) {
            Ok((engines, _status)) => {
                let _ = adblock_filter::install_engines_serialized(engines);
            }
            Err(_) => {
                if let Ok(mut state) = state.lock() {
                    state.recovery_notice = Some(
                        "Local network filtering could not initialize; requests are currently allowed.".into(),
                    );
                }
            }
        }
        startup_diagnostics::StartupDiagnostics::record_stage(
            "network-filter-engine-initialization",
            started.elapsed(),
            None,
        );
    }
    let rss_runtime = Arc::new(rss::RssRuntime::new(
        rss_cache_root().expect("RSS cache path"),
    ));
    {
        let mut layout = state.lock().expect("workspace state");
        for column in &mut layout.columns {
            prepare_rss_generation(column, &rss_runtime).expect("RSS reader initialization");
        }
    }
    let startup_views = state
        .lock()
        .expect("workspace state")
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| column.kind == "website")
        .map(|(index, column)| (column.view_label.clone(), index + 1, "website"))
        .collect::<Vec<_>>();
    startup_diagnostics::StartupDiagnostics::set_initial_views(startup_views);
    shutdown_trace("startup");

    tauri::Builder::default()
        .manage(state.clone())
        .manage(rss_runtime.clone())
        .invoke_handler(tauri::generate_handler![
            shell_probe,
            get_layout,
            record_ui_failure,
            record_column_location,
            record_review_horizontal_trace,
            open_column_menu,
            start_feed_rewind,
            cancel_feed_rewind,
            open_workspace_menu,
            open_edit_column_dialog,
            get_edit_column_dialog_data,
            edit_column_dialog_ready,
            close_edit_column_dialog,
            save_edit_column_dialog,
            open_app_dialog,
            app_dialog_ready,
            close_app_dialog,
            get_app_dialog_layout,
            get_app_dialog_profiles,
            create_app_dialog_profile,
            rename_app_dialog_profile,
            set_toolbar_visibility,
            set_darken_website_content,
            set_filtering_preferences,
            get_filter_metrics,
            get_filter_list_status,
            update_filter_lists,
            set_column_filter_policy,
            add_filter_site_exception,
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
            set_horizontal_viewport,
            equalize_columns,
            equalize_boundary,
            set_focus_mode,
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
        .on_menu_event(|app, event| {
            if let Some(action) = parse_column_menu_action(event.id().0.as_str()) {
                let state = app.state::<Arc<Mutex<LayoutState>>>();
                let exists = state
                    .lock()
                    .map(|state| {
                        state
                            .columns
                            .iter()
                            .any(|column| column.id == action.column_id)
                    })
                    .unwrap_or(false);
                if exists {
                    if app
                        .emit_to(
                            tauri::EventTarget::webview("shell"),
                            "native-column-menu-action",
                            action,
                        )
                        .is_err()
                    {
                        append_ui_failure("native-column-menu-dispatch");
                    }
                }
            } else if let Some(action) = parse_workspace_menu_action(event.id().0.as_str()) {
                if app
                    .emit_to(
                        tauri::EventTarget::webview("shell"),
                        "native-workspace-menu-action",
                        action,
                    )
                    .is_err()
                {
                    append_ui_failure("native-workspace-menu-dispatch");
                }
            } else if let Some(action) = parse_workspace_select_action(event.id().0.as_str()) {
                let state = app.state::<Arc<Mutex<LayoutState>>>();
                let exists = state
                    .lock()
                    .map(|state| {
                        state
                            .workspaces
                            .iter()
                            .any(|workspace| workspace.id == action.workspace_id)
                    })
                    .unwrap_or(false);
                if exists {
                    if app
                        .emit_to(
                            tauri::EventTarget::webview("shell"),
                            "native-workspace-select-action",
                            action,
                        )
                        .is_err()
                    {
                        append_ui_failure("native-workspace-select-dispatch");
                    }
                }
            }
        })
        .setup(move |app| {
            let root = profile_root.clone();
            let window_started = Instant::now();
            #[cfg(windows)]
            let saved_window_state = window_state::load_if_present(&window_state_dir);
            let window = WindowBuilder::new(app, "workspace")
                .title(if review_mode {
                    "Polydeck+ — F4.2D Review"
                } else {
                    "Polydeck+"
                })
                .icon(tauri::image::Image::new(
                    include_bytes!("../icons/icon_32.rgba"),
                    32,
                    32,
                ))?
                .inner_size(window_width, 740.0)
                .center()
                .build()?;
            #[cfg(windows)]
            let initial_window_state = if let Some(saved) = saved_window_state {
                match window_state::restore(&window, saved) {
                    Ok(state) => state,
                    Err(error) => {
                        eprintln!("Could not restore the saved window geometry: {error}");
                        capture_initial_window_state(&window)
                    }
                }
            } else {
                capture_initial_window_state(&window)
            };
            let initial_theme = state
                .lock()
                .map_err(|_| std::io::Error::other("workspace state unavailable"))?
                .theme
                .clone();
            if let Err(error) = window.set_theme(native_window_theme(&initial_theme)) {
                eprintln!("Could not apply the initial native window theme: {error}");
            }
            let rewind_runtime = state
                .lock()
                .map_err(|_| std::io::Error::other("workspace state unavailable"))?
                .rewind
                .clone();
            if let Some(root) = diagnostics_root() {
                rewind_runtime.set_diagnostics_path(root.join("feed-rewind.log"));
            }
            #[cfg(windows)]
            {
                let icon_cache = if std::env::args_os()
                    .any(|argument| argument == "--phase-d-test-diagnostics-root")
                {
                    diagnostics_root()
                        .map(|root| root.join("cache"))
                        .ok_or_else(|| std::io::Error::other("test diagnostics root unavailable"))
                } else {
                    app.path().app_cache_dir().map_err(std::io::Error::other)
                };
                match icon_cache.and_then(|cache| {
                    feed_rewind::ensure_icon(&cache).map_err(std::io::Error::other)
                }) {
                    Ok(icon) => {
                        if let Err(error) = rewind_runtime.initialize_overlay(&window, &icon) {
                            eprintln!("Feed Rewind overlay unavailable: {error}");
                            append_ui_failure("rewind-overlay-init");
                        }
                    }
                    Err(error) => {
                        eprintln!("Feed Rewind asset unavailable: {error}");
                        append_ui_failure("rewind-overlay-init");
                    }
                }
            }
            {
                let physical = window.inner_size()?;
                let scale = window.scale_factor()?;
                let mut layout = state
                    .lock()
                    .map_err(|_| std::io::Error::other("layout state unavailable"))?;
                layout.viewport_width = physical.to_logical::<f64>(scale).width.max(1.0);
                layout.scale_factor = scale;
            }
            startup_diagnostics::StartupDiagnostics::record_stage(
                "native-window-created",
                window_started.elapsed(),
                None,
            );
            let shell_started = Instant::now();
            native_views::create_shell(&window, window_width, SHELL_HEIGHT)?;
            startup_diagnostics::StartupDiagnostics::record_stage(
                "shell-webview-initialized",
                shell_started.elapsed(),
                None,
            );
            let (columns, theme, darken) = {
                let state = state
                    .lock()
                    .map_err(|_| std::io::Error::other("layout state unavailable"))?;
                (
                    state.columns.clone(),
                    state.theme.clone(),
                    state.darken_website_content,
                )
            };
            for (index, column) in columns.iter().enumerate() {
                let view_started = Instant::now();
                create_column_view(&window, column, &root, &theme, darken)?;
                if column.kind == "website" {
                    startup_diagnostics::StartupDiagnostics::record_stage(
                        "website-webview-initialized",
                        view_started.elapsed(),
                        Some((index + 1, "website")),
                    );
                }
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
            let resize_app = app.handle().clone();
            let rewind_for_window_events = rewind_runtime.clone();
            #[cfg(windows)]
            let saved_geometry = Arc::new(Mutex::new(initial_window_state));
            #[cfg(windows)]
            let saved_geometry_for_events = Arc::clone(&saved_geometry);
            #[cfg(windows)]
            let window_state_dir_for_events = window_state_dir.clone();
            window.on_window_event(move |event| {
                if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                    shutdown_trace("window-close-requested");
                    rewind_for_window_events.cancel("application-shutdown");
                }
                #[cfg(windows)]
                if matches!(
                    event,
                    tauri::WindowEvent::Resized(_)
                        | tauri::WindowEvent::Moved(_)
                        | tauri::WindowEvent::CloseRequested { .. }
                ) {
                    persist_window_geometry(
                        &resize_window,
                        &saved_geometry_for_events,
                        &window_state_dir_for_events,
                    );
                }
                if let tauri::WindowEvent::ThemeChanged(theme) = event {
                    if let Ok(layout_state) = resize_state.lock() {
                        apply_active_website_appearance(
                            &resize_window,
                            &layout_state,
                            Some(*theme),
                        );
                    }
                }
                if matches!(
                    event,
                    tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_)
                ) {
                    if let Ok(mut layout_state) = resize_state.lock() {
                        if let (Ok(physical), Ok(scale)) =
                            (resize_window.inner_size(), resize_window.scale_factor())
                        {
                            layout_state.viewport_width =
                                physical.to_logical::<f64>(scale).width.max(1.0);
                            layout_state.scale_factor = scale;
                        }
                        if let Err(error) = apply_layout(&resize_window, &layout_state) {
                            eprintln!("resize layout failed: {error}");
                        } else {
                            let _ = resize_app.emit_to(
                                tauri::EventTarget::webview("shell"),
                                "workspace-size-changed",
                                snapshot(&layout_state),
                            );
                        }
                    }
                }
            });
            let layout = state
                .lock()
                .map_err(|_| std::io::Error::other("layout state unavailable"))?
                .clone();
            let geometry_started = Instant::now();
            apply_layout(&window, &layout)?;
            startup_diagnostics::StartupDiagnostics::record_stage(
                "initial-geometry-applied",
                geometry_started.elapsed(),
                None,
            );
            startup_diagnostics::StartupDiagnostics::record_marker("native-views-ready");
            startup_diagnostics::StartupDiagnostics::flush();
            shutdown_trace(&format!(
                "setup-complete native-site-views={}",
                layout.columns.len()
            ));
            let (auto_update_enabled, updater_config_path) = {
                let current = state
                    .lock()
                    .map_err(|_| std::io::Error::other("layout state unavailable"))?;
                (
                    current.filtering.auto_update_filter_lists,
                    current.config_path.clone(),
                )
            };
            if auto_update_enabled {
                adblock_filter::start_auto_update_worker(&updater_config_path);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Polydeck+ D2 PoC failed to initialize")
        .run(|app_handle, event| match event {
            tauri::RunEvent::ExitRequested { code, .. } => {
                shutdown_trace(&format!("exit-requested code={code:?}"))
            }
            tauri::RunEvent::Exit => {
                shutdown_trace("run-exit");
                if let Some(state) = app_handle.try_state::<Arc<Mutex<LayoutState>>>() {
                    if let Ok(layout) = state.lock() {
                        layout.rewind.shutdown();
                    }
                }
            }
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_diagnostics_accept_only_fixed_surface_codes() {
        for allowed in [
            "workspace-menu",
            "column-menu",
            "dialog-open",
            "edit-dialog-open",
            "dialog-initialize",
            "edit-dialog-initialize",
            "workspace-select",
            "native-workspace-menu-dispatch",
            "native-column-menu-dispatch",
            "native-workspace-select-dispatch",
            "app-dialog-watchdog",
            "edit-dialog-watchdog",
            "rewind-overlay-init",
        ] {
            assert!(ui_failure_surface_is_allowed(allowed));
        }
        assert!(!ui_failure_surface_is_allowed(
            "https://example.com/private"
        ));
        assert!(!ui_failure_surface_is_allowed("workspace-name-personal"));
    }

    #[test]
    fn native_column_menu_events_accept_only_allowlisted_actions_and_profiles() {
        let action = parse_column_menu_action("polydeck-column-menu|column-7|profile|isolated")
            .expect("valid profile action");
        assert_eq!(action.column_id, "column-7");
        assert_eq!(action.action, "profile");
        assert_eq!(action.value.as_deref(), Some("isolated"));
        assert!(parse_column_menu_action("polydeck-column-menu|column-7|close").is_some());
        assert!(parse_column_menu_action("polydeck-column-menu|column-7|rewind|soft").is_some());
        assert!(parse_column_menu_action("polydeck-column-menu|column-7|rewind|extreme").is_some());
        assert!(parse_column_menu_action("polydeck-column-menu|column-7|rewind-cancel").is_some());
        assert!(
            parse_column_menu_action("polydeck-column-menu|column-7|rewind|arbitrary").is_none()
        );
        assert_eq!(
            parse_column_menu_action("polydeck-column-menu|column-7|filter-policy|disabled")
                .unwrap()
                .value
                .as_deref(),
            Some("disabled")
        );
        assert!(
            parse_column_menu_action("polydeck-column-menu|column-7|filter-policy|remote")
                .is_none()
        );
        assert!(parse_column_menu_action("polydeck-column-menu|column-7|allow-site").is_some());
        assert!(parse_column_menu_action("polydeck-column-menu|column-7|close|extra").is_none());
        assert!(
            parse_column_menu_action("polydeck-column-menu|column-7|profile|custom-123abc-1")
                .is_some()
        );
        assert!(parse_column_menu_action("polydeck-column-menu|column-7|profile|other").is_none());
        assert!(parse_column_menu_action("polydeck-column-menu|column|remote-shell").is_none());
        assert!(parse_column_menu_action("polydeck-column-menu|../config|close").is_none());
    }
    #[test]
    fn toolbar_menu_events_accept_only_declared_actions() {
        assert!(parse_workspace_menu_action("polydeck-workspace-menu|manage").is_some());
        assert!(parse_workspace_menu_action("polydeck-workspace-menu|settings").is_none());
        assert!(parse_workspace_menu_action("polydeck-workspace-menu|delete-config").is_none());
        assert!(parse_workspace_menu_action("polydeck-workspace-menu|manage|extra").is_none());
        assert_eq!(
            parse_workspace_select_action("polydeck-workspace-select|workspace-12")
                .unwrap()
                .workspace_id,
            "workspace-12"
        );
        assert!(parse_workspace_select_action("polydeck-workspace-select|../config").is_none());
    }
    #[test]
    fn edit_dialog_navigation_is_limited_to_its_bundled_local_document() {
        assert!(is_edit_column_document(
            &Url::parse("https://tauri.localhost/edit-column-dialog.html?id=column-1&theme=dark")
                .unwrap()
        ));
        assert!(!is_edit_column_document(
            &Url::parse("https://example.com/edit-column-dialog.html").unwrap()
        ));
        assert!(!is_edit_column_document(
            &Url::parse("https://tauri.localhost/settings-action?action=close").unwrap()
        ));
        assert!(!is_edit_column_document(
            &Url::parse("http://tauri.localhost/edit-column-dialog.html").unwrap()
        ));
    }
    #[test]
    fn app_dialog_navigation_is_limited_to_the_bundled_local_document() {
        assert!(is_app_dialog_document(
            &Url::parse("https://tauri.localhost/app-dialog.html?kind=settings").unwrap()
        ));
        assert!(!is_app_dialog_document(
            &Url::parse("https://example.com/app-dialog.html").unwrap()
        ));
        assert!(!is_app_dialog_document(
            &Url::parse("https://tauri.localhost/settings-action").unwrap()
        ));
        assert!(!is_app_dialog_document(
            &Url::parse("http://tauri.localhost/app-dialog.html").unwrap()
        ));
    }

    #[test]
    fn each_app_dialog_kind_has_its_own_capability_label() {
        let labels = ["add-column", "workspaces", "profiles", "settings"]
            .map(|kind| app_dialog_label(kind).unwrap());
        let unique: std::collections::HashSet<_> = labels.into_iter().collect();
        assert_eq!(unique.len(), 4);
        assert!(app_dialog_label("unknown").is_none());
        assert_ne!(app_dialog_label("profiles"), app_dialog_label("settings"));
    }
    fn fixture_column(id: &str) -> Column {
        Column {
            id: id.into(),
            title: id.into(),
            url: "https://example.com/".into(),
            width: 1.0,
            profile_id: "shared".into(),
            kind: "website".into(),
            refresh_minutes: None,
            filter_policy: "inherit".into(),
            article_active: false,
            view_label: id.into(),
            article_view_label: format!("article-{id}"),
            rss_generation: 0,
            navigation_generation: new_navigation_generation(),
            document_ready: new_document_ready(),
        }
    }

    fn geometry_fixture(count: usize, viewport_width: f64, scale_factor: f64) -> LayoutState {
        let columns = (0..count)
            .map(|index| {
                let mut column = fixture_column(&format!("column-{}", index + 1));
                column.width = 1.0 / count as f64;
                column
            })
            .collect::<Vec<_>>();
        let saved = columns
            .iter()
            .map(|column| workspace::SavedColumn {
                id: column.id.clone(),
                title: column.title.clone(),
                url: column.url.clone(),
                width: column.width,
                profile_id: column.profile_id.clone(),
                kind: column.kind.clone(),
                refresh_minutes: None,
                filter_policy: column.filter_policy.clone(),
            })
            .collect::<Vec<_>>();
        let selected_id = columns[0].id.clone();
        LayoutState {
            columns,
            closed_columns: Vec::new(),
            selected_id: selected_id.clone(),
            focused_id: None,
            next_id: 1,
            next_view_id: 1,
            workspaces: vec![workspace::Workspace {
                id: "ws-1".into(),
                name: "Test".into(),
                columns: saved,
                selected_id,
                horizontal_viewport: workspace::HorizontalViewport::default(),
            }],
            active_workspace_id: "ws-1".into(),
            theme: "system".into(),
            darken_website_content: true,
            toolbar_visible: true,
            filtering: workspace::FilterPreferences::default(),
            theme_migration_pending: false,
            config_path: PathBuf::new(),
            profile_catalog_path: PathBuf::new(),
            profiles: profile_catalog::ProfileCatalog::default(),
            recovery_notice: None,
            horizontal_viewport: workspace::HorizontalViewport::default(),
            rewind: Arc::new(feed_rewind::RewindRuntime::new()),
            viewport_width,
            scale_factor,
            review_mode: false,
        }
    }

    #[test]
    fn four_columns_keep_existing_no_overflow_geometry_with_shared_physical_edges() {
        let state = geometry_fixture(4, 1200.0, 1.25);
        let (geometry, viewport) = calculate_geometry(&state);
        assert!(!viewport.overflow);
        assert_eq!(viewport.content_width, 1200.0);
        assert_eq!(geometry.len(), 4);
        assert_eq!(geometry[0].x, 0.0);
        assert_eq!(geometry[0].width, geometry[1].x);
        assert_eq!(geometry[1].x + geometry[1].width, geometry[2].x);
        assert_eq!(geometry[2].x + geometry[2].width, geometry[3].x);
        assert!(geometry.iter().all(|item| item.visible));
    }

    #[test]
    fn editable_review_mode_remains_scrollable_without_a_product_column_cap() {
        let mut state = geometry_fixture(7, 1200.0, 1.5);
        state.review_mode = true;
        assert_eq!(column_limit(&state), usize::MAX);
        assert!(can_add_columns(&state));
        let (geometry, viewport) = calculate_geometry(&state);
        assert!(viewport.overflow);
        assert_eq!(geometry.len(), 7);
        assert!(
            geometry
                .iter()
                .all(|item| item.visible && item.width >= MIN_COLUMN_WIDTH)
        );
        for adjacent in geometry.windows(2) {
            assert_eq!(adjacent[0].x + adjacent[0].width, adjacent[1].x);
        }
        let selected = state.selected_id.clone();
        set_viewport_offset(&mut state, viewport.max_offset * 0.6);
        let (_, moved) = calculate_geometry(&state);
        assert!(moved.offset > 0.0);
        assert_eq!(state.selected_id, selected);
        assert!(state.horizontal_viewport.anchor_column_id.is_some());
        set_viewport_offset(&mut state, 0.0);
        assert_eq!(calculate_geometry(&state).1.offset, 0.0);
        let full = geometry_fixture(8, 1200.0, 1.5);
        assert!(can_add_columns(&LayoutState {
            review_mode: true,
            ..full
        }));
    }

    #[test]
    fn f7_review_initial_column_count_is_bounded_to_one_through_eight() {
        assert_eq!(review_initial_column_count(&[]).unwrap(), 2);
        assert_eq!(
            review_initial_column_count(&["--phase-f7-review-columns".into(), "4".into()]).unwrap(),
            4
        );
        assert_eq!(
            review_initial_column_count(&["--phase-f7-review-columns".into(), "8".into()]).unwrap(),
            8
        );
        for invalid in ["0", "9", "many"] {
            assert!(
                review_initial_column_count(&["--phase-f7-review-columns".into(), invalid.into()])
                    .is_err()
            );
        }
    }

    #[test]
    fn eight_column_workspace_scrolls_from_first_column_to_last_without_selecting() {
        for review_mode in [false, true] {
            let mut state = geometry_fixture(8, 1200.0, 1.5);
            state.review_mode = review_mode;
            let stable_view_labels = state
                .columns
                .iter()
                .map(|column| column.view_label.clone())
                .collect::<Vec<_>>();
            let selected = state.selected_id.clone();

            let (first_geometry, first_viewport) = calculate_geometry(&state);
            assert_eq!(first_geometry.first().unwrap().x, 0.0);
            assert!(first_geometry.last().unwrap().x > first_viewport.viewport_width);

            set_viewport_offset(&mut state, first_viewport.max_offset * 0.5);
            let (middle_geometry, middle_viewport) = calculate_geometry(&state);
            assert!(middle_viewport.offset > 0.0);
            assert!(middle_geometry.iter().any(|item| {
                item.x < middle_viewport.viewport_width && item.x + item.width > 0.0
            }));

            set_viewport_offset(&mut state, first_viewport.max_offset);
            let (last_geometry, last_viewport) = calculate_geometry(&state);
            assert!((last_viewport.offset - last_viewport.max_offset).abs() < 1.0);
            let last = last_geometry.last().unwrap();
            assert!(last.x >= -1.0);
            assert!((last.x + last.width - last_viewport.viewport_width).abs() < 1.0);
            assert_eq!(state.selected_id, selected);
            assert_eq!(
                stable_view_labels,
                state
                    .columns
                    .iter()
                    .map(|c| c.view_label.clone())
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn ordinary_column_capacity_is_eight_and_add_is_allowed_below_limit() {
        let state = geometry_fixture(7, 1200.0, 1.0);
        assert_eq!(column_limit(&state), usize::MAX);
        assert_eq!(column_limit_for_mode(false), usize::MAX);
        assert_eq!(column_limit_for_mode(true), usize::MAX);
        assert!(can_add_columns(&state));
        let full = geometry_fixture(12, 1200.0, 1.0);
        assert!(can_add_columns(&full));
    }

    #[test]
    fn twelve_column_workspace_keeps_scroll_geometry_and_remains_addable() {
        let state = geometry_fixture(12, 1200.0, 1.25);
        assert_eq!(column_limit(&state), usize::MAX);
        assert!(can_add_columns(&state));
        let (geometry, viewport) = calculate_geometry(&state);
        assert!(viewport.overflow);
        assert_eq!(geometry.len(), 12);
        assert!(geometry.iter().all(|item| item.width >= MIN_COLUMN_WIDTH));
        for adjacent in geometry.windows(2) {
            assert!((adjacent[0].x + adjacent[0].width - adjacent[1].x).abs() < 1.0);
        }
    }

    #[test]
    fn review_requires_four_distinct_absolute_roots_and_allows_matching_resume() {
        let root = std::env::temp_dir().join(format!(
            "run-polydeck-f4-review-roots-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let roots = [
            root.join("config"),
            root.join("profiles"),
            root.join("rss-cache"),
            root.join("diagnostics"),
        ];
        assert!(validate_review_root_paths(&roots).is_ok());

        let mut overlapping = roots.clone();
        overlapping[1] = overlapping[0].join("profiles");
        assert!(validate_review_root_paths(&overlapping).is_err());

        let mut relative = roots.clone();
        relative[0] = PathBuf::from("relative-config");
        assert!(validate_review_root_paths(&relative).is_err());

        for path in &roots {
            fs::create_dir_all(path).unwrap();
        }
        fs::write(roots[0].join("owner-data.json"), "{}").unwrap();
        assert!(validate_review_root_paths(&roots).is_err());
        let effective_roots = serde_json::json!({
            "configuration": roots[0], "profiles": roots[1],
            "rssCache": roots[2], "diagnostics": roots[3]
        });
        fs::write(
            roots[3].join("review-run.json"),
            serde_json::to_vec(&serde_json::json!({
                "mode": "editable-eight-column-review", "effectiveRoots": effective_roots
            }))
            .unwrap(),
        )
        .unwrap();
        assert!(validate_review_root_paths(&roots).is_ok());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn four_unequal_columns_scroll_only_when_the_minimum_width_requires_it() {
        let mut state = geometry_fixture(4, 1200.0, 1.5);
        state.columns[0].width = 0.7;
        for column in &mut state.columns[1..] {
            column.width = 0.1;
        }
        let (geometry, viewport) = calculate_geometry(&state);
        assert!(viewport.overflow);
        assert_eq!(viewport.content_width, 1500.0);
        assert!(geometry.iter().all(|item| item.width >= MIN_COLUMN_WIDTH));
        let target = state.columns[3].id.clone();
        state.selected_id = target.clone();
        reveal_column(&mut state, &target);
        let (revealed, _) = calculate_geometry(&state);
        let last = revealed.iter().find(|item| item.id == target).unwrap();
        assert!(last.x >= -0.5);
        assert!(last.x + last.width <= viewport.viewport_width + 0.5);
    }

    #[test]
    fn narrow_mode_keeps_selected_column_and_preserves_saved_anchor_for_restoration() {
        let mut state = geometry_fixture(4, 1200.0, 1.0);
        state.columns[0].width = 0.7;
        for column in &mut state.columns[1..] {
            column.width = 0.1;
        }
        state.horizontal_viewport.anchor_column_id = Some("column-3".into());
        state.horizontal_viewport.intra_column_fraction = 0.4;
        state.viewport_width = 800.0;
        state.selected_id = "column-2".into();
        let (narrow, viewport) = calculate_geometry(&state);
        assert!(!viewport.overflow);
        assert_eq!(narrow.iter().filter(|item| item.visible).count(), 1);
        assert!(narrow[1].visible);
        assert_eq!(
            state.horizontal_viewport.anchor_column_id.as_deref(),
            Some("column-3")
        );
        state.viewport_width = 1200.0;
        let restored = calculate_geometry(&state).1;
        assert!(restored.overflow);
        assert!(restored.offset > 0.0);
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
    fn site_presets_keep_their_urls_but_choose_the_platform_neutral_default_profile() {
        let bluesky = column_defaults_for("bluesky").unwrap();
        assert_eq!(bluesky.url, "https://bsky.app/");
        assert_eq!(bluesky.profile_id, profile_catalog::DEFAULT_PROFILE_ID);

        let reddit = column_defaults_for("reddit").unwrap();
        assert_eq!(reddit.url, "https://www.reddit.com/");
        assert_eq!(reddit.profile_id, profile_catalog::DEFAULT_PROFILE_ID);

        let website = column_defaults_for("website").unwrap();
        assert_eq!(website.url, "https://example.com/");
        assert_eq!(website.profile_id, profile_catalog::DEFAULT_PROFILE_ID);
        let rss = column_defaults_for("rss").unwrap();
        assert_eq!(rss.profile_id, profile_catalog::DEFAULT_PROFILE_ID);
        assert!(column_defaults_for("linkedin").is_err());
    }

    #[test]
    fn shell_layout_snapshot_exposes_profile_names_and_authoritative_default_id() {
        let mut state = geometry_fixture(1, 1200.0, 1.0);
        state.profiles.create("Work").unwrap();
        let layout = snapshot(&state);
        assert_eq!(
            layout.default_profile_id,
            profile_catalog::DEFAULT_PROFILE_ID
        );
        assert_eq!(layout.profiles[0].name, "Default");
        assert!(layout.profiles.iter().any(|profile| profile.name == "Work"));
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
        assert!(validate_column_profile(profile_catalog::DEFAULT_PROFILE_ID).is_ok());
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
    fn review_column_url_exception_is_exact_and_disabled_in_product_mode() {
        let fixture = "https://tauri.localhost/site-probe.html";
        assert!(validate_column_url(fixture, true).is_ok());
        assert!(validate_column_url(fixture, false).is_err());
        assert!(validate_column_url("https://tauri.localhost/site-probe.html?x=1", true).is_err());
        assert!(validate_column_url("https://tauri.localhost/app-dialog.html", true).is_err());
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
