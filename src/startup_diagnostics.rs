//! Small, local startup-stage recorder. It stores timings only (no URLs, titles,
//! profile paths, page text, or authentication data) and keeps one rotated file.

use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use tauri::webview::PageLoadEvent;

const MAX_LOG_BYTES: u64 = 256 * 1024;
const LOG_NAME: &str = "startup-stage-timings.csv";

static DIAGNOSTICS: OnceLock<StartupDiagnostics> = OnceLock::new();

struct Event {
    elapsed_ms: u64,
    name: &'static str,
    ordinal: Option<usize>,
    kind: Option<&'static str>,
    duration_ms: Option<u64>,
}

#[derive(Default)]
struct State {
    expected: HashMap<String, (usize, &'static str)>,
    started: HashSet<String>,
    finished: HashSet<String>,
    view_started_at: HashMap<String, Instant>,
    pending: Vec<Event>,
}

pub struct StartupDiagnostics {
    began: Instant,
    run_id: u128,
    root: PathBuf,
    state: Mutex<State>,
}

impl StartupDiagnostics {
    fn new(root: PathBuf, began: Instant) -> Self {
        let run_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        Self {
            began,
            run_id,
            root,
            state: Mutex::new(State::default()),
        }
    }

    pub fn install(root: PathBuf, began: Instant) {
        let _ = DIAGNOSTICS.set(Self::new(root, began));
    }

    pub fn record_stage(
        name: &'static str,
        duration: Duration,
        view: Option<(usize, &'static str)>,
    ) {
        let Some(diagnostics) = DIAGNOSTICS.get() else {
            return;
        };
        if let Ok(mut state) = diagnostics.state.lock() {
            state.pending.push(Event {
                elapsed_ms: diagnostics
                    .began
                    .elapsed()
                    .as_millis()
                    .min(u64::MAX as u128) as u64,
                name,
                ordinal: view.map(|item| item.0),
                kind: view.map(|item| item.1),
                duration_ms: Some(duration.as_millis().min(u64::MAX as u128) as u64),
            });
        }
    }

    pub fn record_marker(name: &'static str) {
        let Some(diagnostics) = DIAGNOSTICS.get() else {
            return;
        };
        if let Ok(mut state) = diagnostics.state.lock() {
            state.pending.push(Event {
                elapsed_ms: diagnostics
                    .began
                    .elapsed()
                    .as_millis()
                    .min(u64::MAX as u128) as u64,
                name,
                ordinal: None,
                kind: None,
                duration_ms: None,
            });
        }
    }

    pub fn set_initial_views(views: impl IntoIterator<Item = (String, usize, &'static str)>) {
        let Some(diagnostics) = DIAGNOSTICS.get() else {
            return;
        };
        if let Ok(mut state) = diagnostics.state.lock() {
            state.expected = views
                .into_iter()
                .map(|(label, ordinal, kind)| (label, (ordinal, kind)))
                .collect();
        }
    }

    pub fn record_page_load(label: &str, event: PageLoadEvent) {
        let Some(diagnostics) = DIAGNOSTICS.get() else {
            return;
        };
        let Ok(mut state) = diagnostics.state.lock() else {
            return;
        };
        let Some((ordinal, kind)) = state.expected.get(label).copied() else {
            return;
        };
        match event {
            PageLoadEvent::Started if state.started.insert(label.to_owned()) => {
                state
                    .view_started_at
                    .insert(label.to_owned(), Instant::now());
                state.pending.push(Event {
                    elapsed_ms: diagnostics
                        .began
                        .elapsed()
                        .as_millis()
                        .min(u64::MAX as u128) as u64,
                    name: "website-content-load-started",
                    ordinal: Some(ordinal),
                    kind: Some(kind),
                    duration_ms: None,
                });
            }
            PageLoadEvent::Finished if state.finished.insert(label.to_owned()) => {
                let duration_ms = state
                    .view_started_at
                    .get(label)
                    .map(|started| started.elapsed().as_millis().min(u64::MAX as u128) as u64);
                state.pending.push(Event {
                    elapsed_ms: diagnostics
                        .began
                        .elapsed()
                        .as_millis()
                        .min(u64::MAX as u128) as u64,
                    name: "website-content-ready",
                    ordinal: Some(ordinal),
                    kind: Some(kind),
                    duration_ms,
                });
                if state.finished.len() == state.expected.len() {
                    state.pending.push(Event {
                        elapsed_ms: diagnostics
                            .began
                            .elapsed()
                            .as_millis()
                            .min(u64::MAX as u128) as u64,
                        name: "all-website-content-ready",
                        ordinal: None,
                        kind: None,
                        duration_ms: None,
                    });
                }
            }
            _ => return,
        }
        drop(state);
        Self::flush();
    }

    pub fn flush() {
        let Some(diagnostics) = DIAGNOSTICS.get() else {
            return;
        };
        let Ok(mut state) = diagnostics.state.lock() else {
            return;
        };
        if state.pending.is_empty() {
            return;
        }
        let path = diagnostics.root.join(LOG_NAME);
        if fs::create_dir_all(&diagnostics.root).is_err() {
            state.pending.clear();
            return;
        }
        if fs::metadata(&path).is_ok_and(|metadata| metadata.len() > MAX_LOG_BYTES) {
            let previous = diagnostics.root.join("startup-stage-timings.previous.csv");
            let _ = fs::remove_file(&previous);
            let _ = fs::rename(&path, previous);
        }
        let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
            state.pending.clear();
            return;
        };
        if file.metadata().is_ok_and(|metadata| metadata.len() == 0)
            && writeln!(
                file,
                "run_id,elapsed_ms,event,view_ordinal,view_kind,duration_ms"
            )
            .is_err()
        {
            state.pending.clear();
            return;
        }
        for event in state.pending.drain(..) {
            let ordinal = event
                .ordinal
                .map(|value| value.to_string())
                .unwrap_or_default();
            let kind = event.kind.unwrap_or_default();
            let duration = event
                .duration_ms
                .map(|value| value.to_string())
                .unwrap_or_default();
            if writeln!(
                file,
                "{},{},{},{},{},{}",
                diagnostics.run_id, event.elapsed_ms, event.name, ordinal, kind, duration
            )
            .is_err()
            {
                break;
            }
        }
        let _ = file.flush();
    }
}
