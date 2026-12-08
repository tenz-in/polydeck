#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("F6.2B is a Windows-only synthetic native overlay probe.");
}

#[cfg(windows)]
mod app {
    use std::{
        env,
        fs::{self, OpenOptions},
        io::Write,
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering},
        },
        thread,
        time::Duration,
    };

    use tauri::{
        LogicalPosition, LogicalSize, Manager, Webview, WebviewBuilder, WebviewUrl, Window,
        WindowBuilder,
        menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    };
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, GetWindow},
    };

    #[path = "../native_overlay.rs"]
    mod native_overlay;
    use native_overlay::OverlayHandle;

    const VIEW_COUNT: usize = 4;
    const COLUMN_WIDTH: i32 = 420;
    const HEADER_HEIGHT: i32 = 0;
    const MAX_SYNTHETIC_SCROLL_CALLS: [usize; 4] = [5, 15, 30, 60];

    struct ProbeState {
        root: PathBuf,
        log: Mutex<std::fs::File>,
        views: Mutex<Vec<Webview<tauri::Wry>>>,
        overlay: Mutex<Option<Arc<OverlayHandle>>>,
        selected: AtomicUsize,
        horizontal_offset: AtomicI32,
        active: AtomicBool,
    }

    fn parse_root() -> Result<(PathBuf, bool), String> {
        let mut args = env::args_os().skip(1);
        let mut root = None;
        let mut demo = false;
        while let Some(arg) = args.next() {
            if arg == "--user-data-root" {
                root = args.next().map(PathBuf::from);
            } else if arg == "--overlay-demo-on-start" {
                demo = true;
            } else {
                return Err("Unexpected argument; use --user-data-root <disposable path> [--overlay-demo-on-start]".into());
            }
        }
        let root =
            root.ok_or("A disposable --user-data-root is required; no default profile is used")?;
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        Ok((fs::canonicalize(root).map_err(|e| e.to_string())?, demo))
    }

    fn log(state: &ProbeState, line: &str) {
        if let Ok(mut f) = state.log.lock() {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
    }

    fn level_id(level: &str) -> Option<usize> {
        match level {
            "soft" => Some(0),
            "medium" => Some(1),
            "strong" => Some(2),
            "extreme" => Some(3),
            _ => None,
        }
    }

    fn make_fixture(
        window: &Window,
        root: &PathBuf,
        index: usize,
        state: &ProbeState,
    ) -> tauri::Result<Webview<tauri::Wry>> {
        log(
            state,
            &format!("fixture_stage=profile-create column={}", index + 1),
        );
        let profile = root.join(format!("view-{}", index + 1));
        fs::create_dir_all(&profile).map_err(tauri::Error::Io)?;
        let expected_query = format!("view={}", index + 1);
        log(
            state,
            &format!("fixture_stage=builder-create column={}", index + 1),
        );
        let builder = WebviewBuilder::new(
            format!("overlay-fixture-{}", index + 1),
            WebviewUrl::App(format!("rewind_fixture.html?{expected_query}").into()),
        )
        .use_https_scheme(true)
        .data_directory(profile)
        .devtools(false)
        .on_navigation(move |url| {
            url.scheme() == "https"
                && url.host_str() == Some("tauri.localhost")
                && url.path() == "/rewind_fixture.html"
                && url.query() == Some(expected_query.as_str())
        });
        log(
            state,
            &format!("fixture_stage=add-child column={}", index + 1),
        );
        let result = window.add_child(
            builder,
            LogicalPosition::new(index as f64 * COLUMN_WIDTH as f64, HEADER_HEIGHT as f64),
            LogicalSize::new(COLUMN_WIDTH as f64, 600.0),
        );
        if let Err(error) = &result {
            log(
                state,
                &format!("fixture_error column={} error={error}", index + 1),
            );
        }
        result
    }

    fn layout(window: &Window, state: &ProbeState) -> Result<(), String> {
        let scale = window.scale_factor().map_err(|e| e.to_string())?;
        let physical = window.inner_size().map_err(|e| e.to_string())?;
        layout_from_size(scale, physical.width, physical.height, state)
    }

    fn layout_from_size(
        scale: f64,
        physical_width: u32,
        physical_height: u32,
        state: &ProbeState,
    ) -> Result<(), String> {
        let logical_width = physical_width as f64 / scale;
        let logical_height = physical_height as f64 / scale;
        let max_offset = (VIEW_COUNT as i32 * COLUMN_WIDTH - logical_width as i32).max(0);
        let offset = state
            .horizontal_offset
            .load(Ordering::SeqCst)
            .clamp(0, max_offset);
        state.horizontal_offset.store(offset, Ordering::SeqCst);
        let views = state
            .views
            .lock()
            .map_err(|_| "fixture views unavailable")?;
        for (index, view) in views.iter().enumerate() {
            let x = index as i32 * COLUMN_WIDTH - offset;
            view.set_position(LogicalPosition::new(x as f64, HEADER_HEIGHT as f64))
                .map_err(|e| e.to_string())?;
            view.set_size(LogicalSize::new(
                COLUMN_WIDTH as f64,
                logical_height.max(240.0),
            ))
            .map_err(|e| e.to_string())?;
        }
        let selected = state.selected.load(Ordering::SeqCst).min(VIEW_COUNT - 1);
        let x_logical = selected as i32 * COLUMN_WIDTH - offset;
        let overlay = state.overlay.lock().map_err(|_| "overlay unavailable")?;
        if let Some(overlay) = overlay.as_ref() {
            overlay.update_scale(scale as f32);
            overlay.reposition(
                (x_logical as f64 * scale) as i32,
                (HEADER_HEIGHT as f64 * scale) as i32,
                (COLUMN_WIDTH as f64 * scale) as i32,
                (logical_height.max(240.0) * scale) as i32,
            );
        }
        let _ = logical_width;
        log(
            state,
            &format!(
                "layout scale={scale:.2} viewport_logical={}x{:.0} offset={offset} selected={} target_x={x_logical} overlay_aligned=true",
                logical_width as i32,
                logical_height,
                selected + 1
            ),
        );
        Ok(())
    }

    fn target_selected(state: &ProbeState, index: usize) {
        if index >= VIEW_COUNT {
            return;
        }
        if state.active.load(Ordering::SeqCst) {
            if let Ok(overlay) = state.overlay.lock() {
                if let Some(overlay) = overlay.as_ref() {
                    overlay.cancel_flag().store(true, Ordering::SeqCst);
                }
            }
            log(state, "cancel reason=target-change");
        }
        state.selected.store(index, Ordering::SeqCst);
    }

    fn start_synthetic_rewind(state: Arc<ProbeState>, level: &str) {
        let Some(level_index) = level_id(level) else {
            return;
        };
        if state
            .active
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            log(&state, "reject reason=rewind-already-active");
            return;
        }
        let index = state.selected.load(Ordering::SeqCst).min(VIEW_COUNT - 1);
        let view = match state
            .views
            .lock()
            .ok()
            .and_then(|views| views.get(index).cloned())
        {
            Some(view) => view,
            None => {
                state.active.store(false, Ordering::SeqCst);
                log(&state, "reject reason=target-view-unavailable");
                return;
            }
        };
        let overlay = match state.overlay.lock().ok().and_then(|o| o.clone()) {
            Some(overlay) => overlay,
            None => {
                state.active.store(false, Ordering::SeqCst);
                log(&state, "reject reason=overlay-unavailable");
                return;
            }
        };
        let cancel = overlay.cancel_flag();
        overlay.show(level_index as u32);
        log(
            &state,
            &format!(
                "overlay_show target={} level={level} calls={} window_hwnd_top=true",
                index + 1,
                MAX_SYNTHETIC_SCROLL_CALLS[level_index]
            ),
        );
        let state_worker = state.clone();
        thread::Builder::new()
            .name("f6-2b-synthetic-scroll".into())
            .spawn(move || {
                let mut calls = 0usize;
                let mut outcome = "complete";
                for _ in 0..MAX_SYNTHETIC_SCROLL_CALLS[level_index] {
                    if cancel.load(Ordering::SeqCst) {
                        outcome = "cancelled";
                        break;
                    }
                    if view
                        .eval("window.scrollBy(0, Math.max(1, window.innerHeight));")
                        .is_err()
                    {
                        outcome = "fixture-eval-failed";
                        break;
                    }
                    calls += 1;
                    thread::sleep(Duration::from_millis(50));
                }
                overlay.hide();
                state_worker.active.store(false, Ordering::SeqCst);
                log(
                    &state_worker,
                    &format!(
                        "overlay_hide target={} outcome={outcome} calls={calls}",
                        index + 1
                    ),
                );
            })
            .ok();
    }

    fn start_overlay_demo(state: Arc<ProbeState>) {
        if state
            .active
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let overlay = state.overlay.lock().ok().and_then(|o| o.clone());
        let Some(overlay) = overlay else {
            state.active.store(false, Ordering::SeqCst);
            return;
        };
        let cancel = overlay.cancel_flag();
        overlay.show(2);
        log(
            &state,
            "overlay_show target=1 level=strong operation=overlay-only limit_ms=30000",
        );
        let worker_state = state.clone();
        thread::Builder::new()
            .name("f6-2b-overlay-demo".into())
            .spawn(move || {
                let start = std::time::Instant::now();
                while start.elapsed() < Duration::from_secs(30) && !cancel.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(25));
                }
                overlay.hide();
                let outcome = if cancel.load(Ordering::SeqCst) {
                    "cancelled"
                } else {
                    "complete"
                };
                worker_state.active.store(false, Ordering::SeqCst);
                log(
                    &worker_state,
                    &format!("overlay_hide target=1 outcome={outcome} operation=overlay-only"),
                );
            })
            .ok();
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let (root, demo_on_start) = parse_root().map_err(std::io::Error::other)?;
        let log_path = root.join("f6-2b-overlay-runtime.jsonl");
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)?;
        let _ = writeln!(
            file,
            "run_start synthetic_only=true pid={}",
            std::process::id()
        );
        let _ = file.flush();
        let panic_log_path = log_path.clone();
        std::panic::set_hook(Box::new(move |_| {
            if let Ok(mut panic_log) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&panic_log_path)
            {
                let _ = writeln!(panic_log, "panic_detected=true");
                let _ = panic_log.flush();
            }
        }));
        let state = Arc::new(ProbeState {
            root: root.clone(),
            log: Mutex::new(file),
            views: Mutex::new(Vec::new()),
            overlay: Mutex::new(None),
            selected: AtomicUsize::new(0),
            horizontal_offset: AtomicI32::new(0),
            active: AtomicBool::new(false),
        });
        let state_setup = state.clone();
        let startup_failure = Arc::new(Mutex::new(None::<String>));
        let startup_failure_setup = startup_failure.clone();
        let result = tauri::Builder::default()
            .setup(move |app| {
                let mut stage = String::from("window-create");
                let setup_result: Result<(), Box<dyn std::error::Error>> = (|| {
                    log(&state_setup, "setup stage=window-create");
                    let window = WindowBuilder::new(app, "f6-2b-overlay")
                        .title("F6.2B — Synthetic Native Overlay Prototype")
                        .inner_size(1180.0, 760.0)
                        .build()?;
                    let mut views = Vec::new();
                    for index in 0..VIEW_COUNT {
                        stage = format!("fixture-create column={}", index + 1);
                        log(&state_setup, &format!("setup stage={stage}"));
                        views.push(make_fixture(&window, &state_setup.root, index, &state_setup)?);
                        log(&state_setup, &format!("setup stage=fixture-created column={}", index + 1));
                    }
                    stage = String::from("overlay-create");
                    let scale = window.scale_factor()? as f32;
                    let physical = window.inner_size()?;
                    let logical_height = physical.height as f32 / scale;
                    let hwnd = window.hwnd()?.0 as HWND;
                    let asset = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icon_rewind.gif");
                    log(&state_setup, &format!("setup stage=overlay-create gif_present={}", asset.is_file()));
                    let overlay = unsafe { OverlayHandle::create(hwnd, 0, 0, (COLUMN_WIDTH as f32 * scale) as i32, (logical_height * scale) as i32, scale, &asset) }.map_err(std::io::Error::other)?;
                    log(&state_setup, "setup stage=overlay-created");
                    let frame_count = overlay.frame_count();
                    let overlay = Arc::new(overlay);
                    state_setup.views.lock().unwrap().extend(views);
                    *state_setup.overlay.lock().unwrap() = Some(overlay);
                    state_setup.horizontal_offset.store(0, Ordering::SeqCst);
                    stage = String::from("initial-layout");
                    layout(&window, &state_setup).map_err(std::io::Error::other)?;
                    let mut child = unsafe { GetWindow(hwnd, GW_CHILD) };
                    let mut child_count = 0usize;
                    while !child.is_null() && child_count < 128 {
                        child_count += 1;
                        child = unsafe { GetWindow(child, GW_HWNDNEXT) };
                    }
                    log(&state_setup, &format!("ready window_child_count={child_count} overlay_surface=owned-nonactivating-layered-popup overlay_native_z_order=not-enumerated scale={scale:.2} asset_frames={frame_count}"));

                    stage = String::from("menu-create");
                    log(&state_setup, &format!("setup stage={stage}"));
                    let target_items: Vec<MenuItem<tauri::Wry>> = (1..=4).map(|n| MenuItem::with_id(app, format!("target-{n}"), format!("Target synthetic column {n}"), true, None::<&str>)).collect::<tauri::Result<_>>()?;
                    let target_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = target_items.iter().map(|x| x as _).collect();
                    let target_menu = Submenu::with_items(app, "Target", true, &target_refs)?;
                    let levels = [("soft", "Soft"), ("medium", "Medium"), ("strong", "Strong"), ("extreme", "Extreme")];
                    let level_items: Vec<MenuItem<tauri::Wry>> = levels.iter().map(|(id, label)| MenuItem::with_id(app, format!("run-{id}"), *label, true, None::<&str>)).collect::<tauri::Result<_>>()?;
                    let level_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = level_items.iter().map(|x| x as _).collect();
                    let rewind_menu = Submenu::with_items(app, "Run bounded synthetic rewind", true, &level_refs)?;
                    let prev = MenuItem::with_id(app, "previous", "Previous workspace segment", true, None::<&str>)?;
                    let next = MenuItem::with_id(app, "next", "Next workspace segment", true, None::<&str>)?;
                    let cancel = MenuItem::with_id(app, "cancel", "Cancel Rewind", true, None::<&str>)?;
                    let sep = PredefinedMenuItem::separator(app)?;
                    let menu = Menu::with_items(app, &[&target_menu, &rewind_menu, &sep, &prev, &next, &cancel])?;
                    stage = String::from("menu-attach");
                    window.set_menu(menu)?;
                    if demo_on_start {
                        start_overlay_demo(state_setup.clone());
                    }
                    Ok(())
                })();
                if let Err(error) = &setup_result {
                    let detail = format!("startup_error stage={stage} error={error}");
                    log(&state_setup, &detail);
                    if let Ok(mut failure) = startup_failure_setup.lock() {
                        *failure = Some(detail);
                    }
                }
                setup_result
            })
            .on_window_event({
                let state = state.clone();
                move |window, event| {
                    if matches!(event, tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_) | tauri::WindowEvent::ScaleFactorChanged { .. }) {
                        let _ = layout(window, &state);
                    }
                }
            })
            .on_menu_event({
                let state = state.clone();
                move |app, event| {
                    let Some(window) = app.get_webview_window("f6-2b-overlay") else {
                        return;
                    };
                    let id = event.id().0.as_str();
                    if let Some(target) = id.strip_prefix("target-").and_then(|n| n.parse::<usize>().ok()) {
                        target_selected(&state, target.saturating_sub(1));
                        let dims = window.scale_factor().ok().zip(window.inner_size().ok());
                        if let Some((scale, size)) = dims {
                            let _ = layout_from_size(scale, size.width, size.height, &state);
                        }
                        log(&state, &format!("target_selected={target}"));
                    } else if let Some(level) = id.strip_prefix("run-") {
                        start_synthetic_rewind(state.clone(), level);
                    } else if id == "previous" || id == "next" {
                        let amount = if id == "previous" { -COLUMN_WIDTH } else { COLUMN_WIDTH };
                        state.horizontal_offset.fetch_add(amount, Ordering::SeqCst);
                        let dims = window.scale_factor().ok().zip(window.inner_size().ok());
                        if let Some((scale, size)) = dims {
                            let _ = layout_from_size(scale, size.width, size.height, &state);
                        }
                    } else if id == "cancel" {
                        if let Ok(overlay) = state.overlay.lock() { if let Some(overlay) = overlay.as_ref() { overlay.cancel_flag().store(true, Ordering::SeqCst); } }
                        log(&state, "cancel reason=native-menu");
                    }
                }
            })
            .build(tauri::generate_context!());

        let result = match result {
            Ok(app) => app,
            Err(error) => {
                let detail = startup_failure
                    .lock()
                    .ok()
                    .and_then(|failure| failure.clone())
                    .unwrap_or_else(|| format!("startup_error stage=tauri-build error={error}"));
                log(&state, &detail);
                return Err(Box::new(std::io::Error::other(format!(
                    "{detail}\nDiagnostic trace: {}",
                    log_path.display()
                ))));
            }
        };

        result.run(move |_, event| {
            if let tauri::RunEvent::Exit = event {
                if let Ok(overlay) = state.overlay.lock() {
                    if let Some(overlay) = overlay.as_ref() {
                        overlay.cancel_flag().store(true, Ordering::SeqCst);
                        overlay.hide();
                        overlay.destroy();
                    }
                }
                state.active.store(false, Ordering::SeqCst);
                log(&state, "exit=normal");
            }
        });
        Ok(())
    }

    pub fn show_startup_error(error: &str) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let title: Vec<u16> = "F6.2B Overlay Prototype\0".encode_utf16().collect();
        let message: Vec<u16> = format!(
            "The synthetic overlay prototype could not start.\n\n{error}\n\nA runtime trace is written to the disposable root only after that root is accepted. Argument and root errors happen before a trace can be created."
        )
        .encode_utf16()
        .chain(Some(0))
        .collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{MAX_SYNTHETIC_SCROLL_CALLS, level_id};
        #[test]
        fn levels_are_bounded_and_exact() {
            assert_eq!(
                level_id("soft").map(|i| MAX_SYNTHETIC_SCROLL_CALLS[i]),
                Some(5)
            );
            assert_eq!(
                level_id("medium").map(|i| MAX_SYNTHETIC_SCROLL_CALLS[i]),
                Some(15)
            );
            assert_eq!(
                level_id("strong").map(|i| MAX_SYNTHETIC_SCROLL_CALLS[i]),
                Some(30)
            );
            assert_eq!(
                level_id("extreme").map(|i| MAX_SYNTHETIC_SCROLL_CALLS[i]),
                Some(60)
            );
            assert_eq!(level_id("other"), None);
        }
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = app::run() {
        eprintln!("F6.2B overlay probe error: {error}");
        app::show_startup_error(&error.to_string());
        std::process::exit(1);
    }
}
