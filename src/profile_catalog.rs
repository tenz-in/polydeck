use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

static TEMP_ID: AtomicU64 = AtomicU64::new(0);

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
                    id: "generic".into(),
                    name: "Generic session".into(),
                },
            ],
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
        for (id, name) in [
            ("shared", "Bluesky session"),
            ("isolated", "Reddit session"),
            ("generic", "Generic session"),
        ] {
            if !self
                .profiles
                .iter()
                .any(|item| item.id == id && item.name == name)
            {
                return Err("Built-in browser profiles cannot be removed or renamed.".into());
            }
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
        if !id.starts_with("custom-") {
            return Err("Built-in browser profiles cannot be renamed.".into());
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
    let catalog = match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<ProfileCatalog>(&bytes) {
            Ok(catalog) => catalog,
            Err(error) => {
                let backup = preserve_invalid(path).map_err(|backup_error| format!("Browser profile catalog is malformed ({error}); preservation failed ({backup_error})."))?;
                return Err(format!(
                    "Browser profile catalog is malformed and was preserved as {}.",
                    backup.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ProfileCatalog::default(),
        Err(error) => return Err(format!("Could not read browser profile catalog: {error}")),
    };
    if let Err(error) = catalog.validate() {
        let backup = preserve_invalid(path).map_err(|backup_error| format!("Browser profile catalog is invalid ({error}); preservation failed ({backup_error})."))?;
        return Err(format!(
            "Browser profile catalog is invalid and was preserved as {}.",
            backup.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    Ok(catalog)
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
    fn builtins_cannot_be_renamed_or_duplicated() {
        let mut catalog = ProfileCatalog::default();
        assert!(catalog.rename("shared", "Other").is_err());
        assert!(catalog.create("Reddit session").is_err());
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
