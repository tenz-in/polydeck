#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("F6.1 is a Windows-only native WebView2 probe.");
}

#[cfg(windows)]
mod probe {
    use std::{
        env,
        fs::{self, OpenOptions},
        io::Write,
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        },
        thread,
        time::{Duration, Instant},
    };

    use tauri::{
        LogicalPosition, LogicalSize, Webview, WebviewBuilder, WebviewUrl, Window, WindowBuilder,
        menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    };
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
        ICoreWebView2CompositionController, ICoreWebView2Controller,
    };
    use windows::{Win32::Foundation::POINT, core::Interface};

    const BATCH_SIZE: usize = 12;
    const MAX_WHEEL_INPUTS: usize = 900;
    const MAX_DURATION: Duration = Duration::from_secs(35);

    struct ProbeState {
        root: PathBuf,
        views: Mutex<Vec<Webview<tauri::Wry>>>,
        selected: AtomicUsize,
        active: AtomicBool,
        cancelled: AtomicBool,
        operation: AtomicU64,
        log: Mutex<std::fs::File>,
    }

    fn parse_root() -> Result<PathBuf, String> {
        let mut args = env::args_os().skip(1);
        let mut root = None;
        while let Some(arg) = args.next() {
            if arg == "--user-data-root" {
                root = args.next().map(PathBuf::from);
            } else {
                return Err(format!("Unexpected argument: {}", arg.to_string_lossy()));
            }
        }
        let root = root.ok_or(
            "Pass --user-data-root with a disposable directory; no default profile is used.",
        )?;
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        fs::canonicalize(root).map_err(|e| e.to_string())
    }

    fn log(state: &ProbeState, line: &str) {
        if let Ok(mut file) = state.log.lock() {
            let _ = writeln!(file, "{}", line);
            let _ = file.flush();
        }
    }

    fn intensity_steps(level: &str, viewport_height_dip: f64) -> Option<(usize, f64)> {
        let heights = match level {
            "soft" => 5.0,
            "medium" => 15.0,
            "strong" => 30.0,
            "extreme" => 60.0,
            _ => return None,
        };
        // Provisional calibration: one wheel notch is estimated as 54 CSS px
        // (three system lines at 18 px). Owner calibration is still required.
        let steps = ((heights * viewport_height_dip) / 54.0).ceil() as usize;
        Some((steps.clamp(1, MAX_WHEEL_INPUTS), heights))
    }

    fn send_one_wheel(view: &Webview<tauri::Wry>) -> Result<&'static str, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        view.with_webview(move |platform| unsafe {
            let controller: ICoreWebView2Controller = platform.controller();
            let composition: Result<ICoreWebView2CompositionController, _> = controller.cast();
            let result = composition
                .map_err(|_| {
                    "windowed Wry controller does not expose ICoreWebView2CompositionController"
                        .to_owned()
                })
                .and_then(|composition| {
                    let mut bounds = windows::Win32::Foundation::RECT::default();
                    controller.Bounds(&mut bounds).map_err(|e| e.to_string())?;
                    let point = POINT {
                        x: (bounds.right - bounds.left) / 2,
                        y: (bounds.bottom - bounds.top) / 2,
                    };
                    composition
                        .SendMouseInput(
                            COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL,
                            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(0),
                            (-120i32) as u32,
                            point,
                        )
                        .map_err(|e| e.to_string())?;
                    Ok("ICoreWebView2CompositionController.SendMouseInput")
                });
            let _ = tx.send(result);
        })
        .map_err(|e| e.to_string())?;
        Ok(rx
            .recv_timeout(Duration::from_secs(1))
            .map_err(|_| "native input dispatch did not complete within one second".to_owned())?
            .map_err(|e| e)?)
    }

    fn cancel(state: &ProbeState, why: &str) {
        state.cancelled.store(true, Ordering::SeqCst);
        log(state, &format!("cancel_requested reason={why}"));
    }

    fn start_rewind(state: Arc<ProbeState>, index: usize, level: &str) {
        if index >= 4 {
            log(&state, "reject target=out-of-range");
            return;
        }
        if state
            .active
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            log(&state, "reject reason=rewind-already-active");
            return;
        }
        state.cancelled.store(false, Ordering::SeqCst);
        state.selected.store(index, Ordering::SeqCst);
        let operation = state.operation.fetch_add(1, Ordering::SeqCst) + 1;
        let view = match state
            .views
            .lock()
            .ok()
            .and_then(|views| views.get(index).cloned())
        {
            Some(view) => view,
            None => {
                state.active.store(false, Ordering::SeqCst);
                log(&state, "reject reason=target-webview-unavailable");
                return;
            }
        };
        let state_for_worker = state.clone();
        let level = level.to_owned();
        let (steps, height_count) = intensity_steps(&level, 760.0).expect("menu levels are fixed");
        let _ = thread::Builder::new().name("f6-1-rewind-fixture".into()).spawn(move || {
            let started = Instant::now();
            let mut sent = 0usize;
            log(&state_for_worker, &format!("start op={operation} target={} level={level} provisional_viewports={height_count} inputs={steps}", index + 1));
            for batch_start in (0..steps).step_by(BATCH_SIZE) {
                if state_for_worker.cancelled.load(Ordering::SeqCst) || started.elapsed() >= MAX_DURATION {
                    break;
                }
                let end = (batch_start + BATCH_SIZE).min(steps);
                for _ in batch_start..end {
                    if state_for_worker.cancelled.load(Ordering::SeqCst) || started.elapsed() >= MAX_DURATION { break; }
                    match send_one_wheel(&view) {
                        Ok(path) => { sent += 1; if sent == 1 { log(&state_for_worker, &format!("input_path={path}")); } }
                        Err(error) => { log(&state_for_worker, &format!("dispatch_failure op={operation} error={error}")); state_for_worker.cancelled.store(true, Ordering::SeqCst); break; }
                    }
                }
                if end < steps && !state_for_worker.cancelled.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(160));
                }
            }
            log(&state_for_worker, &format!("finish op={operation} target={} sent={sent} elapsed_ms={} cancelled={}", index + 1, started.elapsed().as_millis(), state_for_worker.cancelled.load(Ordering::SeqCst)));
            state_for_worker.active.store(false, Ordering::SeqCst);
        });
    }

    fn make_fixture(
        window: &Window,
        root: &PathBuf,
        index: usize,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        state: Arc<Mutex<Vec<String>>>,
    ) -> tauri::Result<Webview<tauri::Wry>> {
        let profile = root.join(format!("view-{}", index + 1));
        fs::create_dir_all(&profile).map_err(tauri::Error::Io)?;
        let ready_state = state.clone();
        let builder = WebviewBuilder::new(
            format!("fixture-{}", index + 1),
            WebviewUrl::App(format!("rewind_fixture.html?view={}", index + 1).into()),
        )
        .use_https_scheme(true)
        .data_directory(profile)
        .devtools(false)
        .on_navigation(|url| {
            url.scheme() == "https"
                && url.host_str() == Some("tauri.localhost")
                && url.path() == "/rewind_fixture.html"
                && url
                    .query()
                    .is_some_and(|q| matches!(q, "view=1" | "view=2" | "view=3" | "view=4"))
        })
        .on_document_title_changed(move |_, title| {
            if title.starts_with("view-") && title.len() < 96 {
                if let Ok(mut rows) = ready_state.lock() {
                    rows.push(title);
                }
            }
        });
        window.add_child(builder, LogicalPosition::new(x, y), LogicalSize::new(w, h))
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let root = parse_root().map_err(std::io::Error::other)?;
        let log_path = root.join("f6-1-runtime.jsonl");
        let log_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)?;
        let state = Arc::new(ProbeState {
            root: root.clone(),
            views: Mutex::new(Vec::new()),
            selected: AtomicUsize::new(0),
            active: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            operation: AtomicU64::new(0),
            log: Mutex::new(log_file),
        });
        let setup_state = state.clone();
        let page_titles = Arc::new(Mutex::new(Vec::<String>::new()));
        let titles_for_setup = page_titles.clone();
        let mut view_storage = Vec::new();

        let result = tauri::Builder::default()
            .setup(move |app| {
                let window = WindowBuilder::new(app, "f6-1-rewind")
                    .title("F6.1 — Synthetic Feed Rewind Prototype")
                    .inner_size(1440.0, 900.0)
                    .build()?;
                let dimensions = [
                    (0.0, 28.0, 710.0, 425.0),
                    (720.0, 28.0, 710.0, 425.0),
                    (0.0, 458.0, 710.0, 425.0),
                    (720.0, 458.0, 710.0, 425.0),
                ];
                for (index, (x, y, w, h)) in dimensions.into_iter().enumerate() {
                    let view = make_fixture(
                        &window,
                        &setup_state.root,
                        index,
                        x,
                        y,
                        w,
                        h,
                        titles_for_setup.clone(),
                    )?;
                    view_storage.push(view);
                }

                let target_items: Vec<MenuItem<tauri::Wry>> = (1..=4)
                    .map(|i| {
                        MenuItem::with_id(
                            app,
                            format!("target-{i}"),
                            format!("Target synthetic column {i}"),
                            true,
                            None::<&str>,
                        )
                    })
                    .collect::<tauri::Result<_>>()?;
                let target_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> =
                    target_items.iter().map(|x| x as _).collect();
                let target_menu = Submenu::with_items(app, "Target column", true, &target_refs)?;
                let labels = [
                    ("soft", "Soft — approx. 5 viewport heights"),
                    ("medium", "Medium — approx. 15 viewport heights"),
                    ("strong", "Strong — approx. 30 viewport heights"),
                    ("extreme", "Extreme — approx. 60 viewport heights"),
                ];
                let level_items: Vec<MenuItem<tauri::Wry>> = labels
                    .iter()
                    .map(|(id, label)| {
                        MenuItem::with_id(app, format!("rewind-{id}"), *label, true, None::<&str>)
                    })
                    .collect::<tauri::Result<_>>()?;
                let level_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> =
                    level_items.iter().map(|x| x as _).collect();
                let rewind_menu = Submenu::with_items(app, "Feed Rewind", true, &level_refs)?;
                let separator = PredefinedMenuItem::separator(app)?;
                let cancel_item =
                    MenuItem::with_id(app, "cancel-rewind", "Cancel Rewind", true, None::<&str>)?;
                let menu =
                    Menu::with_items(app, &[&target_menu, &rewind_menu, &separator, &cancel_item])?;
                window.set_menu(menu)?;
                let _ = window.set_size(tauri::Size::Logical(LogicalSize::new(1440.0, 900.0)));
                setup_state
                    .views
                    .lock()
                    .map_err(|_| std::io::Error::other("view list unavailable"))?
                    .extend(view_storage.drain(..));
                setup_state.selected.store(0, Ordering::SeqCst);
                log(
                    &setup_state,
                    &format!(
                        "ready window={} views=4 isolated_root={}",
                        window.label(),
                        setup_state.root.display()
                    ),
                );
                start_metrics(setup_state.clone(), titles_for_setup);
                Ok(())
            })
            .on_menu_event({
                let menu_state = state.clone();
                move |app, event| {
                    let id = event.id().0.as_str();
                    if let Some(index) = id
                        .strip_prefix("target-")
                        .and_then(|s| s.parse::<usize>().ok())
                        .filter(|n| (1..=4).contains(n))
                    {
                        menu_state.selected.store(index - 1, Ordering::SeqCst);
                        log(&menu_state, &format!("target_selected={index}"));
                    } else if let Some(level) = id.strip_prefix("rewind-") {
                        start_rewind(
                            menu_state.clone(),
                            menu_state.selected.load(Ordering::SeqCst),
                            level,
                        );
                    } else if id == "cancel-rewind" {
                        cancel(&menu_state, "native-menu-cancel");
                    }
                    let _ = app;
                }
            })
            .build(tauri::generate_context!())?;

        result.run(move |_, event| {
            if let tauri::RunEvent::Exit = event {
                cancel(&state, "application-exit");
                log(&state, "exit_requested=normal");
            }
        });
        Ok(())
    }

    fn start_metrics(state: Arc<ProbeState>, titles: Arc<Mutex<Vec<String>>>) {
        thread::spawn(move || {
            let started = Instant::now();
            let mut prior = 0usize;
            loop {
                thread::sleep(Duration::from_millis(250));
                let count = titles.lock().map(|rows| rows.len()).unwrap_or(prior);
                if count > prior {
                    log(
                        &state,
                        &format!(
                            "fixture_title_events={} elapsed_ms={}",
                            count - prior,
                            started.elapsed().as_millis()
                        ),
                    );
                    prior = count;
                }
                if started.elapsed() >= Duration::from_secs(60 * 60) {
                    break;
                }
            }
        });
    }

    #[cfg(test)]
    mod tests {
        use super::intensity_steps;

        #[test]
        fn provisional_levels_map_to_bounded_viewport_distances() {
            let height = 760.0;
            assert_eq!(intensity_steps("soft", height), Some((71, 5.0)));
            assert_eq!(intensity_steps("medium", height), Some((212, 15.0)));
            assert_eq!(intensity_steps("strong", height), Some((423, 30.0)));
            assert_eq!(intensity_steps("extreme", height), Some((845, 60.0)));
            assert_eq!(intensity_steps("unknown", height), None);
        }

        #[test]
        fn excessive_viewport_estimate_is_capped() {
            assert_eq!(intensity_steps("extreme", 10_000.0), Some((900, 60.0)));
        }
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = probe::run() {
        eprintln!("F6.1 probe error: {error}");
        std::process::exit(1);
    }
}
