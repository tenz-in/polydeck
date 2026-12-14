use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tauri::{LogicalSize, PhysicalPosition, Window};

const DEFAULT_WIDTH: f64 = 1200.0;
const DEFAULT_HEIGHT: f64 = 740.0;
const MIN_WIDTH: f64 = 600.0;
const MIN_HEIGHT: f64 = 420.0;
const MAX_DIMENSION: f64 = 12_000.0;
const VISIBLE_TITLEBAR_WIDTH: i32 = 120;
const VISIBLE_TITLEBAR_HEIGHT: i32 = 80;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedWindowState {
    pub x: i32,
    pub y: i32,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub maximized: bool,
}

impl Default for SavedWindowState {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            maximized: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct WorkArea {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
}

fn state_path(app_config_dir: &Path) -> PathBuf {
    app_config_dir.join("window_state.json")
}

pub fn load_if_present(app_config_dir: &Path) -> Option<SavedWindowState> {
    fs::read(state_path(app_config_dir))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

pub fn save(app_config_dir: &Path, state: &SavedWindowState) -> io::Result<()> {
    fs::create_dir_all(app_config_dir)?;
    let path = state_path(app_config_dir);
    let temporary = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(state).map_err(io::Error::other)?;
    let mut file = fs::File::create(&temporary)?;
    use std::io::Write;
    file.write_all(&bytes)?;
    file.sync_all()?;
    fs::rename(temporary, path)
}

fn valid_dimension(value: f64, minimum: f64, default: f64) -> f64 {
    if value.is_finite() {
        value.clamp(minimum, MAX_DIMENSION)
    } else {
        default
    }
}

fn intersection_width(state: &SavedWindowState, area: WorkArea) -> i32 {
    let left = i64::from(state.x).max(i64::from(area.x));
    let right = (i64::from(state.x) + (state.width * area.scale).round() as i64)
        .min(i64::from(area.x) + i64::from(area.width));
    (right - left).max(0).min(i64::from(i32::MAX)) as i32
}

fn intersection_height(state: &SavedWindowState, area: WorkArea) -> i32 {
    let top = i64::from(state.y).max(i64::from(area.y));
    let bottom = (i64::from(state.y) + (state.height * area.scale).round() as i64)
        .min(i64::from(area.y) + i64::from(area.height));
    (bottom - top).max(0).min(i64::from(i32::MAX)) as i32
}

fn position_for_monitors(
    state: &SavedWindowState,
    areas: &[WorkArea],
    primary_index: usize,
) -> SavedWindowState {
    let mut safe = state.clone();
    safe.width = valid_dimension(safe.width, MIN_WIDTH, DEFAULT_WIDTH);
    safe.height = valid_dimension(safe.height, MIN_HEIGHT, DEFAULT_HEIGHT);
    if areas.is_empty() {
        safe.x = 0;
        safe.y = 0;
        return safe;
    }

    if areas.iter().any(|area| {
        intersection_width(&safe, *area) >= VISIBLE_TITLEBAR_WIDTH
            && intersection_height(&safe, *area) >= VISIBLE_TITLEBAR_HEIGHT
    }) {
        return safe;
    }

    let area = areas.get(primary_index).copied().unwrap_or(areas[0]);
    let scale = if area.scale.is_finite() && area.scale > 0.0 {
        area.scale
    } else {
        1.0
    };
    let max_width = f64::from(area.width) / scale;
    let max_height = f64::from(area.height) / scale;
    safe.width = safe.width.min(max_width);
    safe.height = safe.height.min(max_height);
    let physical_width = (safe.width * scale).round() as i64;
    let physical_height = (safe.height * scale).round() as i64;
    safe.x = (i64::from(area.x) + (i64::from(area.width) - physical_width).max(0) / 2) as i32;
    safe.y = (i64::from(area.y) + (i64::from(area.height) - physical_height).max(0) / 2) as i32;
    safe
}

pub fn restore(window: &Window, mut state: SavedWindowState) -> tauri::Result<SavedWindowState> {
    let monitors = window.available_monitors()?;
    let primary = window.primary_monitor()?;
    let primary_index = primary
        .as_ref()
        .and_then(|primary| {
            monitors
                .iter()
                .position(|monitor| monitor.position() == primary.position())
        })
        .unwrap_or(0);
    let areas: Vec<_> = monitors
        .iter()
        .map(|monitor| {
            let work = monitor.work_area();
            WorkArea {
                x: work.position.x,
                y: work.position.y,
                width: work.size.width,
                height: work.size.height,
                scale: monitor.scale_factor(),
            }
        })
        .collect();
    state = position_for_monitors(&state, &areas, primary_index);
    window.set_size(LogicalSize::new(state.width, state.height))?;
    window.set_position(PhysicalPosition::new(state.x, state.y))?;
    if state.maximized {
        window.maximize()?;
    }
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: i32, y: i32, width: u32, height: u32) -> WorkArea {
        WorkArea {
            x,
            y,
            width,
            height,
            scale: 1.0,
        }
    }

    #[test]
    fn keeps_a_window_that_is_accessible_on_a_connected_monitor() {
        let state = SavedWindowState {
            x: 2100,
            y: 40,
            ..SavedWindowState::default()
        };
        let restored = position_for_monitors(
            &state,
            &[area(0, 0, 1920, 1040), area(1920, 0, 1920, 1040)],
            0,
        );
        assert_eq!(restored.x, 2100);
        assert_eq!(restored.y, 40);
    }

    #[test]
    fn recenters_a_window_when_its_previous_monitor_is_disconnected() {
        let state = SavedWindowState {
            x: 5000,
            y: 300,
            ..SavedWindowState::default()
        };
        let restored = position_for_monitors(&state, &[area(0, 0, 1920, 1040)], 0);
        assert_eq!(restored.x, 360);
        assert_eq!(restored.y, 150);
    }

    #[test]
    fn keeps_maximized_state_and_clamps_invalid_dimensions() {
        let state = SavedWindowState {
            x: 5000,
            y: 300,
            width: f64::NAN,
            height: 20_000.0,
            maximized: true,
        };
        let restored = position_for_monitors(&state, &[area(0, 0, 1920, 1040)], 0);
        assert!(restored.maximized);
        assert_eq!(restored.width, DEFAULT_WIDTH);
        assert_eq!(restored.height, 1040.0);
        assert_eq!(restored.x, 360);
        assert_eq!(restored.y, 0);
    }

    #[test]
    fn saves_and_reloads_geometry_without_touching_other_configuration() {
        let directory =
            std::env::temp_dir().join(format!("polydeck-window-state-test-{}", std::process::id()));
        let first = SavedWindowState {
            x: -180,
            y: 55,
            width: 1080.0,
            height: 760.0,
            maximized: true,
        };
        save(&directory, &first).unwrap();
        assert_eq!(load_if_present(&directory), Some(first.clone()));

        let second = SavedWindowState {
            maximized: false,
            ..first
        };
        save(&directory, &second).unwrap();
        assert_eq!(load_if_present(&directory), Some(second));
        fs::remove_dir_all(directory).unwrap();
    }
}
