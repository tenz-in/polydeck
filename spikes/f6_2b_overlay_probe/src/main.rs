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
            atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering},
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
    const INTENSITY_VIEWPORTS: [u32; 4] = [5, 15, 30, 60];
    const MAX_VIEWPORT_CSS: f64 = 4096.0;
    const MAX_STEP_CSS: f64 = 4096.0;
    const MAX_SCROLL_CALLS: u32 = 60;
    const LOADING_PAUSE: Duration = Duration::from_millis(180);
    const MAX_REWIND_DURATION: Duration = Duration::from_secs(35);
    const MAX_READY_WAIT: Duration = Duration::from_secs(10);
    const CALLBACK_TIMEOUT: Duration = Duration::from_secs(1);

    struct ProbeState {
        root: PathBuf,
        log: Mutex<std::fs::File>,
        views: Mutex<Vec<Webview<tauri::Wry>>>,
        overlay: Mutex<Option<Arc<OverlayHandle>>>,
        selected: AtomicUsize,
        horizontal_offset: AtomicI32,
        active: AtomicBool,
        cancelled: AtomicBool,
        shutting_down: AtomicBool,
        operation: AtomicU64,
        generations: [AtomicU64; VIEW_COUNT],
        ready: [AtomicBool; VIEW_COUNT],
        active_target: AtomicUsize,
        callback_gate: Arc<CallbackGate>,
    }

    /// One outstanding WebView2 DevTools call for this probe. A Rust timeout
    /// never releases this lease; only the COM completion callback does.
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

    fn cdp_call(
        gate: &Arc<CallbackGate>,
        view: &Webview<tauri::Wry>,
        method_name: &'static str,
        parameters: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let request_id = gate
            .reserve()
            .ok_or("A prior WebView2 request is still unresolved")?;
        let method_name = HSTRING::from(method_name);
        let parameters = HSTRING::from(parameters.to_string());
        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<String, String>>(1);
        let tx_callback = tx.clone();
        let tx_dispatch = tx;
        let gate_callback = gate.clone();
        let gate_dispatch = gate.clone();
        if view
            .with_webview(move |platform| unsafe {
                let result = (|| -> windows::core::Result<()> {
                    let controller: ICoreWebView2Controller = platform.controller();
                    let core: ICoreWebView2 = controller.CoreWebView2()?;
                    let callback = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                        move |status, response| {
                            let result = status
                                .map(|_| response)
                                .map_err(|_| "WebView2 DevTools request failed".to_owned());
                            // Only actual native completion releases this lease.
                            gate_callback.complete(request_id);
                            let _ = tx_callback.send(result);
                            Ok(())
                        },
                    ));
                    core.CallDevToolsProtocolMethod(&method_name, &parameters, &callback)
                })();
                if let Err(error) = result {
                    gate_dispatch.complete(request_id);
                    let _ = tx_dispatch
                        .send(Err(format!("WebView2 request submission failed: {error}")));
                }
            })
            .is_err()
        {
            gate.complete(request_id);
            return Err("Native WebView dispatch failed".to_owned());
        }
        let raw = rx
            .recv_timeout(CALLBACK_TIMEOUT)
            .map_err(|_| "WebView2 callback timed out; request remains outstanding".to_owned())??;
        serde_json::from_str(&raw).map_err(|_| "WebView2 callback returned invalid JSON".to_owned())
    }

    fn create_isolated_world(
        gate: &Arc<CallbackGate>,
        view: &Webview<tauri::Wry>,
    ) -> Result<i64, String> {
        cdp_call(gate, view, "Page.enable", serde_json::json!({}))?;
        cdp_call(gate, view, "Runtime.enable", serde_json::json!({}))?;
        let tree = cdp_call(gate, view, "Page.getFrameTree", serde_json::json!({}))?;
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
            .ok_or("WebView2 main-frame identifier was invalid")?;
        let world = cdp_call(
            gate,
            view,
            "Page.createIsolatedWorld",
            serde_json::json!({
                "frameId": frame_id,
                "worldName": "polydeck-f62-rewind",
                "grantUniveralAccess": false
            }),
        )?;
        world
            .get("executionContextId")
            .and_then(serde_json::Value::as_i64)
            .filter(|id| (1..=i32::MAX as i64).contains(id))
            .ok_or_else(|| "WebView2 isolated context identifier was invalid".to_owned())
    }

    fn evaluate_in_isolated_world(
        gate: &Arc<CallbackGate>,
        view: &Webview<tauri::Wry>,
        context_id: i64,
        expression: String,
    ) -> Result<serde_json::Value, String> {
        let result = cdp_call(
            gate,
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
            return Err("isolated scroll operation raised an exception".to_owned());
        }
        result
            .pointer("/result/value")
            .cloned()
            .ok_or_else(|| "isolated scroll operation returned no value".to_owned())
    }

    fn evaluate_number(
        gate: &Arc<CallbackGate>,
        view: &Webview<tauri::Wry>,
        context_id: i64,
        expression: String,
    ) -> Result<f64, String> {
        let number = evaluate_in_isolated_world(gate, view, context_id, expression)?
            .as_f64()
            .ok_or("isolated scroll result was not numeric")?;
        if !number.is_finite() || number < 0.0 || number > MAX_VIEWPORT_CSS * 1_000.0 {
            return Err("isolated scroll result exceeded numeric bounds".to_owned());
        }
        Ok(number)
    }

    fn fixed_scroll_script(delta_css: u32) -> Option<String> {
        if delta_css == 0 || f64::from(delta_css) > MAX_STEP_CSS {
            return None;
        }
        Some(format!(
            "(()=>{{window.scrollBy(0,{delta_css});return window.scrollY}})()"
        ))
    }

    fn operation_is_current(
        state: &ProbeState,
        index: usize,
        operation: u64,
        generation: u64,
        overlay_cancel: &AtomicBool,
    ) -> bool {
        operation == state.operation.load(Ordering::SeqCst)
            && generation == state.generations[index].load(Ordering::SeqCst)
            && state.active_target.load(Ordering::SeqCst) == index
            && state.selected.load(Ordering::SeqCst) == index
            && !state.cancelled.load(Ordering::SeqCst)
            && !overlay_cancel.load(Ordering::SeqCst)
            && !state.shutting_down.load(Ordering::SeqCst)
    }

    fn operation_stop_reason(
        state: &ProbeState,
        index: usize,
        operation: u64,
        generation: u64,
        overlay_cancel: &AtomicBool,
    ) -> &'static str {
        if state.cancelled.load(Ordering::SeqCst) || overlay_cancel.load(Ordering::SeqCst) {
            "cancelled"
        } else if state.shutting_down.load(Ordering::SeqCst) {
            "shutdown"
        } else if state.generations[index].load(Ordering::SeqCst) != generation {
            "navigation-generation-changed"
        } else if state.active_target.load(Ordering::SeqCst) != index
            || state.selected.load(Ordering::SeqCst) != index
        {
            "target-changed"
        } else if state.operation.load(Ordering::SeqCst) != operation {
            "operation-superseded"
        } else {
            "cancelled-or-stale"
        }
    }

    fn cancel_rewind(state: &ProbeState, reason: &str) {
        if !state.active.load(Ordering::SeqCst) {
            return;
        }
        state.cancelled.store(true, Ordering::SeqCst);
        state.operation.fetch_add(1, Ordering::SeqCst);
        if let Ok(overlay) = state.overlay.lock() {
            if let Some(overlay) = overlay.as_ref() {
                overlay.cancel_flag().store(true, Ordering::SeqCst);
            }
        }
        log(state, &format!("cancel_requested reason={reason}"));
    }

    fn parse_root() -> Result<(PathBuf, bool), String> {
        let mut args = env::args_os().skip(1);
        let mut root = None;
        let mut demo = false;
        while let Some(arg) = args.next() {
            if arg == "--user-data-root" {
                root = args.next().map(PathBuf::from);
            } else if arg == "--overlay-demo-on-start" || arg == "--rewind-demo-on-start" {
                demo = true;
            } else {
                return Err("Unexpected argument; use --user-data-root <disposable path> [--rewind-demo-on-start]".into());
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
        state: Arc<ProbeState>,
    ) -> tauri::Result<Webview<tauri::Wry>> {
        log(
            &state,
            &format!("fixture_stage=profile-create column={}", index + 1),
        );
        let profile = root.join(format!("view-{}", index + 1));
        fs::create_dir_all(&profile).map_err(tauri::Error::Io)?;
        let expected_query = format!("view={}", index + 1);
        log(
            &state,
            &format!("fixture_stage=builder-create column={}", index + 1),
        );
        let navigation_state = state.clone();
        let readiness_state = state.clone();
        let builder = WebviewBuilder::new(
            format!("overlay-fixture-{}", index + 1),
            WebviewUrl::App(format!("rewind_fixture.html?{expected_query}").into()),
        )
        .use_https_scheme(true)
        .data_directory(profile)
        .devtools(false)
        .on_navigation(move |url| {
            let generation = navigation_state.generations[index].fetch_add(1, Ordering::SeqCst) + 1;
            navigation_state.ready[index].store(false, Ordering::SeqCst);
            if navigation_state.active_target.load(Ordering::SeqCst) == index {
                cancel_rewind(&navigation_state, "navigation-started");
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
                && url.query() == Some(expected_query.as_str())
        })
        .on_document_title_changed(move |_, title| {
            let expected_title = format!("view-{};scroll=", index + 1);
            if title.starts_with(&expected_title) && title.len() < 128 {
                if readiness_state.ready[index]
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    log(
                        &readiness_state,
                        &format!("document_ready column={}", index + 1),
                    );
                }
            }
        });
        log(
            &state,
            &format!("fixture_stage=add-child column={}", index + 1),
        );
        let result = window.add_child(
            builder,
            LogicalPosition::new(index as f64 * COLUMN_WIDTH as f64, HEADER_HEIGHT as f64),
            LogicalSize::new(COLUMN_WIDTH as f64, 600.0),
        );
        if let Err(error) = &result {
            log(
                &state,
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

    fn reveal_column_in_viewport(
        index: usize,
        scale: f64,
        physical_width: u32,
        state: &ProbeState,
    ) {
        let logical_width = (physical_width as f64 / scale) as i32;
        let current = state.horizontal_offset.load(Ordering::SeqCst);
        state.horizontal_offset.store(
            revealed_offset(index, current, logical_width),
            Ordering::SeqCst,
        );
    }

    fn revealed_offset(index: usize, current: i32, logical_width: i32) -> i32 {
        let column_left = index as i32 * COLUMN_WIDTH;
        let current_left = column_left - current;
        let next = if current_left < 0 {
            column_left
        } else if current_left + COLUMN_WIDTH > logical_width {
            column_left + COLUMN_WIDTH - logical_width
        } else {
            current
        };
        let max_offset = (VIEW_COUNT as i32 * COLUMN_WIDTH - logical_width).max(0);
        next.clamp(0, max_offset)
    }

    fn target_selected(state: &ProbeState, index: usize) {
        if index >= VIEW_COUNT {
            return;
        }
        if state.active.load(Ordering::SeqCst) {
            cancel_rewind(state, "target-change");
        }
        state.selected.store(index, Ordering::SeqCst);
    }

    fn handle_menu_event(window: &Window, state: &Arc<ProbeState>, event: tauri::menu::MenuEvent) {
        let id = event.id().0.as_str();
        log(state, &format!("menu_event id={id}"));
        if let Some(target) = id
            .strip_prefix("target-")
            .and_then(|n| n.parse::<usize>().ok())
        {
            target_selected(state, target.saturating_sub(1));
            let dims = window.scale_factor().ok().zip(window.inner_size().ok());
            if let Some((scale, size)) = dims {
                reveal_column_in_viewport(target.saturating_sub(1), scale, size.width, state);
                let _ = layout_from_size(scale, size.width, size.height, state);
            }
            log(state, &format!("target_selected={target}"));
        } else if let Some(level) = id.strip_prefix("run-") {
            start_synthetic_rewind(window, state.clone(), level);
        } else if id == "previous" || id == "next" {
            let amount = if id == "previous" {
                -COLUMN_WIDTH
            } else {
                COLUMN_WIDTH
            };
            state.horizontal_offset.fetch_add(amount, Ordering::SeqCst);
            let dims = window.scale_factor().ok().zip(window.inner_size().ok());
            if let Some((scale, size)) = dims {
                let _ = layout_from_size(scale, size.width, size.height, state);
            }
        } else if id == "cancel" {
            cancel_rewind(state, "native-menu");
        }
    }

    fn start_synthetic_rewind(window: &Window, state: Arc<ProbeState>, level: &str) {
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
        let index = state.selected.load(Ordering::SeqCst).min(VIEW_COUNT - 1);
        if let Ok(scale) = window.scale_factor()
            && let Ok(size) = window.inner_size()
        {
            reveal_column_in_viewport(index, scale, size.width, &state);
            if let Err(error) = layout_from_size(scale, size.width, size.height, &state) {
                log(
                    &state,
                    &format!("rewind_layout_failed target={} error={error}", index + 1),
                );
            }
        }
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
        state.cancelled.store(false, Ordering::SeqCst);
        state.active_target.store(index, Ordering::SeqCst);
        let operation = state.operation.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = state.generations[index].load(Ordering::SeqCst);
        log(
            &state,
            &format!(
                "rewind_start op={operation} target={} level={level} viewport_limit={} generation={generation} overlay_visible=true",
                index + 1,
                INTENSITY_VIEWPORTS[level_index]
            ),
        );
        let state_worker = state.clone();
        let overlay_worker = overlay.clone();
        let worker_result = thread::Builder::new()
            .name("f6-2b-rewind-operation".into())
            .spawn(move || {
                let started = Instant::now();
                let mut calls = 0u32;
                let mut moved_total = 0.0f64;
                let mut dispatch_total = Duration::ZERO;
                let mut outcome = "complete";
                let operation_result = (|| -> Result<(), String> {
                    let ready_deadline = Instant::now() + MAX_READY_WAIT;
                    while !state_worker.ready[index].load(Ordering::SeqCst) {
                        if cancel.load(Ordering::SeqCst)
                            || state_worker.cancelled.load(Ordering::SeqCst)
                        {
                            outcome = "cancelled";
                            return Ok(());
                        }
                        if state_worker.shutting_down.load(Ordering::SeqCst) {
                            outcome = "shutdown";
                            return Ok(());
                        }
                        if Instant::now() >= ready_deadline {
                            outcome = "document-not-ready";
                            return Ok(());
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                    let gate = &state_worker.callback_gate;
                    let context_id = create_isolated_world(gate, &view)?;
                    if !operation_is_current(&state_worker, index, operation, generation, &cancel) {
                        outcome = operation_stop_reason(
                            &state_worker,
                            index,
                            operation,
                            generation,
                            &cancel,
                        );
                        return Ok(());
                    }
                    let viewport = evaluate_number(
                        gate,
                        &view,
                        context_id,
                        "window.innerHeight".to_owned(),
                    )?;
                    if !(1.0..=MAX_VIEWPORT_CSS).contains(&viewport) {
                        return Err("viewport height outside allowed range".to_owned());
                    }
                    let mut last_y = evaluate_number(
                        gate,
                        &view,
                        context_id,
                        "window.scrollY".to_owned(),
                    )?;
                    if index == 0 {
                        let isolation = evaluate_in_isolated_world(
                            gate,
                            &view,
                            context_id,
                            "(()=>({pageGlobalAbsent:typeof window.__polydeckF62MainMarker==='undefined',domMarker:document.documentElement.dataset.polydeckF62Shared||'',patchCalls:Number(document.documentElement.dataset.polydeckF62PatchCalls||'0')}))()".to_owned(),
                        )?;
                        let page_global_absent = isolation
                            .get("pageGlobalAbsent")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false);
                        let dom_shared = isolation
                            .get("domMarker")
                            .and_then(serde_json::Value::as_str)
                            == Some("shared-dom-marker");
                        let patch_calls = isolation
                            .get("patchCalls")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(u64::MAX);
                        log(
                            &state_worker,
                            &format!("isolation page_global_absent={page_global_absent} dom_shared={dom_shared} main_world_patch_calls={patch_calls}"),
                        );
                        if !page_global_absent || !dom_shared || patch_calls != 0 {
                            return Err("isolated-world fixture assertion failed".to_owned());
                        }
                    }
                    let target_distance = viewport * f64::from(INTENSITY_VIEWPORTS[level_index]);
                    if target_distance > MAX_VIEWPORT_CSS * f64::from(MAX_SCROLL_CALLS) {
                        return Err("total scroll distance outside allowed range".to_owned());
                    }
                    log(
                        &state_worker,
                        &format!("rewind_metrics op={operation} viewport_css={viewport:.1} initial_y_css={last_y:.1} requested_distance_css={target_distance:.1}"),
                    );
                    while moved_total + 0.5 < target_distance && calls < MAX_SCROLL_CALLS {
                        if !operation_is_current(&state_worker, index, operation, generation, &cancel) {
                            outcome = operation_stop_reason(
                                &state_worker,
                                index,
                                operation,
                                generation,
                                &cancel,
                            );
                            break;
                        }
                        if started.elapsed() >= MAX_REWIND_DURATION {
                            outcome = "duration-limit";
                            break;
                        }
                        if state_worker.generations[index].load(Ordering::SeqCst) != generation {
                            outcome = "navigation-generation-changed";
                            break;
                        }
                        let requested = (target_distance - moved_total)
                            .min(viewport)
                            .min(MAX_STEP_CSS)
                            .max(1.0);
                        let expression = fixed_scroll_script(requested as u32)
                            .ok_or_else(|| "scroll step outside allowed range".to_owned())?;
                        let dispatch_started = Instant::now();
                        let after_y = evaluate_number(gate, &view, context_id, expression)?;
                        let dispatch_elapsed = dispatch_started.elapsed();
                        dispatch_total += dispatch_elapsed;
                        if !operation_is_current(&state_worker, index, operation, generation, &cancel) {
                            outcome = operation_stop_reason(
                                &state_worker,
                                index,
                                operation,
                                generation,
                                &cancel,
                            );
                            break;
                        }
                        if state_worker.generations[index].load(Ordering::SeqCst) != generation {
                            outcome = "navigation-generation-changed";
                            break;
                        }
                        let moved = after_y - last_y;
                        if !moved.is_finite() || moved < -0.5 || moved > requested + 2.0 {
                            return Err("measured scroll movement outside validated bounds".to_owned());
                        }
                        let moved = moved.max(0.0);
                        log(
                            &state_worker,
                            &format!("rewind_step op={operation} call={} requested_css={requested:.1} moved_css={moved:.1} scroll_y_css={after_y:.1} callback_ms={:.2}", calls + 1, dispatch_elapsed.as_secs_f64() * 1000.0),
                        );
                        calls += 1;
                        moved_total += moved;
                        last_y = after_y;
                        if moved < requested - 1.0 {
                            outcome = "end-of-content";
                            break;
                        }
                        if moved_total + 0.5 < target_distance {
                            thread::sleep(LOADING_PAUSE);
                        }
                    }
                    Ok(())
                })();
                if let Err(error) = operation_result {
                    outcome = if error.contains("callback timed out") {
                        "callback-timeout"
                    } else {
                        "scroll-error"
                    };
                    log(&state_worker, &format!("rewind_error op={operation} detail={error}"));
                }
                overlay_worker.hide();
                state_worker.active.store(false, Ordering::SeqCst);
                state_worker.active_target.store(VIEW_COUNT, Ordering::SeqCst);
                log(
                    &state_worker,
                    &format!(
                        "rewind_finish op={operation} target={} outcome={outcome} calls={calls} moved_css={moved_total:.1} dispatch_total_ms={:.2} elapsed_ms={} cancel_button_hit={}",
                        index + 1,
                        dispatch_total.as_secs_f64() * 1000.0,
                        started.elapsed().as_millis(),
                        overlay_worker.cancel_button_clicked()
                    ),
                );
            })
            ;
        if let Err(error) = worker_result {
            overlay.hide();
            state.active.store(false, Ordering::SeqCst);
            state.active_target.store(VIEW_COUNT, Ordering::SeqCst);
            log(
                &state,
                &format!("rewind_worker_start_failed op={operation} error={error}"),
            );
        }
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
            cancelled: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            operation: AtomicU64::new(0),
            generations: std::array::from_fn(|_| AtomicU64::new(0)),
            ready: std::array::from_fn(|_| AtomicBool::new(false)),
            active_target: AtomicUsize::new(VIEW_COUNT),
            callback_gate: Arc::new(CallbackGate::default()),
        });
        let state_setup = state.clone();
        let startup_failure = Arc::new(Mutex::new(None::<String>));
        let startup_failure_setup = startup_failure.clone();
        let result = tauri::Builder::default()
            .setup(move |app| {
                let mut stage = String::from("window-create");
                let setup_result: Result<(), Box<dyn std::error::Error>> = (|| {
                    log(&state_setup, "setup stage=window-create");
                    let menu_state = state_setup.clone();
                    let window = WindowBuilder::new(app, "f6-2b-overlay")
                        .title("F6.2B — Synthetic Native Overlay Prototype")
                        .inner_size(1180.0, 760.0)
                        .on_menu_event(move |window, event| {
                            handle_menu_event(window, &menu_state, event);
                        })
                        .build()?;
                    let mut views = Vec::new();
                    for index in 0..VIEW_COUNT {
                        stage = format!("fixture-create column={}", index + 1);
                        log(&state_setup, &format!("setup stage={stage}"));
                        views.push(make_fixture(&window, &state_setup.root, index, state_setup.clone())?);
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
                        log(&state_setup, "startup_rewind_demo=true target=1 level=strong");
                        start_synthetic_rewind(&window, state_setup.clone(), "strong");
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
                    if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                        state.shutting_down.store(true, Ordering::SeqCst);
                        cancel_rewind(&state, "window-close");
                    }
                    if matches!(event, tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_) | tauri::WindowEvent::ScaleFactorChanged { .. }) {
                        let _ = layout(window, &state);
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
                state.shutting_down.store(true, Ordering::SeqCst);
                cancel_rewind(&state, "application-exit");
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
        use super::{
            CallbackGate, INTENSITY_VIEWPORTS, fixed_scroll_script, level_id, revealed_offset,
        };
        #[test]
        fn levels_are_bounded_and_exact() {
            assert_eq!(level_id("soft").map(|i| INTENSITY_VIEWPORTS[i]), Some(5));
            assert_eq!(level_id("medium").map(|i| INTENSITY_VIEWPORTS[i]), Some(15));
            assert_eq!(level_id("strong").map(|i| INTENSITY_VIEWPORTS[i]), Some(30));
            assert_eq!(
                level_id("extreme").map(|i| INTENSITY_VIEWPORTS[i]),
                Some(60)
            );
            assert_eq!(level_id("other"), None);
            assert_eq!(
                fixed_scroll_script(720).as_deref(),
                Some("(()=>{window.scrollBy(0,720);return window.scrollY})()")
            );
            assert_eq!(fixed_scroll_script(0), None);
            assert_eq!(fixed_scroll_script(4097), None);
        }

        #[test]
        fn unresolved_callback_keeps_single_flight_gate_closed() {
            let gate = CallbackGate::default();
            let request = gate.reserve().expect("first request should reserve");
            assert!(gate.has_outstanding());
            assert!(
                gate.reserve().is_none(),
                "second native request must be blocked"
            );
            assert!(
                !gate.complete(request + 1),
                "unrelated completion must not release the request"
            );
            assert!(gate.has_outstanding());
            assert!(gate.complete(request));
            assert!(!gate.has_outstanding());
            assert!(
                gate.reserve().is_some(),
                "completed request permits later work"
            );
        }

        #[test]
        fn target_selection_reveals_offscreen_columns() {
            assert_eq!(revealed_offset(0, 0, 1180), 0);
            assert_eq!(revealed_offset(2, 0, 1180), 80);
            assert_eq!(revealed_offset(3, 0, 1180), 500);
            assert_eq!(revealed_offset(0, 500, 1180), 0);
            assert_eq!(revealed_offset(1, 500, 1180), 420);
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
