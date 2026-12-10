use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use url::Url;

pub const CONFIG_VERSION: u32 = 5;
pub const MAX_WORKSPACES: usize = 32;
pub const DEFAULT_COLUMNS_PER_VIEWPORT: usize = 8;
/// Kept as a source-compatible name for review tools; the product and review cap share one limit.
pub const DEFAULT_COLUMNS: usize = 4;
pub const fn column_limit(_review_mode: bool) -> usize {
    usize::MAX
}
static TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedColumn {
    pub id: String,
    pub title: String,
    pub url: String,
    pub width: f64,
    pub profile_id: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub refresh_minutes: Option<u16>,
    #[serde(default = "default_filter_policy")]
    pub filter_policy: String,
}

fn default_kind() -> String {
    "website".to_owned()
}

fn default_filter_policy() -> String {
    "inherit".to_owned()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FilterPreferences {
    #[serde(default)]
    pub block_ads: bool,
    #[serde(default)]
    pub block_trackers: bool,
    #[serde(default)]
    pub auto_update_filter_lists: bool,
    #[serde(default)]
    pub site_exceptions: Vec<String>,
}

impl Default for FilterPreferences {
    fn default() -> Self {
        Self {
            block_ads: false,
            block_trackers: false,
            auto_update_filter_lists: false,
            site_exceptions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub columns: Vec<SavedColumn>,
    pub selected_id: String,
    #[serde(default)]
    pub horizontal_viewport: HorizontalViewport,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HorizontalViewport {
    pub anchor_column_id: Option<String>,
    pub intra_column_fraction: f64,
}

impl Default for HorizontalViewport {
    fn default() -> Self {
        Self {
            anchor_column_id: None,
            intra_column_fraction: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub format_version: u32,
    pub theme: String,
    #[serde(default = "default_darken_website_content")]
    pub darken_website_content: bool,
    #[serde(default = "default_toolbar_visible")]
    pub toolbar_visible: bool,
    #[serde(default)]
    pub filtering: FilterPreferences,
    pub workspaces: Vec<Workspace>,
    pub active_workspace_id: String,
}

fn default_toolbar_visible() -> bool {
    true
}

fn default_darken_website_content() -> bool {
    true
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        self.validate_with_column_limit(usize::MAX)
    }

    /// Validate a configuration against an explicitly selected runtime cap.
    pub fn validate_with_column_limit(&self, column_limit: usize) -> Result<(), String> {
        if self.format_version != CONFIG_VERSION {
            return Err("Unsupported workspace configuration version.".into());
        }
        if !matches!(self.theme.as_str(), "light" | "dark" | "system") {
            return Err("Invalid theme preference.".into());
        }
        if self.filtering.site_exceptions.len() > 256 {
            return Err("Too many site filtering exceptions.".into());
        }
        let mut exception_origins = HashSet::new();
        for exception in &self.filtering.site_exceptions {
            let url = Url::parse(exception).map_err(|_| "Invalid site exception origin.")?;
            if !matches!(url.scheme(), "http" | "https")
                || url.host_str().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
                || (url.path() != "/" && !url.path().is_empty())
                || url.query().is_some()
                || url.fragment().is_some()
                || url.origin().ascii_serialization() != *exception
                || !exception_origins.insert(exception)
            {
                return Err("Site exceptions must be unique canonical HTTP(S) origins.".into());
            }
        }
        if self.workspaces.is_empty() || self.workspaces.len() > MAX_WORKSPACES {
            return Err("Workspace count is outside the supported range.".into());
        }
        let mut workspace_ids = HashSet::new();
        let mut active_found = false;
        for workspace in &self.workspaces {
            if !valid_id(&workspace.id) || !workspace_ids.insert(&workspace.id) {
                return Err("Workspace identifiers must be unique and valid.".into());
            }
            if workspace.name.trim().is_empty() || workspace.name.chars().count() > 48 {
                return Err("Workspace names must contain 1–48 characters.".into());
            }
            if workspace.columns.is_empty() || workspace.columns.len() > column_limit {
                return Err(format!(
                    "Each workspace must contain one to {column_limit} columns."
                ));
            }
            let mut column_ids = HashSet::new();
            let mut width_sum = 0.0;
            let mut selected_found = false;
            for column in &workspace.columns {
                if !valid_id(&column.id) || !column_ids.insert(&column.id) {
                    return Err("Column identifiers must be unique within a workspace.".into());
                }
                if column.title.trim().is_empty() || column.title.chars().count() > 48 {
                    return Err("Column titles must contain 1–48 characters.".into());
                }
                let parsed = Url::parse(&column.url).map_err(|_| "Workspace URL is malformed.")?;
                let fixture = parsed.scheme() == "https"
                    && parsed.host_str() == Some("tauri.localhost")
                    && parsed.path() == "/site-probe.html"
                    && parsed.port().is_none()
                    && parsed.username().is_empty()
                    && parsed.password().is_none();
                if !fixture
                    && (!matches!(parsed.scheme(), "http" | "https")
                        || parsed.host_str().is_none()
                        || parsed.username() != ""
                        || parsed.password().is_some()
                        || parsed.host_str() == Some("tauri.localhost"))
                {
                    return Err("Workspace URLs must be external HTTP(S) URLs or the exact local fixture route.".into());
                }
                if !column.width.is_finite() || column.width <= 0.0 {
                    return Err("Column widths must be positive finite values.".into());
                }
                if !matches!(column.profile_id.as_str(), "shared" | "isolated")
                    && column.profile_id != crate::profile_catalog::DEFAULT_PROFILE_ID
                    && !(column.profile_id.starts_with("custom-")
                        && column.profile_id.len() <= 64
                        && column
                            .profile_id
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'))
                {
                    return Err("Unknown browser profile assignment.".into());
                }
                if !matches!(column.kind.as_str(), "website" | "rss") {
                    return Err("Unknown column type.".into());
                }
                if !matches!(
                    column.filter_policy.as_str(),
                    "inherit" | "enabled" | "disabled"
                ) {
                    return Err("Unknown column filtering policy.".into());
                }
                if column.kind == "rss" {
                    if column.url.len() > 2048
                        || d5_rss::parse_https_uri(&column.url).is_err()
                        || column
                            .refresh_minutes
                            .is_some_and(|minutes| !(5..=1440).contains(&minutes))
                    {
                        return Err("RSS columns require HTTPS URLs and refresh intervals from 5 minutes to 24 hours, or Off.".into());
                    }
                }
                selected_found |= column.id == workspace.selected_id;
                width_sum += column.width;
            }
            if !selected_found {
                return Err("Selected column must belong to its workspace.".into());
            }
            if workspace
                .horizontal_viewport
                .anchor_column_id
                .as_ref()
                .is_some_and(|id| !column_ids.contains(id))
                || !workspace
                    .horizontal_viewport
                    .intra_column_fraction
                    .is_finite()
                || !(0.0..=1.0).contains(&workspace.horizontal_viewport.intra_column_fraction)
            {
                return Err(
                    "Horizontal viewport anchor is outside its workspace or invalid.".into(),
                );
            }
            if (width_sum - 1.0).abs() > 0.01 {
                return Err("Column widths must sum to one.".into());
            }
            active_found |= workspace.id == self.active_workspace_id;
        }
        if !active_found {
            return Err("Active workspace must exist.".into());
        }
        Ok(())
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn config_path() -> Result<PathBuf, String> {
    if let Some(root) = std::env::args_os()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == "--phase-d-test-config-root")
        .map(|pair| PathBuf::from(pair[1].clone()))
    {
        return Ok(root.join("workspaces.json"));
    }
    let root = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "Windows LOCALAPPDATA is unavailable.".to_owned())?;
    Ok(PathBuf::from(root)
        .join("PolydeckPlus")
        .join("config")
        .join("workspaces.json"))
}

pub fn load(path: &Path) -> Result<Config, String> {
    load_with_column_limit(path, usize::MAX)
}

pub fn load_with_column_limit(path: &Path, column_limit: usize) -> Result<Config, String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err("No workspace configuration exists yet.".into());
        }
        Err(error) => return Err(format!("Could not read workspace configuration: {error}")),
    };
    let mut value = serde_json::from_slice::<serde_json::Value>(&bytes)
        .map_err(|error| format!("Workspace configuration is malformed: {error}"))?;
    let version = value
        .get("formatVersion")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    if version == 1 {
        if let Some(workspaces) = value
            .get_mut("workspaces")
            .and_then(serde_json::Value::as_array_mut)
        {
            for workspace in workspaces {
                if let Some(columns) = workspace
                    .get_mut("columns")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    for column in columns {
                        column.as_object_mut().map(|object| {
                            object
                                .entry("kind")
                                .or_insert_with(|| serde_json::Value::String("website".into()));
                            object
                                .entry("refreshMinutes")
                                .or_insert(serde_json::Value::Null);
                        });
                    }
                }
            }
        }
    }
    if version == 1 || version == 2 || version == 3 || version == 4 {
        let object = value.as_object_mut().expect("configuration object");
        object
            .entry("toolbarVisible")
            .or_insert(serde_json::Value::Bool(true));
        object.entry("filtering").or_insert_with(|| {
            serde_json::json!({
                "blockAds": false,
                "blockTrackers": false,
                "siteExceptions": []
            })
        });
        if let Some(workspaces) = object
            .get_mut("workspaces")
            .and_then(serde_json::Value::as_array_mut)
        {
            for workspace in workspaces {
                if let Some(fields) = workspace.as_object_mut() {
                    fields.entry("horizontalViewport").or_insert_with(|| {
                        serde_json::json!({
                            "anchorColumnId": null,
                            "intraColumnFraction": 0.0
                        })
                    });
                }
            }
        }
        value["formatVersion"] = serde_json::Value::from(CONFIG_VERSION);
    }
    let parsed = serde_json::from_value::<Config>(value)
        .map_err(|error| format!("Workspace configuration is malformed: {error}"))?;
    parsed.validate_with_column_limit(column_limit)?;
    Ok(parsed)
}

pub fn preserve_corrupt(path: &Path) -> Result<Option<PathBuf>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let backup = path.with_file_name(format!("workspaces.corrupt-{stamp}.json"));
    fs::copy(path, &backup)
        .map_err(|error| format!("Could not preserve invalid configuration: {error}"))?;
    Ok(Some(backup))
}

pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    save_with_column_limit(path, config, usize::MAX)
}

pub fn save_with_column_limit(
    path: &Path,
    config: &Config,
    column_limit: usize,
) -> Result<(), String> {
    config.validate_with_column_limit(column_limit)?;
    let parent = path
        .parent()
        .ok_or_else(|| "Workspace configuration path has no parent.".to_owned())?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let id = TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_file_name(format!("workspaces.{}.{}.tmp", std::process::id(), id));
    let bytes = serde_json::to_vec_pretty(config).map_err(|error| error.to_string())?;
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)
            .map_err(|error| error.to_string())?;
        file.write_all(&bytes).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        atomic_replace(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(windows)]
pub(crate) fn atomic_replace(from: &Path, to: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    let success = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if success == 0 {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub(crate) fn atomic_replace(from: &Path, to: &Path) -> Result<(), String> {
    fs::rename(from, to).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_filter_list_updates_default_off_and_old_preferences_migrate() {
        assert!(!FilterPreferences::default().auto_update_filter_lists);
        let old: FilterPreferences =
            serde_json::from_str(r#"{"blockAds":true,"blockTrackers":false,"siteExceptions":[]}"#)
                .unwrap();
        assert!(old.block_ads);
        assert!(!old.auto_update_filter_lists);
        let enabled = FilterPreferences {
            block_ads: true,
            block_trackers: false,
            auto_update_filter_lists: true,
            site_exceptions: Vec::new(),
        };
        assert_eq!(
            serde_json::from_str::<FilterPreferences>(&serde_json::to_string(&enabled).unwrap())
                .unwrap(),
            enabled
        );
    }

    fn sample() -> Config {
        let column = SavedColumn {
            id: "col-1".into(),
            title: "Main feed".into(),
            url: "https://bsky.app/".into(),
            width: 1.0,
            profile_id: "shared".into(),
            kind: "website".into(),
            refresh_minutes: None,
            filter_policy: "inherit".into(),
        };
        Config {
            format_version: CONFIG_VERSION,
            theme: "system".into(),
            darken_website_content: true,
            toolbar_visible: true,
            filtering: FilterPreferences::default(),
            workspaces: vec![Workspace {
                id: "ws-1".into(),
                name: "Personal".into(),
                columns: vec![column],
                selected_id: "col-1".into(),
                horizontal_viewport: HorizontalViewport::default(),
            }],
            active_workspace_id: "ws-1".into(),
        }
    }
    #[test]
    fn config_round_trips_without_runtime_or_auth_fields() {
        let config = sample();
        let json = serde_json::to_string(&config).unwrap();
        assert!(!json.contains("cookie") && !json.contains("token") && !json.contains("viewLabel"));
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), config);
    }

    #[test]
    fn darken_website_content_defaults_on_for_existing_configurations() {
        let mut value = serde_json::to_value(sample()).unwrap();
        value
            .as_object_mut()
            .unwrap()
            .remove("darkenWebsiteContent");
        assert!(
            serde_json::from_value::<Config>(value)
                .unwrap()
                .darken_website_content
        );
    }
    #[test]
    fn rejects_invalid_urls_profiles_widths_and_selection() {
        let mut config = sample();
        config.workspaces[0].columns[0].url = "https://tauri.localhost/".into();
        assert!(config.validate().is_err());
        let mut config = sample();
        config.workspaces[0].columns[0].profile_id = "unknown".into();
        assert!(config.validate().is_err());
        let mut config = sample();
        config.workspaces[0].columns[0].profile_id = "custom-123abc-1".into();
        assert!(config.validate().is_ok());
        config.workspaces[0].columns[0].profile_id = "custom invalid".into();
        assert!(config.validate().is_err());
        let mut config = sample();
        config.workspaces[0].columns[0].width = f64::NAN;
        assert!(config.validate().is_err());
        let mut config = sample();
        config.workspaces[0].selected_id = "missing".into();
        assert!(config.validate().is_err());
    }
    #[test]
    fn ordinary_configuration_validates_and_round_trips_more_than_eight_columns() {
        let mut config = sample();
        let base = config.workspaces[0].columns[0].clone();
        config.workspaces[0].columns = (0..10)
            .map(|index| SavedColumn {
                id: format!("col-{}", index + 1),
                title: format!("Synthetic fixture {}", index + 1),
                width: 0.1,
                ..base.clone()
            })
            .collect();
        config.workspaces[0].selected_id = "col-1".into();
        assert!(config.validate().is_ok());
        assert!(config.validate().is_ok());

        let path = std::env::temp_dir().join(format!(
            "polydeck-unbounded-column-config-{}/workspaces.json",
            std::process::id()
        ));
        save(&path, &config).unwrap();
        assert_eq!(load(&path).unwrap().workspaces[0].columns.len(), 10);

        let extra = SavedColumn {
            id: "col-11".into(),
            title: "Beyond eight".into(),
            width: 0.1,
            ..base
        };
        config.workspaces[0].columns.push(extra);
        let width = 1.0 / config.workspaces[0].columns.len() as f64;
        for column in &mut config.workspaces[0].columns {
            column.width = width;
        }
        assert!(config.validate().is_ok());
        save(&path, &config).unwrap();
        let restored = load(&path).unwrap();
        assert_eq!(restored.workspaces[0].columns.len(), 11);
        assert!(
            (restored.workspaces[0]
                .columns
                .iter()
                .map(|column| column.width)
                .sum::<f64>()
                - 1.0)
                .abs()
                < 0.01
        );
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
    #[test]
    fn validates_horizontal_viewport_anchor_against_workspace_columns() {
        let mut config = sample();
        config.workspaces[0].horizontal_viewport = HorizontalViewport {
            anchor_column_id: Some("col-1".into()),
            intra_column_fraction: 0.5,
        };
        assert!(config.validate().is_ok());
        config.workspaces[0].horizontal_viewport.anchor_column_id = Some("missing".into());
        assert!(config.validate().is_err());
        config.workspaces[0].horizontal_viewport.anchor_column_id = Some("col-1".into());
        config.workspaces[0]
            .horizontal_viewport
            .intra_column_fraction = f64::NAN;
        assert!(config.validate().is_err());
    }
    #[test]
    fn preserves_malformed_configuration_for_recovery() {
        let path =
            std::env::temp_dir().join(format!("polydeck-config-test-{}.json", std::process::id()));
        fs::write(&path, b"{invalid").unwrap();
        assert!(load(&path).is_err());
        let backup = preserve_corrupt(&path).unwrap().unwrap();
        assert_eq!(fs::read(&backup).unwrap(), b"{invalid");
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(backup);
    }
    #[test]
    fn migrates_version_one_columns_to_website_defaults() {
        let path =
            std::env::temp_dir().join(format!("polydeck-config-v1-{}.json", std::process::id()));
        let json = r#"{"formatVersion":1,"theme":"dark","activeWorkspaceId":"ws-1","workspaces":[{"id":"ws-1","name":"Personal","selectedId":"col-1","columns":[{"id":"col-1","title":"Home","url":"https://example.com/","width":1.0,"profileId":"generic"}]}]}"#;
        fs::write(&path, json).unwrap();
        let migrated = load(&path).unwrap();
        assert_eq!(migrated.format_version, CONFIG_VERSION);
        assert_eq!(migrated.workspaces[0].columns[0].kind, "website");
        assert_eq!(migrated.workspaces[0].columns[0].refresh_minutes, None);
        assert!(migrated.toolbar_visible);
        let _ = fs::remove_file(path);
    }
    #[test]
    fn migrates_version_two_toolbar_visibility_to_visible_by_default() {
        let path =
            std::env::temp_dir().join(format!("polydeck-config-v2-{}.json", std::process::id()));
        let json = r#"{"formatVersion":2,"theme":"dark","activeWorkspaceId":"ws-1","workspaces":[{"id":"ws-1","name":"Personal","selectedId":"col-1","columns":[{"id":"col-1","title":"Home","url":"https://example.com/","width":1.0,"profileId":"generic","kind":"website","refreshMinutes":null}]}]}"#;
        fs::write(&path, json).unwrap();
        let migrated = load(&path).unwrap();
        assert_eq!(migrated.format_version, CONFIG_VERSION);
        assert!(migrated.toolbar_visible);
        let _ = fs::remove_file(path);
    }
    #[test]
    fn migrates_version_three_with_default_horizontal_viewport() {
        let path =
            std::env::temp_dir().join(format!("polydeck-config-v3-{}.json", std::process::id()));
        let json = r#"{"formatVersion":3,"theme":"dark","toolbarVisible":true,"activeWorkspaceId":"ws-1","workspaces":[{"id":"ws-1","name":"Personal","selectedId":"col-1","columns":[{"id":"col-1","title":"Home","url":"https://example.com/","width":1.0,"profileId":"generic","kind":"website","refreshMinutes":null}]}]}"#;
        fs::write(&path, json).unwrap();
        let migrated = load(&path).unwrap();
        assert_eq!(migrated.format_version, CONFIG_VERSION);
        assert_eq!(
            migrated.workspaces[0].horizontal_viewport,
            HorizontalViewport::default()
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn migrates_version_four_with_filtering_off_and_inherit_policy() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("polydeck-filter-migration-{unique}.json"));
        let mut value = serde_json::to_value(sample()).unwrap();
        value["formatVersion"] = serde_json::Value::from(4);
        value.as_object_mut().unwrap().remove("filtering");
        value["workspaces"][0]["columns"][0]
            .as_object_mut()
            .unwrap()
            .remove("filterPolicy");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let migrated = load(&path).unwrap();
        assert_eq!(migrated.format_version, CONFIG_VERSION);
        assert_eq!(migrated.filtering, FilterPreferences::default());
        assert_eq!(migrated.workspaces[0].columns[0].filter_policy, "inherit");
        let _ = fs::remove_file(path);
    }
    #[test]
    fn writes_and_reloads_atomically() {
        let path = std::env::temp_dir().join(format!(
            "polydeck-config-test-{}/workspaces.json",
            std::process::id()
        ));
        save(&path, &sample()).unwrap();
        assert_eq!(load(&path).unwrap(), sample());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
