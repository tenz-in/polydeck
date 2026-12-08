#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("F6.2A is a Windows-only native WebView2 probe.");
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
    use webview2_com::{
        CallDevToolsProtocolMethodCompletedHandler,
        Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2Controller},
    };
    use windows::core::HSTRING;
    const MAX_SCROLL_CALLS: u32 = 60;
    const MAX_VIEWPORT_CSS: f64 = 4096.0;
    const MAX_STEP_CSS: f64 = 4096.0;
    const LOADING_PAUSE: Duration = Duration::from_millis(180);
    const MAX_DURATION: Duration = Duration::from_secs(35);

    struct ProbeState {
        root: PathBuf,
        views: Mutex<Vec<Option<Webview<tauri::Wry>>>>,
        selected: AtomicUsize,
        active_target: AtomicUsize,
        generations: [AtomicU64; 4],
        active: AtomicBool,
        cancelled: AtomicBool,
        shutting_down: AtomicBool,
        operation: AtomicU64,
        callback_gate: Arc<CallbackGate>,
        started_at: Mutex<Option<Instant>>,
        cancel_elapsed_ms: AtomicU64,
        log: Mutex<std::fs::File>,
    }

    /// One global lease for all CDP requests issued by this isolated Rewind
    /// controller. A Rust timeout never releases the lease; only the actual
    /// WebView2 completion callback does. If it never arrives, Rewind remains
    /// disabled for the lifetime of this process.
    #[derive(Default)]
    struct CallbackGate {
        next_id: AtomicU64,
        outstanding: AtomicU64,
    }

    impl CallbackGate {
        fn reserve(&self) -> Option<u64> {
            let mut id = self.next_id.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
            if id == 0 {
                id = self.next_id.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
            }
            self.outstanding
                .compare_exchange(0, id, Ordering::SeqCst, Ordering::SeqCst)
                .ok()
                .map(|_| id)
        }

        fn complete(&self, id: u64) -> bool {
            self.outstanding
                .compare_exchange(id, 0, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        }

        fn has_outstanding(&self) -> bool {
            self.outstanding.load(Ordering::SeqCst) != 0
        }
    }

    fn operation_is_current(
        expected_operation: u64,
        current_operation: u64,
        expected_generation: u64,
        current_generation: u64,
        cancelled: bool,
        shutting_down: bool,
        target_available: bool,
    ) -> bool {
        expected_operation == current_operation
            && expected_generation == current_generation
            && !cancelled
            && !shutting_down
            && target_available
    }

    fn target_available(state: &ProbeState, index: usize) -> bool {
        state
            .views
            .lock()
            .ok()
            .and_then(|views| views.get(index).map(Option::is_some))
            .unwrap_or(false)
    }

    fn current_operation(
        state: &ProbeState,
        index: usize,
        operation: u64,
        generation: u64,
    ) -> bool {
        operation_is_current(
            operation,
            state.operation.load(Ordering::SeqCst),
            generation,
            state.generations[index].load(Ordering::SeqCst),
            state.cancelled.load(Ordering::SeqCst),
            state.shutting_down.load(Ordering::SeqCst),
            target_available(state, index),
        )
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

    fn intensity_viewports(level: &str) -> Option<u32> {
        match level {
            "soft" => Some(5),
            "medium" => Some(15),
            "strong" => Some(30),
            "extreme" => Some(60),
            _ => return None,
        }
    }

    fn fixed_scroll_script(delta_css: u32) -> Option<String> {
        if delta_css == 0 || f64::from(delta_css) > MAX_STEP_CSS {
            return None;
        }
        Some(format!(
            "(()=>{{window.scrollBy(0,{delta_css});return window.scrollY}})()"
        ))
    }

    fn cdp_call(
        callback_gate: &Arc<CallbackGate>,
        view: &Webview<tauri::Wry>,
        method_name: &'static str,
        parameters: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let request_id = callback_gate
            .reserve()
            .ok_or("A prior WebView2 DevTools request is still unresolved")?;
        let method_name = HSTRING::from(method_name);
        let parameters = HSTRING::from(parameters.to_string());
        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<String, String>>(1);
        let tx_for_callback = tx.clone();
        let tx_for_dispatch_error = tx.clone();
        let callback_gate_for_dispatch = callback_gate.clone();
        let callback_gate_for_callback = callback_gate.clone();
        let result = view.with_webview(move |platform| unsafe {
            let result = (|| -> windows::core::Result<()> {
                let controller: ICoreWebView2Controller = platform.controller();
                let core: ICoreWebView2 = controller.CoreWebView2()?;
                let callback = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                    move |status, response| {
                        let result = status
                            .map(|_| response)
                            .map_err(|_| "CDP completion failed".to_owned());
                        // This is the only normal path that releases the gate.
                        // The callback captures only the small gate and its
                        // one-shot channel, never ProbeState or UI objects.
                        callback_gate_for_callback.complete(request_id);
                        let _ = tx_for_callback.send(result);
                        Ok(())
                    },
                ));
                core.CallDevToolsProtocolMethod(&method_name, &parameters, &callback)
            })();
            if let Err(error) = result {
                // `with_webview` confirms queuing, not execution. The COM
                // request runs later on the UI thread, so its failure travels
                // over the response channel rather than a synchronous flag.
                callback_gate_for_dispatch.complete(request_id);
                let _ = tx_for_dispatch_error
                    .send(Err(format!("CDP request submission failed: {error}")));
            }
        });
        if result.is_err() {
            callback_gate.complete(request_id);
            return Err("WebView dispatch failed".to_owned());
        }
        let raw = rx
            .recv_timeout(Duration::from_secs(1))
            .map_err(|_| "CDP callback timed out; request remains outstanding".to_owned())??;
        serde_json::from_str(&raw).map_err(|_| "CDP response was not valid JSON".to_owned())
    }

    fn create_isolated_world(
        callback_gate: &Arc<CallbackGate>,
        view: &Webview<tauri::Wry>,
    ) -> Result<i64, String> {
        cdp_call(callback_gate, view, "Page.enable", serde_json::json!({}))?;
        cdp_call(callback_gate, view, "Runtime.enable", serde_json::json!({}))?;
        let tree = cdp_call(
            callback_gate,
            view,
            "Page.getFrameTree",
            serde_json::json!({}),
        )?;
        let frame_id = tree
            .pointer("/frameTree/frame/id")
            .and_then(serde_json::Value::as_str)
            .filter(|value| {
                !value.is_empty()
                    && value.len() <= 128
                    && value.is_ascii()
                    && value
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':'))
            })
            .ok_or("CDP main-frame identifier was invalid")?;
        let world = cdp_call(
            callback_gate,
            view,
            "Page.createIsolatedWorld",
            serde_json::json!({
                "frameId": frame_id,
                "worldName": "polydeck-f62-rewind",
                "grantUniveralAccess": false
            }),
        )?;
        let context = world
            .get("executionContextId")
            .and_then(serde_json::Value::as_i64)
            .filter(|value| (1..=i32::MAX as i64).contains(value))
            .ok_or("CDP isolated execution context was invalid")?;
        Ok(context)
    }

    fn evaluate_in_isolated_world(
        callback_gate: &Arc<CallbackGate>,
        view: &Webview<tauri::Wry>,
        context_id: i64,
        expression: String,
    ) -> Result<serde_json::Value, String> {
        let result = cdp_call(
            callback_gate,
            view,
            "Runtime.evaluate",
            serde_json::json!({
                "expression": expression,
                "contextId": context_id,
                "returnByValue": true,
                "awaitPromise": false
            }),
        )?;
        if result.get("exceptionDetails").is_some() {
            return Err("isolated execution reported an exception".into());
        }
        result
            .get("result")
            .and_then(|value| value.get("value"))
            .cloned()
            .ok_or_else(|| "isolated execution returned no value".into())
    }

    fn evaluate_number(
        callback_gate: &Arc<CallbackGate>,
        view: &Webview<tauri::Wry>,
        context_id: i64,
        expression: String,
    ) -> Result<f64, String> {
        let number = evaluate_in_isolated_world(callback_gate, view, context_id, expression)?
            .as_f64()
            .ok_or("isolated result was not a JSON number")?;
        if !number.is_finite() || number < 0.0 || number > MAX_VIEWPORT_CSS * 1_000.0 {
            return Err("isolated result was outside numeric bounds".into());
        }
        Ok(number)
    }

    fn cancel(state: &ProbeState, why: &str) {
        if !state.active.load(Ordering::SeqCst) {
            return;
        }
        state.cancelled.store(true, Ordering::SeqCst);
        state.operation.fetch_add(1, Ordering::SeqCst);
        let elapsed_ms = state
            .started_at
            .lock()
            .ok()
            .and_then(|started| {
                started
                    .as_ref()
                    .map(|instant| instant.elapsed().as_millis())
            })
            .unwrap_or(0) as u64;
        state.cancel_elapsed_ms.store(elapsed_ms, Ordering::SeqCst);
        log(
            state,
            &format!("cancel_requested reason={why} elapsed_ms={elapsed_ms}"),
        );
    }

    fn close_target(state: &ProbeState, index: usize) {
        if index >= 4 {
            return;
        }
        if state.active_target.load(Ordering::SeqCst) == index {
            cancel(state, "target-view-closed");
        }
        let view = state
            .views
            .lock()
            .ok()
            .and_then(|mut views| views.get_mut(index).and_then(Option::take));
        match view {
            Some(view) => match view.close() {
                Ok(()) => log(state, &format!("target_view_closed column={}", index + 1)),
                Err(error) => log(
                    state,
                    &format!(
                        "target_view_close_failure column={} error={error}",
                        index + 1
                    ),
                ),
            },
            None => log(
                state,
                &format!("target_view_already_closed column={}", index + 1),
            ),
        }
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
        if state.shutting_down.load(Ordering::SeqCst) {
            state.active.store(false, Ordering::SeqCst);
            log(&state, "reject reason=application-shutting-down");
            return;
        }
        if state.callback_gate.has_outstanding() {
            state.active.store(false, Ordering::SeqCst);
            log(&state, "reject reason=unresolved-devtools-callback");
            return;
        }
        let Some(viewports) = intensity_viewports(level) else {
            state.active.store(false, Ordering::SeqCst);
            log(&state, "reject reason=invalid-intensity");
            return;
        };
        state.cancelled.store(false, Ordering::SeqCst);
        state.cancel_elapsed_ms.store(u64::MAX, Ordering::SeqCst);
        state.selected.store(index, Ordering::SeqCst);
        state.active_target.store(index, Ordering::SeqCst);
        let operation = state.operation.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = state.generations[index].load(Ordering::SeqCst);
        let view = match state
            .views
            .lock()
            .ok()
            .and_then(|views| views.get(index).and_then(Option::as_ref).cloned())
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
        if let Ok(mut started) = state.started_at.lock() {
            *started = Some(Instant::now());
        }
        let worker_result = thread::Builder::new()
            .name("f6-2a-document-scroll".into())
            .spawn(move || {
                let started = Instant::now();
                let mut calls = 0u32;
                let mut total_moved = 0.0f64;
                let mut dispatch_total = Duration::ZERO;
                let mut outcome = "complete";
                log(
                    &state_for_worker,
                    &format!(
                        "start op={operation} target={} level={level} viewport_count={viewports} generation={generation}",
                        index + 1
                    ),
                );
                let result = (|| -> Result<(), String> {
                    let callback_gate = &state_for_worker.callback_gate;
                    let context_id = create_isolated_world(callback_gate, &view)?;
                    if !current_operation(&state_for_worker, index, operation, generation) {
                        outcome = "stale_operation";
                        return Ok(());
                    }
                    let viewport = evaluate_number(
                        callback_gate,
                        &view,
                        context_id,
                        "window.innerHeight".to_owned(),
                    )?;
                    if !(1.0..=MAX_VIEWPORT_CSS).contains(&viewport) {
                        return Err("viewport height outside allowed range".to_owned());
                    }
                    let initial_y = evaluate_number(
                        callback_gate,
                        &view,
                        context_id,
                        "window.scrollY".to_owned(),
                    )?;
                    if index == 0 {
                        let hostile_probe = evaluate_in_isolated_world(
                            callback_gate,
                            &view,
                            context_id,
                            "(()=>({pageGlobalAbsent:typeof window.__polydeckF62MainMarker==='undefined',domMarker:document.documentElement.dataset.polydeckF62Shared||'',patchCalls:Number(document.documentElement.dataset.polydeckF62PatchCalls||'0')}))()".to_owned(),
                        )?;
                        let page_global_absent = hostile_probe
                            .get("pageGlobalAbsent")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false);
                        let dom_shared = hostile_probe
                            .get("domMarker")
                            .and_then(serde_json::Value::as_str)
                            == Some("shared-dom-marker");
                        let patch_calls = hostile_probe
                            .get("patchCalls")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(u64::MAX);
                        log(
                            &state_for_worker,
                            &format!("isolated_probe page_global_absent={page_global_absent} dom_shared={dom_shared} page_patch_calls={patch_calls}"),
                        );
                    }
                    let target_distance = viewport * f64::from(viewports);
                    if target_distance > MAX_VIEWPORT_CSS * f64::from(MAX_SCROLL_CALLS) {
                        return Err("total scroll distance outside allowed range".to_owned());
                    }
                    log(
                        &state_for_worker,
                        &format!(
                            "metrics op={operation} viewport_css={viewport:.1} initial_y={initial_y:.1} requested_distance_css={target_distance:.1}"
                        ),
                    );
                    let mut last_y = initial_y;
                    while total_moved + 0.5 < target_distance && calls < MAX_SCROLL_CALLS {
                        if state_for_worker.cancelled.load(Ordering::SeqCst) {
                            outcome = "cancelled";
                            break;
                        }
                        if !current_operation(&state_for_worker, index, operation, generation) {
                            outcome = "stale_operation";
                            break;
                        }
                        if started.elapsed() >= MAX_DURATION {
                            outcome = "duration_limit";
                            break;
                        }
                        if state_for_worker.generations[index].load(Ordering::SeqCst) != generation {
                            outcome = "navigation_generation_changed";
                            break;
                        }
                        let requested = (target_distance - total_moved)
                            .min(viewport)
                            .min(MAX_STEP_CSS)
                            .max(1.0);
                        let script = fixed_scroll_script(requested as u32)
                            .ok_or_else(|| "scroll step outside allowed range".to_owned())?;
                        let dispatch_started = Instant::now();
                        let after_y = evaluate_number(callback_gate, &view, context_id, script)?;
                        let dispatch_elapsed = dispatch_started.elapsed();
                        dispatch_total += dispatch_elapsed;
                        if !current_operation(&state_for_worker, index, operation, generation) {
                            outcome = "stale_operation";
                            break;
                        }
                        if state_for_worker.generations[index].load(Ordering::SeqCst) != generation {
                            outcome = "navigation_generation_changed";
                            break;
                        }
                        let moved = after_y - last_y;
                        if !moved.is_finite() || moved < -0.5 || moved > requested + 2.0 {
                            return Err("scroll delta outside validated bounds".to_owned());
                        }
                        let moved = moved.max(0.0);
                        total_moved += moved;
                        calls += 1;
                        last_y = after_y;
                        log(
                            &state_for_worker,
                            &format!(
                                "step op={operation} call={calls} requested_css={requested:.1} moved_css={moved:.1} y_css={after_y:.1} dispatch_ms={:.2} elapsed_ms={}",
                                dispatch_elapsed.as_secs_f64() * 1000.0,
                                started.elapsed().as_millis()
                            ),
                        );
                        if moved < requested - 1.0 {
                            outcome = "end_of_content";
                            break;
                        }
                        if total_moved + 0.5 < target_distance {
                            thread::sleep(LOADING_PAUSE);
                        }
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    outcome = "script_or_result_error";
                    log(&state_for_worker, &format!("error op={operation} message={error}"));
                }
                let cancel_elapsed = state_for_worker.cancel_elapsed_ms.load(Ordering::SeqCst);
                let cancel_latency = if cancel_elapsed == u64::MAX {
                    "not_cancelled".to_owned()
                } else {
                    format!("{}", started.elapsed().as_millis().saturating_sub(cancel_elapsed as u128))
                };
                log(
                    &state_for_worker,
                    &format!(
                        "finish op={operation} target={} outcome={outcome} calls={calls} total_moved_css={total_moved:.1} dispatch_total_ms={:.2} elapsed_ms={} cancel_latency_ms={cancel_latency}",
                        index + 1,
                        dispatch_total.as_secs_f64() * 1000.0,
                        started.elapsed().as_millis()
                    ),
                );
                state_for_worker.active_target.store(4, Ordering::SeqCst);
                state_for_worker.active.store(false, Ordering::SeqCst);
            });
        if let Err(error) = worker_result {
            state.active_target.store(4, Ordering::SeqCst);
            state.active.store(false, Ordering::SeqCst);
            log(&state, &format!("worker_start_failure error={error}"));
        }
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
        probe: Arc<ProbeState>,
    ) -> tauri::Result<Webview<tauri::Wry>> {
        let profile = root.join(format!("view-{}", index + 1));
        fs::create_dir_all(&profile).map_err(tauri::Error::Io)?;
        let ready_state = state.clone();
        let navigation_state = probe.clone();
        let builder = WebviewBuilder::new(
            format!("fixture-{}", index + 1),
            WebviewUrl::App(format!("rewind_fixture.html?view={}", index + 1).into()),
        )
        .use_https_scheme(true)
        .data_directory(profile)
        .devtools(false)
        .on_navigation(move |url| {
            let generation = navigation_state.generations[index].fetch_add(1, Ordering::SeqCst) + 1;
            if navigation_state.active_target.load(Ordering::SeqCst) == index {
                cancel(&navigation_state, "navigation-started");
            }
            log(
                &navigation_state,
                &format!(
                    "navigation_started column={} generation={generation}",
                    index + 1
                ),
            );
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
        let log_path = root.join("f6-2a-runtime.jsonl");
        let log_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)?;
        let state = Arc::new(ProbeState {
            root: root.clone(),
            views: Mutex::new(Vec::new()),
            selected: AtomicUsize::new(0),
            active_target: AtomicUsize::new(4),
            generations: std::array::from_fn(|_| AtomicU64::new(0)),
            active: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            operation: AtomicU64::new(0),
            callback_gate: Arc::new(CallbackGate::default()),
            started_at: Mutex::new(None),
            cancel_elapsed_ms: AtomicU64::new(u64::MAX),
            log: Mutex::new(log_file),
        });
        let setup_state = state.clone();
        let page_titles = Arc::new(Mutex::new(Vec::<String>::new()));
        let titles_for_setup = page_titles.clone();
        let mut view_storage = Vec::new();

        let result = tauri::Builder::default()
            .setup(move |app| {
                let window = WindowBuilder::new(app, "f6-2a-rewind")
                    .title("F6.2A — Synthetic Isolated-World Probe")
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
                        setup_state.clone(),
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
                let close_item = MenuItem::with_id(
                    app,
                    "close-target",
                    "Close selected fixture view",
                    true,
                    None::<&str>,
                )?;
                let menu = Menu::with_items(
                    app,
                    &[
                        &target_menu,
                        &rewind_menu,
                        &separator,
                        &cancel_item,
                        &close_item,
                    ],
                )?;
                window.set_menu(menu)?;
                let _ = window.set_size(tauri::Size::Logical(LogicalSize::new(1440.0, 900.0)));
                setup_state
                    .views
                    .lock()
                    .map_err(|_| std::io::Error::other("view list unavailable"))?
                    .extend(view_storage.drain(..).map(Some));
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
                    } else if id == "close-target" {
                        close_target(&menu_state, menu_state.selected.load(Ordering::SeqCst));
                    }
                    let _ = app;
                }
            })
            .build(tauri::generate_context!())?;

        result.run(move |_, event| {
            if let tauri::RunEvent::Exit = event {
                state.shutting_down.store(true, Ordering::SeqCst);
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
        use super::{CallbackGate, fixed_scroll_script, intensity_viewports, operation_is_current};
        use std::{sync::mpsc, thread, time::Duration};

        #[test]
        fn intensity_levels_are_fixed_bounded_and_distinct() {
            assert_eq!(intensity_viewports("soft"), Some(5));
            assert_eq!(intensity_viewports("medium"), Some(15));
            assert_eq!(intensity_viewports("strong"), Some(30));
            assert_eq!(intensity_viewports("extreme"), Some(60));
            assert_eq!(intensity_viewports("unknown"), None);
        }

        #[test]
        fn generated_script_contains_only_a_bounded_number_and_root_scroll_api() {
            assert_eq!(
                fixed_scroll_script(720).as_deref(),
                Some("(()=>{window.scrollBy(0,720);return window.scrollY})()")
            );
            assert!(fixed_scroll_script(0).is_none());
            assert!(fixed_scroll_script(4097).is_none());
        }

        #[test]
        fn unresolved_callback_lease_blocks_rapid_retry_after_timeout() {
            let gate = CallbackGate::default();
            let request = gate.reserve().expect("first request lease");
            let (tx, rx) = mpsc::sync_channel::<()>(1);
            assert!(rx.recv_timeout(Duration::from_millis(10)).is_err());
            assert!(gate.has_outstanding());
            assert!(gate.reserve().is_none(), "timeout is not cancellation");
            drop(tx); // Simulate caller/worker completion while callback is missing.
            assert!(
                gate.has_outstanding(),
                "missing callback remains fail-closed"
            );
            assert!(!gate.complete(request.wrapping_add(1)));
        }

        #[test]
        fn delayed_callback_keeps_global_gate_until_native_completion() {
            let gate = std::sync::Arc::new(CallbackGate::default());
            let request = gate.reserve().expect("first request lease");
            let gate_callback = gate.clone();
            let callback = thread::spawn(move || {
                thread::sleep(Duration::from_millis(60));
                gate_callback.complete(request)
            });
            assert!(gate.reserve().is_none(), "rapid retry must remain blocked");
            assert!(callback.join().unwrap());
            assert!(!gate.has_outstanding());
            assert!(
                gate.reserve().is_some(),
                "a later retry is safe after completion"
            );
        }

        #[test]
        fn one_controller_gate_serializes_requests_for_different_targets() {
            // Production-shaped call sites share ProbeState.callback_gate;
            // target changes must not create independent callback budgets.
            let controller_gate = CallbackGate::default();
            let _target_one_request = controller_gate.reserve().expect("target one request");
            assert!(
                controller_gate.reserve().is_none(),
                "target two cannot overlap the unresolved controller request"
            );
        }

        #[test]
        fn cancellation_and_shutdown_stop_dispatch_without_joining_worker() {
            assert!(!operation_is_current(7, 8, 4, 4, false, false, true));
            assert!(!operation_is_current(7, 7, 4, 4, true, false, true));
            assert!(!operation_is_current(7, 7, 4, 4, false, true, true));
            assert!(!operation_is_current(7, 7, 4, 4, false, false, false));
            assert!(operation_is_current(7, 7, 4, 4, false, false, true));
        }

        #[test]
        fn target_destruction_invalidates_a_late_result() {
            assert!(!operation_is_current(15, 15, 3, 3, false, false, false));
        }

        #[test]
        fn active_shutdown_worker_returns_at_deadline_without_blocking_join() {
            let gate = std::sync::Arc::new(CallbackGate::default());
            gate.reserve()
                .expect("outstanding simulated native request");
            let (done_tx, done_rx) = mpsc::sync_channel::<()>(1);
            let worker_gate = gate.clone();
            let worker = thread::spawn(move || {
                // Model the app shutdown deadline while the native callback
                // never arrives. The worker exits; the callback lease remains.
                let (reply_tx, reply_rx) = mpsc::sync_channel::<()>(1);
                let _ = reply_rx.recv_timeout(Duration::from_millis(20));
                let _ = done_tx.send(());
                drop(reply_tx);
            });
            assert!(done_rx.recv_timeout(Duration::from_millis(250)).is_ok());
            drop(worker); // Never block shutdown on an unresolved callback.
            assert!(worker_gate.has_outstanding());
            assert!(worker_gate.reserve().is_none());
        }

        #[test]
        fn same_url_navigation_generation_change_discards_callback_result() {
            // URLs need not differ: the monotonic host generation is the identity.
            assert!(!operation_is_current(10, 10, 22, 23, false, false, true));
        }

        #[test]
        fn stale_callback_after_new_operation_is_not_current() {
            // A callback carries its original op/generation and cannot be
            // accepted by the replacement operation.
            assert!(!operation_is_current(31, 32, 8, 8, false, false, true));
        }
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = probe::run() {
        eprintln!("F6.2A probe error: {error}");
        std::process::exit(1);
    }
}
