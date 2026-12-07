//! Prevent concurrent Polydeck+ processes from opening the same local config
//! or WebView2 profile root. The guard is held for the entire app lifetime.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardError {
    AlreadyInUse,
    OperatingSystem(u32),
}

#[cfg(windows)]
pub struct InstanceGuard {
    handles: Vec<windows_sys::Win32::Foundation::HANDLE>,
}

#[cfg(not(windows))]
pub struct InstanceGuard;

#[cfg(windows)]
impl InstanceGuard {
    pub fn acquire(config_path: &Path, profile_root: &Path) -> Result<Self, GuardError> {
        use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr};
        use windows_sys::Win32::{
            Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SetLastError},
            System::Threading::{CreateMutexW, ReleaseMutex},
        };

        let mut handles: Vec<HANDLE> = Vec::with_capacity(2);
        for (kind, path) in [("Config", config_path), ("Profile", profile_root)] {
            let name = format!("Local\\PolydeckPlus-{kind}-{:016x}", stable_path_hash(path));
            let wide: Vec<u16> = OsStr::new(&name).encode_wide().chain(Some(0)).collect();
            unsafe { SetLastError(0) };
            let handle = unsafe { CreateMutexW(ptr::null(), 1, wide.as_ptr()) };
            if handle.is_null() {
                for held in handles.drain(..).rev() {
                    unsafe {
                        ReleaseMutex(held);
                        CloseHandle(held);
                    }
                }
                return Err(GuardError::OperatingSystem(unsafe { GetLastError() }));
            }
            let error = unsafe { GetLastError() };
            if error == ERROR_ALREADY_EXISTS {
                unsafe { CloseHandle(handle) };
                for held in handles.drain(..).rev() {
                    unsafe {
                        ReleaseMutex(held);
                        CloseHandle(held);
                    }
                }
                return Err(GuardError::AlreadyInUse);
            }
            handles.push(handle);
        }
        Ok(Self { handles })
    }
}

#[cfg(not(windows))]
impl InstanceGuard {
    pub fn acquire(_: &Path, _: &Path) -> Result<Self, GuardError> {
        Ok(Self)
    }
}

#[cfg(windows)]
impl Drop for InstanceGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::ReleaseMutex};
        for handle in self.handles.drain(..).rev() {
            unsafe {
                ReleaseMutex(handle);
                CloseHandle(handle);
            }
        }
    }
}

#[cfg(windows)]
pub fn show_already_in_use_notice() {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};

    let text: Vec<u16> = OsStr::new(
        "Another Polydeck+ instance is already using this workspace configuration or browser profile. Close it before opening this one.",
    )
    .encode_wide()
    .chain(Some(0))
    .collect();
    let caption: Vec<u16> = OsStr::new("Polydeck+")
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

#[cfg(not(windows))]
pub fn show_already_in_use_notice() {
    eprintln!("Another Polydeck+ instance already owns this configuration/profile.");
}

fn stable_path_hash(path: &Path) -> u64 {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let canonical = if absolute.exists() {
        std::fs::canonicalize(&absolute).unwrap_or(absolute.clone())
    } else if let (Some(parent), Some(file_name)) = (absolute.parent(), absolute.file_name()) {
        std::fs::canonicalize(parent)
            .map(|parent| parent.join(file_name))
            .unwrap_or(absolute.clone())
    } else {
        absolute.clone()
    };
    let identity = canonical
        .to_string_lossy()
        .replace('/', "\\")
        .to_lowercase();
    identity.bytes().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::{GuardError, InstanceGuard};
    use std::{
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn roots() -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("PolydeckGuardTest-{unique}"));
        (
            root.join("config-a/workspaces.json"),
            root.join("config-b/workspaces.json"),
            root.join("profile-a"),
            root.join("profile-b"),
        )
    }

    #[test]
    fn duplicate_config_or_profile_is_rejected_and_released_on_drop() {
        let (config_a, config_b, profile_a, profile_b) = roots();
        let first = InstanceGuard::acquire(&config_a, &profile_a).unwrap();
        assert_eq!(
            InstanceGuard::acquire(&config_a, &profile_b).err(),
            Some(GuardError::AlreadyInUse)
        );
        assert_eq!(
            InstanceGuard::acquire(&config_b, &profile_a).err(),
            Some(GuardError::AlreadyInUse)
        );
        drop(first);
        let next = InstanceGuard::acquire(&config_a, &profile_a).unwrap();
        drop(next);
    }

    #[test]
    fn independent_config_and_profile_roots_can_be_used_concurrently() {
        let (config_a, config_b, profile_a, profile_b) = roots();
        let first = InstanceGuard::acquire(&config_a, &profile_a).unwrap();
        let second = InstanceGuard::acquire(&config_b, &profile_b).unwrap();
        drop(second);
        drop(first);
    }

    #[test]
    fn config_and_profile_paths_hash_identically_across_case_aliases() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("PolydeckPathAliasTest-{unique}"));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("workspace.json");
        let alias = PathBuf::from(path.to_string_lossy().to_uppercase());
        assert_eq!(
            super::stable_path_hash(&path),
            super::stable_path_hash(&alias)
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
