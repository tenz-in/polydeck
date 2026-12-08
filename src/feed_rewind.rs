//! Bounded, user-triggered root-document scrolling for one native website view.
//!
//! The only page execution path is a fixed numeric scroll expression sent to a
//! WebView2 isolated world through the host-side DevTools interface. This module
//! does not expose a general evaluation command to the shell or websites.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Webview, Window};

#[cfg(windows)]
use crate::native_overlay::OverlayHandle;

#[cfg(not(windows))]
struct OverlayHandle {
    cancel: Arc<AtomicBool>,
}

#[cfg(not(windows))]
impl OverlayHandle {
    fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
    fn cancel_button_clicked(&self) -> bool {
        false
    }
    fn show(&self, _: u32) {}
    fn hide(&self) {}
    fn reposition(&self, _: i32, _: i32, _: i32, _: i32) {}
    fn update_scale(&self, _: f32) {}
    fn destroy(&self) {}
}

const INTENSITY_VIEWPORTS: [u32; 4] = [5, 15, 30, 60];
const MAX_VIEWPORT_CSS: f64 = 4096.0;
const MAX_STEP_CSS: f64 = 4096.0;
const MAX_SCROLL_CALLS: u32 = 64;
const MAX_REWIND_DURATION: Duration = Duration::from_secs(35);
const MAX_READY_WAIT: Duration = Duration::from_secs(8);
const CALLBACK_TIMEOUT: Duration = Duration::from_millis(1200);
const LOADING_PAUSE: Duration = Duration::from_millis(180);
const END_OF_CONTENT_PAUSE: Duration = Duration::from_millis(900);
const MAX_ZERO_PROGRESS_RETRIES: u32 = 2;
const LOG_LIMIT: u64 = 128 * 1024;

pub const ICON_BYTES: &[u8] = include_bytes!("../resources/icon_rewind.gif");

pub fn ensure_icon(cache_root: &Path) -> Result<PathBuf, String> {
    let directory = cache_root.join("ui-assets");
    fs::create_dir_all(&directory).map_err(|_| "Could not prepare the Rewind icon cache.")?;
    let destination = directory.join("rewind-clock.gif");
    let matches = fs::read(&destination).is_ok_and(|bytes| bytes.as_slice() == ICON_BYTES);
    if !matches {
        let temporary = directory.join("rewind-clock.gif.new");
        fs::write(&temporary, ICON_BYTES)
            .map_err(|_| "Could not write the bundled Rewind icon.")?;
        if destination.exists() {
            fs::remove_file(&destination)
                .map_err(|_| "Could not replace the cached Rewind icon.")?;
        }
        fs::rename(&temporary, &destination)
            .map_err(|_| "Could not activate the bundled Rewind icon.")?;
    }
    Ok(destination)
}

/// One native DevTools request is owned until its real completion callback.
/// A caller timeout never releases this lease.
#[derive(Default)]
struct CallbackGate {
    next: AtomicU64,
    outstanding: AtomicU64,
}

impl CallbackGate {
    fn reserve(&self) -> Option<u64> {
        let mut id = self.next.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        if id == 0 {
            id = self.next.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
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

    fn is_busy(&self) -> bool {
        self.outstanding.load(Ordering::SeqCst) != 0
    }
}

pub struct RewindRuntime {
    active: AtomicBool,
    cancelled: Arc<AtomicBool>,
    shutting_down: AtomicBool,
    next_operation: AtomicU64,
    active_operation: AtomicU64,
    active_target: Mutex<Option<String>>,
    cancel_reason: Mutex<Option<&'static str>>,
    callback_gate: Arc<CallbackGate>,
    overlay: Mutex<Option<Arc<OverlayHandle>>>,
    diagnostics_path: Mutex<Option<PathBuf>>,
}

impl RewindRuntime {
    pub fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            cancelled: Arc::new(AtomicBool::new(false)),
            shutting_down: AtomicBool::new(false),
            next_operation: AtomicU64::new(0),
            active_operation: AtomicU64::new(0),
            active_target: Mutex::new(None),
            cancel_reason: Mutex::new(None),
            callback_gate: Arc::new(CallbackGate::default()),
            overlay: Mutex::new(None),
            diagnostics_path: Mutex::new(None),
        }
    }

    pub fn set_diagnostics_path(&self, path: PathBuf) {
        if let Ok(mut current) = self.diagnostics_path.lock() {
            *current = Some(path);
        }
    }

    pub fn overlay_available(&self) -> bool {
        self.overlay.lock().is_ok_and(|overlay| overlay.is_some())
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    pub fn active_target(&self) -> Option<String> {
        self.active_target
            .lock()
            .ok()
            .and_then(|target| target.clone())
    }

    #[cfg(windows)]
    pub fn initialize_overlay(&self, window: &Window, icon: &Path) -> Result<(), String> {
        use windows_sys::Win32::Foundation::HWND;

        let hwnd = window
            .hwnd()
            .map_err(|_| "Could not obtain the Polydeck window handle.")?;
        let scale = window
            .scale_factor()
            .map_err(|_| "Could not read Windows display scaling.")? as f32;
        let size = window
            .inner_size()
            .map_err(|_| "Could not read the Polydeck window size.")?;
        let overlay = unsafe {
            OverlayHandle::create(
                hwnd.0 as HWND,
                0,
                0,
                size.width.max(1) as i32,
                size.height.max(1) as i32,
                scale,
                icon,
            )
        }?;
        let mut slot = self
            .overlay
            .lock()
            .map_err(|_| "Rewind overlay state is unavailable.")?;
        if slot.is_some() {
            return Err("The Rewind overlay is already initialized.".into());
        }
        *slot = Some(Arc::new(overlay));
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn initialize_overlay(&self, _: &Window, _: &Path) -> Result<(), String> {
        Err("Feed Rewind is available only in the Windows desktop build.".into())
    }

    pub fn update_layout(
        &self,
        target_geometry: Option<(f64, f64, bool)>,
        shell_height: f64,
        content_height: f64,
        scale: f64,
    ) {
        let Some(target) = self.active_target() else {
            return;
        };
        let Some((x, width, visible)) = target_geometry else {
            self.cancel_if_target(&target, "target-no-longer-in-layout");
            return;
        };
        if !visible {
            self.cancel_if_target(&target, "target-not-visible");
            return;
        }
        if let Ok(overlay) = self.overlay.lock() {
            if let Some(overlay) = overlay.as_ref() {
                overlay.update_scale(scale as f32);
                overlay.reposition(
                    (x * scale) as i32,
                    (shell_height * scale) as i32,
                    (width * scale) as i32,
                    (content_height * scale) as i32,
                );
            }
        }
    }

    pub fn cancel(&self, reason: &'static str) {
        if !self.is_active() {
            return;
        }
        self.cancelled.store(true, Ordering::Release);
        if let Ok(mut current) = self.cancel_reason.lock() {
            *current = Some(reason);
        }
        if let Ok(overlay) = self.overlay.lock() {
            if let Some(overlay) = overlay.as_ref() {
                overlay.cancel_flag().store(true, Ordering::Release);
            }
        }
        self.log(&format!("rewind_cancel_requested reason={reason}"));
    }

    pub fn cancel_if_target(&self, target: &str, reason: &'static str) {
        if self.active_target().as_deref() == Some(target) {
            self.cancel(reason);
        }
    }

    pub fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::Release);
        self.cancel("application-shutdown");
        if let Ok(overlay) = self.overlay.lock() {
            if let Some(overlay) = overlay.as_ref() {
                overlay.destroy();
            }
        }
    }

    pub fn start(
        self: &Arc<Self>,
        app: AppHandle,
        view: Webview<tauri::Wry>,
        column_id: String,
        column_index: usize,
        navigation_generation: Arc<AtomicU64>,
        document_ready: Arc<AtomicBool>,
        overlay_bounds: (i32, i32, i32, i32),
        scale: f32,
        level: &str,
    ) -> Result<(), String> {
        let level_index = intensity_index(level).ok_or("Choose a valid Feed Rewind intensity.")?;
        if self.shutting_down.load(Ordering::Acquire) {
            return Err("Polydeck is shutting down.".into());
        }
        let overlay = self
            .overlay
            .lock()
            .map_err(|_| "Rewind overlay state is unavailable.")?
            .clone()
            .ok_or("Feed Rewind overlay is unavailable; no scroll was started.")?;
        if self.callback_gate.is_busy() {
            return Err(
                "The previous WebView2 request is still unresolved. Rewind is paused safely."
                    .into(),
            );
        }
        self.active
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "A Feed Rewind operation is already active.")?;
        self.cancelled.store(false, Ordering::Release);
        if let Ok(mut reason) = self.cancel_reason.lock() {
            *reason = None;
        }
        if let Ok(mut target) = self.active_target.lock() {
            *target = Some(column_id.clone());
        }
        let operation = self
            .next_operation
            .fetch_add(1, Ordering::SeqCst)
            .wrapping_add(1)
            .max(1);
        self.active_operation.store(operation, Ordering::Release);
        let generation = navigation_generation.load(Ordering::Acquire);
        overlay.update_scale(scale);
        overlay.reposition(
            overlay_bounds.0,
            overlay_bounds.1,
            overlay_bounds.2,
            overlay_bounds.3,
        );
        overlay.show(level_index as u32);
        self.log(&format!(
            "rewind_start op={operation} target_index={} intensity={} viewports={} generation={generation}",
            column_index + 1,
            level,
            INTENSITY_VIEWPORTS[level_index]
        ));

        let runtime = Arc::clone(self);
        let worker_overlay = overlay.clone();
        let cancel_button = overlay.cancel_flag();
        let worker = thread::Builder::new()
            .name("polydeck-feed-rewind".into())
            .spawn(move || {
                run_operation(
                    runtime,
                    app,
                    view,
                    column_id,
                    column_index,
                    navigation_generation,
                    document_ready,
                    generation,
                    operation,
                    level_index,
                    cancel_button,
                    worker_overlay,
                );
            });
        if let Err(error) = worker {
            overlay.hide();
            self.active.store(false, Ordering::Release);
            self.active_operation.store(0, Ordering::Release);
            if let Ok(mut target) = self.active_target.lock() {
                *target = None;
            }
            self.log(&format!(
                "rewind_worker_start_failed kind={:?}",
                error.kind()
            ));
            return Err("Feed Rewind could not start its bounded worker.".into());
        }
        Ok(())
    }

    fn log(&self, line: &str) {
        let path = self
            .diagnostics_path
            .lock()
            .ok()
            .and_then(|path| path.clone());
        let Some(path) = path else { return };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::metadata(&path).is_ok_and(|metadata| metadata.len() > LOG_LIMIT) {
            let previous = path.with_extension("previous.log");
            let _ = fs::remove_file(&previous);
            let _ = fs::rename(&path, previous);
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            use std::io::Write;
            let _ = writeln!(file, "{timestamp} {line}");
        }
    }
}

impl Default for RewindRuntime {
    fn default() -> Self {
        Self::new()
    }
}

fn intensity_index(level: &str) -> Option<usize> {
    match level {
        "soft" => Some(0),
        "medium" => Some(1),
        "strong" => Some(2),
        "extreme" => Some(3),
        _ => None,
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

fn valid_number(value: f64) -> bool {
    value.is_finite() && (0.0..=MAX_VIEWPORT_CSS * 1_000.0).contains(&value)
}

fn stop_reason(
    runtime: &RewindRuntime,
    column_id: &str,
    operation: u64,
    navigation_generation: &AtomicU64,
    generation: u64,
    cancel_button: &AtomicBool,
) -> Option<&'static str> {
    if runtime.cancelled.load(Ordering::Acquire) || cancel_button.load(Ordering::Acquire) {
        Some("cancelled")
    } else if runtime.shutting_down.load(Ordering::Acquire) {
        Some("shutdown")
    } else if runtime.active_operation.load(Ordering::Acquire) != operation {
        Some("operation-superseded")
    } else if runtime.active_target().as_deref() != Some(column_id) {
        Some("target-changed")
    } else if navigation_generation.load(Ordering::Acquire) != generation {
        Some("navigation-generation-changed")
    } else {
        None
    }
}

fn responsive_pause(
    duration: Duration,
    runtime: &RewindRuntime,
    column_id: &str,
    operation: u64,
    navigation_generation: &AtomicU64,
    generation: u64,
    cancel_button: &AtomicBool,
) -> Result<(), &'static str> {
    let deadline = Instant::now() + duration;
    loop {
        if let Some(reason) = stop_reason(
            runtime,
            column_id,
            operation,
            navigation_generation,
            generation,
            cancel_button,
        ) {
            return Err(reason);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(());
        }
        thread::sleep(remaining.min(Duration::from_millis(40)));
    }
}

fn zero_progress_outcome(moved_total: f64) -> &'static str {
    if moved_total <= 0.5 {
        "unsupported-root-scroll"
    } else {
        "end-of-content"
    }
}

fn cdp_call(
    runtime: &RewindRuntime,
    view: &Webview<tauri::Wry>,
    method: &'static str,
    parameters: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let request_id = runtime
        .callback_gate
        .reserve()
        .ok_or("Another native WebView2 request is unresolved.")?;
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<String, String>>(1);
    let callback_tx = tx.clone();
    let gate = Arc::clone(&runtime.callback_gate);
    let dispatched = crate::native_views::call_devtools_protocol(
        view,
        method,
        &parameters.to_string(),
        move |result| {
            gate.complete(request_id);
            let _ = callback_tx.send(result);
        },
    );
    if let Err(error) = dispatched {
        runtime.callback_gate.complete(request_id);
        return Err(error);
    }
    let raw = rx.recv_timeout(CALLBACK_TIMEOUT).map_err(|_| {
        "WebView2 callback timed out; its native callback lease remains held.".to_owned()
    })??;
    serde_json::from_str(&raw).map_err(|_| "WebView2 returned invalid protocol JSON.".to_owned())
}

fn create_isolated_world(
    runtime: &RewindRuntime,
    view: &Webview<tauri::Wry>,
) -> Result<i64, String> {
    cdp_call(runtime, view, "Page.enable", serde_json::json!({}))?;
    cdp_call(runtime, view, "Runtime.enable", serde_json::json!({}))?;
    let tree = cdp_call(runtime, view, "Page.getFrameTree", serde_json::json!({}))?;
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
        .ok_or("WebView2 main-frame identifier was invalid.")?;
    let world = cdp_call(
        runtime,
        view,
        "Page.createIsolatedWorld",
        serde_json::json!({"frameId": frame_id, "worldName": "polydeck-feed-rewind", "grantUniveralAccess": false}),
    )?;
    world
        .get("executionContextId")
        .and_then(serde_json::Value::as_i64)
        .filter(|id| (1..=i32::MAX as i64).contains(id))
        .ok_or_else(|| "WebView2 isolated context identifier was invalid.".into())
}

fn evaluate_in_isolated_world(
    runtime: &RewindRuntime,
    view: &Webview<tauri::Wry>,
    context_id: i64,
    expression: String,
) -> Result<serde_json::Value, String> {
    let result = cdp_call(
        runtime,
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
        return Err("isolated scroll evaluation failed".into());
    }
    result
        .pointer("/result/value")
        .cloned()
        .ok_or_else(|| "isolated scroll returned no value".into())
}

fn evaluate_number(
    runtime: &RewindRuntime,
    view: &Webview<tauri::Wry>,
    context_id: i64,
    expression: String,
) -> Result<f64, String> {
    let number = evaluate_in_isolated_world(runtime, view, context_id, expression)?
        .as_f64()
        .ok_or("isolated scroll result was not numeric")?;
    if !valid_number(number) {
        return Err("isolated scroll result exceeded numeric bounds.".into());
    }
    Ok(number)
}

#[allow(clippy::too_many_arguments)]
fn run_operation(
    runtime: Arc<RewindRuntime>,
    app: AppHandle,
    view: Webview<tauri::Wry>,
    column_id: String,
    column_index: usize,
    navigation_generation: Arc<AtomicU64>,
    document_ready: Arc<AtomicBool>,
    generation: u64,
    operation: u64,
    level_index: usize,
    cancel_button: Arc<AtomicBool>,
    overlay: Arc<OverlayHandle>,
) {
    let started = Instant::now();
    let mut calls = 0u32;
    let mut moved_total = 0.0f64;
    let mut callback_total = Duration::ZERO;
    let mut outcome = "complete";
    let result = (|| -> Result<(), String> {
        let ready_deadline = Instant::now() + MAX_READY_WAIT;
        while !document_ready.load(Ordering::Acquire) {
            if let Some(reason) = stop_reason(
                &runtime,
                &column_id,
                operation,
                &navigation_generation,
                generation,
                &cancel_button,
            ) {
                outcome = reason;
                return Ok(());
            }
            if Instant::now() >= ready_deadline {
                outcome = "document-not-ready";
                return Ok(());
            }
            thread::sleep(Duration::from_millis(40));
        }
        let context = create_isolated_world(&runtime, &view)?;
        if let Some(reason) = stop_reason(
            &runtime,
            &column_id,
            operation,
            &navigation_generation,
            generation,
            &cancel_button,
        ) {
            outcome = reason;
            return Ok(());
        }
        let viewport = evaluate_number(&runtime, &view, context, "window.innerHeight".into())?;
        if !(1.0..=MAX_VIEWPORT_CSS).contains(&viewport) {
            return Err("viewport height outside allowed range".into());
        }
        let mut last_y = evaluate_number(&runtime, &view, context, "window.scrollY".into())?;
        let target_distance = viewport * f64::from(INTENSITY_VIEWPORTS[level_index]);
        if !valid_number(target_distance) {
            return Err("requested scroll distance outside allowed range".into());
        }
        runtime.log(&format!("rewind_metrics op={operation} target_index={} viewport_css={viewport:.1} initial_y_css={last_y:.1} requested_distance_css={target_distance:.1}", column_index + 1));
        let mut zero_progress_retries = 0u32;
        while moved_total + 0.5 < target_distance && calls < MAX_SCROLL_CALLS {
            if let Some(reason) = stop_reason(
                &runtime,
                &column_id,
                operation,
                &navigation_generation,
                generation,
                &cancel_button,
            ) {
                outcome = reason;
                break;
            }
            if started.elapsed() >= MAX_REWIND_DURATION {
                outcome = "duration-limit";
                break;
            }
            let requested = (target_distance - moved_total)
                .min(viewport)
                .min(MAX_STEP_CSS)
                .max(1.0);
            let expression =
                fixed_scroll_script(requested as u32).ok_or("scroll step outside allowed range")?;
            let dispatch_started = Instant::now();
            let after_y = evaluate_number(&runtime, &view, context, expression)?;
            let callback_elapsed = dispatch_started.elapsed();
            callback_total += callback_elapsed;
            if let Some(reason) = stop_reason(
                &runtime,
                &column_id,
                operation,
                &navigation_generation,
                generation,
                &cancel_button,
            ) {
                outcome = reason;
                break;
            }
            let moved = after_y - last_y;
            if !moved.is_finite() || moved < -0.5 || moved > requested + 2.0 {
                return Err("measured scroll movement outside validated bounds".into());
            }
            let moved = moved.max(0.0);
            calls += 1;
            moved_total += moved;
            last_y = after_y;
            runtime.log(&format!("rewind_step op={operation} call={calls} requested_css={requested:.1} moved_css={moved:.1} scroll_y_css={after_y:.1} callback_ms={:.2}", callback_elapsed.as_secs_f64() * 1000.0));
            if moved < requested - 1.0 {
                if moved <= 0.5 {
                    zero_progress_retries += 1;
                    if zero_progress_retries >= MAX_ZERO_PROGRESS_RETRIES {
                        outcome = zero_progress_outcome(moved_total);
                        break;
                    }
                } else {
                    zero_progress_retries = 0;
                }
                if let Err(reason) = responsive_pause(
                    END_OF_CONTENT_PAUSE,
                    &runtime,
                    &column_id,
                    operation,
                    &navigation_generation,
                    generation,
                    &cancel_button,
                ) {
                    outcome = reason;
                    break;
                }
            } else {
                zero_progress_retries = 0;
                if moved_total + 0.5 < target_distance {
                    if let Err(reason) = responsive_pause(
                        LOADING_PAUSE,
                        &runtime,
                        &column_id,
                        operation,
                        &navigation_generation,
                        generation,
                        &cancel_button,
                    ) {
                        outcome = reason;
                        break;
                    }
                }
            }
        }
        if calls >= MAX_SCROLL_CALLS && moved_total + 0.5 < target_distance && outcome == "complete"
        {
            outcome = "call-limit";
        }
        Ok(())
    })();
    if let Err(error) = result {
        outcome = if error.contains("callback timed out") {
            "callback-timeout"
        } else {
            "scroll-error"
        };
        // Error strings from the browser boundary are intentionally not logged;
        // the fixed operation contains no user/feed text to report.
        runtime.log(&format!("rewind_error op={operation} class={outcome}"));
    }
    overlay.hide();
    if runtime.active_operation.load(Ordering::Acquire) == operation {
        runtime.active.store(false, Ordering::Release);
        runtime.active_operation.store(0, Ordering::Release);
        if let Ok(mut target) = runtime.active_target.lock() {
            *target = None;
        }
    }
    runtime.log(&format!("rewind_finish op={operation} target_index={} outcome={outcome} calls={calls} moved_css={moved_total:.1} callback_total_ms={:.2} elapsed_ms={} cancel_button_hit={}", column_index + 1, callback_total.as_secs_f64() * 1000.0, started.elapsed().as_millis(), overlay.cancel_button_clicked()));
    let _ = app.emit_to(
        tauri::EventTarget::webview("shell"),
        "feed-rewind-finished",
        RewindFinished {
            outcome,
            level: ["soft", "medium", "strong", "extreme"][level_index],
            moved_css: moved_total,
        },
    );
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RewindFinished {
    outcome: &'static str,
    level: &'static str,
    moved_css: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intensity_levels_are_exact_and_closed() {
        assert_eq!(intensity_index("soft"), Some(0));
        assert_eq!(intensity_index("medium"), Some(1));
        assert_eq!(intensity_index("strong"), Some(2));
        assert_eq!(intensity_index("extreme"), Some(3));
        assert_eq!(intensity_index("unbounded"), None);
    }

    #[test]
    fn scroll_expression_accepts_only_bounded_integer_steps() {
        assert!(fixed_scroll_script(1).is_some());
        assert!(fixed_scroll_script(MAX_STEP_CSS as u32).is_some());
        assert!(fixed_scroll_script(0).is_none());
        assert!(fixed_scroll_script(MAX_STEP_CSS as u32 + 1).is_none());
    }

    #[test]
    fn callback_lease_stays_owned_until_completion() {
        let gate = CallbackGate::default();
        let first = gate.reserve().unwrap();
        assert!(gate.is_busy());
        assert!(gate.reserve().is_none());
        assert!(gate.complete(first));
        assert!(!gate.is_busy());
        assert!(!gate.complete(first));
    }

    #[test]
    fn result_numbers_reject_non_finite_and_out_of_range_values() {
        assert!(valid_number(0.0));
        assert!(valid_number(1.0));
        assert!(!valid_number(f64::NAN));
        assert!(!valid_number(f64::INFINITY));
        assert!(!valid_number(-1.0));
        assert!(!valid_number(MAX_VIEWPORT_CSS * 1_000.0 + 1.0));
    }

    #[test]
    fn zero_progress_distinguishes_non_scrollable_root_from_end_of_content() {
        assert_eq!(zero_progress_outcome(0.0), "unsupported-root-scroll");
        assert_eq!(zero_progress_outcome(0.5), "unsupported-root-scroll");
        assert_eq!(zero_progress_outcome(0.6), "end-of-content");
        assert_eq!(zero_progress_outcome(8_880.8), "end-of-content");
    }

    #[test]
    fn retry_budget_allows_sixty_viewports_and_four_boundary_probes() {
        assert_eq!(INTENSITY_VIEWPORTS[3], 60);
        assert_eq!(MAX_SCROLL_CALLS, 64);
        assert!(MAX_SCROLL_CALLS >= INTENSITY_VIEWPORTS[3] + 4);
    }

    #[test]
    fn loading_wait_checks_cancellation_without_waiting_out_the_interval() {
        let runtime = RewindRuntime::new();
        let generation = AtomicU64::new(4);
        let cancel = AtomicBool::new(true);
        let started = Instant::now();
        let result = responsive_pause(
            Duration::from_secs(2),
            &runtime,
            "column-1",
            1,
            &generation,
            4,
            &cancel,
        );
        assert_eq!(result, Err("cancelled"));
        assert!(started.elapsed() < Duration::from_millis(50));
    }
}
