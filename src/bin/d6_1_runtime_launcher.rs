use std::{
    env, fs,
    fs::OpenOptions,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

fn within(path: &Path, root: &Path) -> bool {
    path.starts_with(root)
}

fn ordinary_windows_path(path: &Path) -> PathBuf {
    let value = path.as_os_str().to_string_lossy();
    value
        .strip_prefix(r"\\?\")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.to_owned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let repo = env::current_dir()?;
    let target = ordinary_windows_path(&repo.join("target").canonicalize()?);
    let requested = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| target.join("release/polydeck-plus.exe"));
    let app = requested.canonicalize()?;
    if !within(&ordinary_windows_path(&app), &target)
        || app.file_name().is_none_or(|name| {
            !name
                .to_string_lossy()
                .eq_ignore_ascii_case("polydeck-plus.exe")
        })
    {
        return Err(r"The app executable must be target\release\polydeck-plus.exe or another Polydeck build under target/.".into());
    }
    let fixture_count = env::args()
        .skip(2)
        .find_map(|argument| argument.strip_prefix("--columns=")?.parse::<usize>().ok())
        .unwrap_or(1);
    if !(1..=4).contains(&fixture_count) {
        return Err("The disposable launcher supports one to four fixture columns.".into());
    }

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let root = target.join(format!("d6_1_ux_runtime-{stamp}"));
    let config_root = root.join("config");
    let profile_root = root.join("profiles");
    let cache_root = root.join("rss-cache");
    let diagnostics_root = root.join("diagnostics");
    fs::create_dir_all(&config_root)?;
    fs::create_dir_all(&profile_root)?;
    fs::create_dir_all(&cache_root)?;
    fs::create_dir_all(&diagnostics_root)?;
    let columns = [
        ("layout-one", "Fixture one", 0.40, "shared"),
        ("layout-two", "Fixture two", 0.30, "shared"),
        ("layout-three", "Fixture three", 0.20, "isolated"),
        ("layout-four", "Fixture four", 0.10, "generic"),
    ];
    let width_total: f64 = columns
        .iter()
        .take(fixture_count)
        .map(|column| column.2)
        .sum();
    let saved_columns: Vec<_> = columns
        .iter()
        .take(fixture_count)
        .map(|(id, title, width, profile)| {
            serde_json::json!({
                "id": id, "title": title, "url": "https://tauri.localhost/site-probe.html",
                "width": width / width_total, "profileId": profile, "kind": "website", "refreshMinutes": null
            })
        })
        .collect();
    let config = serde_json::json!({
        "formatVersion": 3, "theme": "system", "toolbarVisible": true,
        "activeWorkspaceId": "d6-1-disposable", "workspaces": [{
            "id": "d6-1-disposable", "name": "D6.1 Disposable",
            "selectedId": "layout-one", "columns": saved_columns
        }]
    });
    fs::write(
        config_root.join("workspaces.json"),
        serde_json::to_vec_pretty(&config)?,
    )?;

    let local_app_data = env::var_os("LOCALAPPDATA");
    let args = [
        "--phase-d-test-config-root",
        config_root.to_str().ok_or("config path is not UTF-8")?,
        "--phase-c-test-profile-root",
        profile_root.to_str().ok_or("profile path is not UTF-8")?,
        "--phase-d-test-rss-cache-root",
        cache_root.to_str().ok_or("cache path is not UTF-8")?,
        "--phase-d-test-diagnostics-root",
        diagnostics_root
            .to_str()
            .ok_or("diagnostics path is not UTF-8")?,
    ];
    println!("Disposable test roots verified before launch:");
    println!("  config: {}", config_root.display());
    println!("  profiles: {}", profile_root.display());
    println!("  RSS cache: {}", cache_root.display());
    println!("  diagnostics: {}", diagnostics_root.display());
    println!("  fixture columns: {fixture_count}");
    println!("  LOCALAPPDATA override: none");
    println!("  args: {}", args.join(" "));
    let log_path = diagnostics_root.join("application-stdout-stderr.log");
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)?;
    let child = Command::new(&app)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .spawn()?;
    if env::var_os("LOCALAPPDATA") != local_app_data {
        return Err("LOCALAPPDATA changed unexpectedly during launch.".into());
    }
    println!("Started {} with pid {}.", app.display(), child.id());
    println!("Startup output log: {}", log_path.display());
    println!(
        "Test data is retained under target/ for inspection and safe cleanup after normal process exit."
    );
    Ok(())
}
