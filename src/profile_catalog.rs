use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

static TEMP_ID: AtomicU64 = AtomicU64::new(0);
pub const DEFAULT_PROFILE_ID: &str = "generic";
const LEGACY_GENERIC_PROFILE_NAME: &str = "Generic session";
const LEGACY_SHARED_PROFILE_NAME: &str = "Bluesky session";
const LEGACY_ISOLATED_PROFILE_NAME: &str = "Reddit session";
const DEFAULT_PROFILE_NAME: &str = "Default";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProfile {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCatalog {
    pub format_version: u8,
    pub profiles: Vec<BrowserProfile>,
}

impl Default for ProfileCatalog {
    fn default() -> Self {
        Self {
            format_version: 1,
            profiles: vec![BrowserProfile {
                id: DEFAULT_PROFILE_ID.into(),
                name: DEFAULT_PROFILE_NAME.into(),
            }],
        }
    }
}

impl ProfileCatalog {
    pub fn validate(&self) -> Result<(), String> {
        if self.format_version != 1 || self.profiles.is_empty() || self.profiles.len() > 32 {
            return Err("Browser profile catalog is outside the supported range.".into());
        }
        for (index, item) in self.profiles.iter().enumerate() {
            if !valid_id(&item.id) || item.name.trim().is_empty() || item.name.chars().count() > 40
            {
                return Err("Browser profile identifiers and names are invalid.".into());
            }
            if self.profiles[..index].iter().any(|previous| {
                previous.id == item.id || previous.name.eq_ignore_ascii_case(&item.name)
            }) {
                return Err("Browser profile identifiers and names must be unique.".into());
            }
        }
        if !self
            .profiles
            .iter()
            .any(|item| item.id == DEFAULT_PROFILE_ID)
        {
            return Err("The protected Default browser profile is missing.".into());
        }
        Ok(())
    }

    pub fn create(&mut self, name: &str) -> Result<BrowserProfile, String> {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 40
            || self.profiles.len() >= 32
            || self
                .profiles
                .iter()
                .any(|item| item.name.eq_ignore_ascii_case(name))
        {
            return Err(
                "Choose a unique profile name of 1–40 characters; up to 32 profiles are supported."
                    .into(),
            );
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let counter = TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let id = format!("custom-{:x}-{:x}", now, counter);
        let item = BrowserProfile {
            id,
            name: name.to_owned(),
        };
        self.profiles.push(item.clone());
        Ok(item)
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        if id == DEFAULT_PROFILE_ID {
            return Err("The Default browser profile cannot be renamed.".into());
        }
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 40
            || self
                .profiles
                .iter()
                .any(|item| item.id != id && item.name.eq_ignore_ascii_case(name))
        {
            return Err("Choose a unique profile name of 1–40 characters.".into());
        }
        let item = self
            .profiles
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or("Browser profile no longer exists.")?;
        item.name = name.to_owned();
        Ok(())
    }

    fn migrate_legacy_default_name(&mut self) -> bool {
        let mut migrated = false;
        let conflicts = self.profiles.iter().any(|item| {
            item.id != DEFAULT_PROFILE_ID && item.name.eq_ignore_ascii_case(DEFAULT_PROFILE_NAME)
        });
        if !conflicts {
            if let Some(default) = self
                .profiles
                .iter_mut()
                .find(|item| item.id == DEFAULT_PROFILE_ID)
            {
                if default.name == LEGACY_GENERIC_PROFILE_NAME {
                    default.name = DEFAULT_PROFILE_NAME.to_owned();
                    migrated = true;
                }
            }
        }
        // Keep the default visible at the top of profile pickers without
        // changing any stored ID or browser-data location.
        if let Some(index) = self
            .profiles
            .iter()
            .position(|item| item.id == DEFAULT_PROFILE_ID)
        {
            if index != 0 {
                let default = self.profiles.remove(index);
                self.profiles.insert(0, default);
                migrated = true;
            }
        }
        migrated
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

pub fn path_for_config(config: &Path) -> Result<PathBuf, String> {
    Ok(config
        .parent()
        .ok_or("Configuration path has no parent.")?
        .join("browser-profiles.json"))
}

pub fn load(path: &Path) -> Result<ProfileCatalog, String> {
    let (mut catalog, fresh) = match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<ProfileCatalog>(&bytes) {
            Ok(catalog) => (catalog, false),
            Err(error) => {
                let backup = preserve_invalid(path).map_err(|backup_error| format!("Browser profile catalog is malformed ({error}); preservation failed ({backup_error})."))?;
                return Err(format!(
                    "Browser profile catalog is malformed and was preserved as {}.",
                    backup.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (default_catalog_for_existing_workspaces(path), true)
        }
        Err(error) => return Err(format!("Could not read browser profile catalog: {error}")),
    };
    if let Err(error) = catalog.validate() {
        let backup = preserve_invalid(path).map_err(|backup_error| format!("Browser profile catalog is invalid ({error}); preservation failed ({backup_error})."))?;
        return Err(format!(
            "Browser profile catalog is invalid and was preserved as {}.",
            backup.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    let migrated = catalog.migrate_legacy_default_name();
    if let Err(error) = catalog.validate() {
        let backup = preserve_invalid(path).map_err(|backup_error| format!("Browser profile catalog is invalid ({error}); preservation failed ({backup_error})."))?;
        return Err(format!(
            "Browser profile catalog is invalid and was preserved as {}.",
            backup.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    if fresh || migrated {
        save(path, &catalog).map_err(|error| {
            format!(
                "Could not persist the initialized or migrated browser profile catalog: {error}"
            )
        })?;
    }
    Ok(catalog)
}

// Older releases did not always persist a profile catalog until the owner
// edited profile metadata. If a workspace file already exists, preserve any
// legacy profile identities it references so their existing WebView2 data
// paths remain selectable. A genuinely fresh configuration still receives
// only the neutral Default profile.
fn default_catalog_for_existing_workspaces(catalog_path: &Path) -> ProfileCatalog {
    let mut catalog = ProfileCatalog::default();
    let Some(parent) = catalog_path.parent() else {
        return catalog;
    };
    let workspace_path = parent.join("workspaces.json");
    let Ok(bytes) = fs::read(workspace_path) else {
        return catalog;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return catalog;
    };
    let Some(workspaces) = value
        .get("workspaces")
        .and_then(serde_json::Value::as_array)
    else {
        return catalog;
    };

    let mut referenced = std::collections::BTreeSet::new();
    for workspace in workspaces {
        let Some(columns) = workspace
            .get("columns")
            .and_then(serde_json::Value::as_array)
        else {
            continue;
        };
        for column in columns {
            if let Some(id) = column.get("profileId").and_then(serde_json::Value::as_str) {
                referenced.insert(id.to_owned());
            }
        }
    }

    for id in referenced {
        let name = match id.as_str() {
            DEFAULT_PROFILE_ID | "bluesky" | "reddit" => continue,
            "shared" => LEGACY_SHARED_PROFILE_NAME.to_owned(),
            "isolated" => LEGACY_ISOLATED_PROFILE_NAME.to_owned(),
            value if value.starts_with("custom-") && valid_id(value) => {
                format!("Recovered profile {}", catalog.profiles.len())
            }
            _ => continue,
        };
        if catalog.profiles.len() == 32 {
            break;
        }
        catalog.profiles.push(BrowserProfile { id, name });
    }
    catalog
}

fn preserve_invalid(path: &Path) -> Result<PathBuf, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let backup = path.with_file_name(format!("browser-profiles.corrupt-{stamp}.json"));
    fs::copy(path, &backup).map_err(|error| error.to_string())?;
    Ok(backup)
}

pub fn save(path: &Path, catalog: &ProfileCatalog) -> Result<(), String> {
    catalog.validate()?;
    let parent = path.parent().ok_or("Profile catalog path has no parent.")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let id = TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_file_name(format!(
        "browser-profiles.{}.{}.tmp",
        std::process::id(),
        id
    ));
    let bytes = serde_json::to_vec_pretty(catalog).map_err(|error| error.to_string())?;
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        file.write_all(&bytes).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Storage::FileSystem::{
                MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
            };
            let from: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
            let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            let ok = unsafe {
                MoveFileExW(
                    from.as_ptr(),
                    to.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            };
            if ok == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
        #[cfg(not(windows))]
        fs::rename(&temporary, path).map_err(|error| error.to_string())?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_profile_create_and_rename_preserve_identity() {
        let mut catalog = ProfileCatalog::default();
        let item = catalog.create("Reading").unwrap();
        let id = item.id.clone();
        catalog.rename(&id, "Research").unwrap();
        assert_eq!(
            catalog
                .profiles
                .iter()
                .find(|profile| profile.id == id)
                .unwrap()
                .name,
            "Research"
        );
        assert!(catalog.validate().is_ok());
    }
    #[test]
    fn default_is_protected_and_legacy_profiles_are_ordinary_entries() {
        let mut catalog = ProfileCatalog::default();
        assert_eq!(catalog.profiles.len(), 1);
        assert_eq!(catalog.profiles[0].id, DEFAULT_PROFILE_ID);
        assert_eq!(catalog.profiles[0].name, DEFAULT_PROFILE_NAME);
        assert!(catalog.rename(DEFAULT_PROFILE_ID, "Other").is_err());

        let mut legacy = ProfileCatalog {
            format_version: 1,
            profiles: vec![
                BrowserProfile {
                    id: "shared".into(),
                    name: "Bluesky session".into(),
                },
                BrowserProfile {
                    id: "isolated".into(),
                    name: "Reddit session".into(),
                },
                BrowserProfile {
                    id: DEFAULT_PROFILE_ID.into(),
                    name: LEGACY_GENERIC_PROFILE_NAME.into(),
                },
            ],
        };
        legacy.rename("shared", "Personal").unwrap();
        assert!(legacy.create("Reddit session").is_err());
        assert!(legacy.validate().is_ok());
    }

    #[test]
    fn fresh_catalog_is_created_and_persisted_with_one_default_profile() {
        let root = std::env::temp_dir().join(format!(
            "polydeck-fresh-profile-catalog-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let path = root.join("browser-profiles.json");

        let catalog = load(&path).unwrap();
        assert_eq!(catalog.profiles.len(), 1);
        assert_eq!(catalog.profiles[0].id, DEFAULT_PROFILE_ID);
        assert_eq!(catalog.profiles[0].name, DEFAULT_PROFILE_NAME);
        assert_eq!(load(&path).unwrap(), catalog);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn missing_catalog_preserves_profiles_referenced_by_existing_workspaces() {
        let root = std::env::temp_dir().join(format!(
            "polydeck-missing-profile-catalog-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let path = root.join("browser-profiles.json");
        fs::write(
            root.join("workspaces.json"),
            r#"{"workspaces":[{"columns":[{"profileId":"shared"},{"profileId":"isolated"},{"profileId":"generic"},{"profileId":"custom-123abc-1"}]}]}"#,
        )
        .unwrap();

        let catalog = load(&path).unwrap();
        assert_eq!(catalog.profiles[0].id, DEFAULT_PROFILE_ID);
        assert!(
            catalog
                .profiles
                .iter()
                .any(|item| { item.id == "shared" && item.name == LEGACY_SHARED_PROFILE_NAME })
        );
        assert!(
            catalog
                .profiles
                .iter()
                .any(|item| { item.id == "isolated" && item.name == LEGACY_ISOLATED_PROFILE_NAME })
        );
        assert!(
            catalog
                .profiles
                .iter()
                .any(|item| item.id == "custom-123abc-1")
        );
        assert!(catalog.validate().is_ok());
        assert_eq!(load(&path).unwrap(), catalog);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn legacy_catalog_migration_preserves_ids_names_and_storage_identity() {
        let root = std::env::temp_dir().join(format!(
            "polydeck-legacy-profile-catalog-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let path = root.join("browser-profiles.json");
        let legacy = ProfileCatalog {
            format_version: 1,
            profiles: vec![
                BrowserProfile {
                    id: "shared".into(),
                    name: "Bluesky session".into(),
                },
                BrowserProfile {
                    id: "isolated".into(),
                    name: "Reddit session".into(),
                },
                BrowserProfile {
                    id: DEFAULT_PROFILE_ID.into(),
                    name: LEGACY_GENERIC_PROFILE_NAME.into(),
                },
                BrowserProfile {
                    id: "custom-abc-1".into(),
                    name: "Photography".into(),
                },
            ],
        };
        fs::write(&path, serde_json::to_vec_pretty(&legacy).unwrap()).unwrap();

        let migrated = load(&path).unwrap();
        assert_eq!(migrated.profiles.len(), 4);
        assert!(
            migrated
                .profiles
                .iter()
                .any(|item| item.id == "shared" && item.name == "Bluesky session")
        );
        assert!(
            migrated
                .profiles
                .iter()
                .any(|item| item.id == "isolated" && item.name == "Reddit session")
        );
        assert!(
            migrated
                .profiles
                .iter()
                .any(|item| item.id == DEFAULT_PROFILE_ID && item.name == DEFAULT_PROFILE_NAME)
        );
        assert!(
            migrated
                .profiles
                .iter()
                .any(|item| item.id == "custom-abc-1" && item.name == "Photography")
        );
        assert_eq!(migrated.profiles[0].id, DEFAULT_PROFILE_ID);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            serde_json::to_string_pretty(&migrated).unwrap()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn catalog_round_trips_metadata_without_authentication_fields() {
        let root = std::env::temp_dir().join(format!(
            "polydeck-profile-catalog-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let path = root.join("browser-profiles.json");
        let mut catalog = ProfileCatalog::default();
        catalog.create("Research").unwrap();
        save(&path, &catalog).unwrap();
        assert_eq!(load(&path).unwrap(), catalog);
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.to_ascii_lowercase().contains("cookie"));
        assert!(!text.to_ascii_lowercase().contains("token"));
        let _ = fs::remove_dir_all(root);
    }
}
