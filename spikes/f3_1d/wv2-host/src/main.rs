#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use tauri::{WebviewUrl, WebviewWindowBuilder, webview::PageLoadEvent};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR,
    Microsoft::Web::WebView2::Win32::ICoreWebView2,
};

const PROBE: &str = include_str!("../../../f3_1b/anchor_probe.js");
const RESUME_URL: &str = "https://tauri.localhost/feed.html?case=resume";

#[derive(Clone)]
struct State {
    output_dir: PathBuf,
    anchor_path: PathBuf,
    phase: Arc<AtomicU8>,
    initial_loader: Arc<Mutex<Option<String>>>,
}

fn main() {
    let repo = fs::canonicalize(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
        .expect("resolve repository root");
    let output_dir = repo.join("target/f3_1d");
    let run_stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before epoch")
        .as_nanos();
    let profile_dir = output_dir.join(format!(
        "webview2-profile-{}-{run_stamp}",
        std::process::id()
    ));
    let anchor_path = output_dir.join("webview2-anchor.synthetic.json");
    fs::create_dir_all(&profile_dir).expect("create disposable WebView2 profile");
    fs::create_dir_all(&output_dir).expect("create isolated evidence directory");
    let state = State {
        output_dir,
        anchor_path,
        phase: Arc::new(AtomicU8::new(0)),
        initial_loader: Arc::new(Mutex::new(None)),
    };

    let builder_state = state.clone();
    let result = tauri::Builder::default()
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let fixture = WebviewUrl::App("feed.html?case=initial".into());
            let timeout_state = builder_state.clone();
            let window = WebviewWindowBuilder::new(app, "fixture", fixture)
                .title("F3.1D — Local WebView2 Anchor Fixture")
                .inner_size(1000.0, 760.0)
                .resizable(false)
                .devtools(false)
                .use_https_scheme(true)
                .data_directory(profile_dir.clone())
                .on_navigation(|url| {
                    url.scheme() == "https"
                        && url.host_str() == Some("tauri.localhost")
                        && url.path() == "/feed.html"
                        && url.username().is_empty()
                        && url.password().is_none()
                        && matches!(url.query(), Some("case=initial" | "case=resume"))
                })
                .on_page_load(move |window, payload| {
                    if payload.event() != PageLoadEvent::Finished {
                        return;
                    }
                    let stage = builder_state.phase.load(Ordering::SeqCst);
                    match stage {
                        0 if builder_state.phase.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_ok() => {
                            let state = builder_state.clone();
                            let app = app_handle.clone();
                            let _ = window.with_webview(move |platform| {
                                let controller = platform.controller();
                                let core = match unsafe { controller.CoreWebView2() } {
                                    Ok(core) => core,
                                    Err(error) => return fail(&state, &app, format!("CoreWebView2 unavailable: {error}")),
                                };
                                start_capture(core, state, app);
                            });
                        }
                        2 if builder_state.phase.compare_exchange(2, 3, Ordering::SeqCst, Ordering::SeqCst).is_ok() => {
                            let state = builder_state.clone();
                            let app = app_handle.clone();
                            let _ = window.with_webview(move |platform| {
                                let controller = platform.controller();
                                let core = match unsafe { controller.CoreWebView2() } {
                                    Ok(core) => core,
                                    Err(error) => return fail(&state, &app, format!("CoreWebView2 unavailable after document recreation: {error}")),
                                };
                                start_restore(core, state, app);
                            });
                        }
                        _ => {}
                    }
                })
                .build()?;

            let timeout_app = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(90));
                if timeout_state.phase.load(Ordering::SeqCst) != 4 {
                    fail(&timeout_state, &timeout_app, "90-second WebView2 probe deadline exceeded".into());
                }
            });
            window.show()?;
            Ok(())
        })
        .run(tauri::generate_context!());

    if let Err(error) = result {
        write_json(
            &state.output_dir.join("webview2-results.json"),
            json!({
                "status": "FAIL",
                "runtime": "WebView2 through pinned Tauri/Wry host",
                "error": error.to_string(),
                "profileRetained": true
            }),
        );
        std::process::exit(1);
    }
}

fn cdp(
    core: ICoreWebView2,
    method: &'static str,
    params: Value,
    callback: impl FnOnce(Result<Value, String>) + 'static,
) {
    let method_text = CoTaskMemPWSTR::from(method);
    let params_text = CoTaskMemPWSTR::from(params.to_string().as_str());
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, response| {
            let value = result
                .map_err(|error| format!("{method} failed: {error}"))
                .and_then(|()| {
                    serde_json::from_str(&response).map_err(|error| {
                        format!(
                            "{method} returned invalid JSON: {error}; response length {}",
                            response.len()
                        )
                    })
                });
            callback(value);
            Ok(())
        }));
    let method_pcwstr = method_text.as_ref();
    let params_pcwstr = params_text.as_ref();
    if let Err(error) = unsafe {
        core.CallDevToolsProtocolMethod(
            *method_pcwstr.as_pcwstr(),
            *params_pcwstr.as_pcwstr(),
            &handler,
        )
    } {
        // The call itself failed before WebView2 accepted the asynchronous request.
        // The callback owns completion reporting for accepted requests.
        eprintln!("WebView2 CDP {method} call failed: {error}");
    }
}

fn runtime_eval(
    core: ICoreWebView2,
    expression: String,
    context_id: Option<i64>,
    callback: impl FnOnce(Result<Value, String>) + 'static,
) {
    let mut params = json!({
        "expression": expression,
        "awaitPromise": true,
        "returnByValue": true,
        "userGesture": false,
        "includeCommandLineAPI": false
    });
    if let Some(context_id) = context_id {
        params["contextId"] = json!(context_id);
    }
    cdp(core, "Runtime.evaluate", params, move |result| {
        callback(result.and_then(|value| {
            if !value["exceptionDetails"].is_null() {
                return Err("Runtime.evaluate returned exception details".into());
            }
            Ok(value["result"]["value"].clone())
        }));
    });
}

fn get_frame(
    core: ICoreWebView2,
    callback: impl FnOnce(Result<(String, String), String>) + 'static,
) {
    cdp(core, "Page.getFrameTree", json!({}), move |result| {
        callback(result.and_then(|value| {
            let frame = &value["frameTree"]["frame"];
            let id = frame["id"]
                .as_str()
                .ok_or("missing main frame id")?
                .to_string();
            let loader = frame["loaderId"]
                .as_str()
                .ok_or("missing document loader id")?
                .to_string();
            let url = frame["url"].as_str().ok_or("missing document URL")?;
            if !url.starts_with("https://tauri.localhost/feed.html?case=") {
                return Err("WebView2 main frame is not the bundled local fixture route".into());
            }
            Ok((id, loader))
        }));
    });
}

fn create_isolated_world(
    core: ICoreWebView2,
    frame_id: String,
    callback: impl FnOnce(Result<i64, String>) + 'static,
) {
    cdp(
        core,
        "Page.createIsolatedWorld",
        json!({
            "frameId": frame_id,
            "worldName": "PolydeckF31DAnchorProbe",
            "grantUniveralAccess": false
        }),
        move |result| {
            callback(result.and_then(|value| {
                value["executionContextId"]
                    .as_i64()
                    .ok_or_else(|| "missing isolated context id".into())
            }));
        },
    );
}

fn start_capture(core: ICoreWebView2, state: State, app: tauri::AppHandle) {
    let core_for_enable = core.clone();
    cdp(core.clone(), "Page.enable", json!({}), move |enabled| {
        if let Err(error) = enabled {
            return fail(&state, &app, error);
        }
        cdp(
            core_for_enable.clone(),
            "Runtime.enable",
            json!({}),
            move |enabled| {
                if let Err(error) = enabled {
                    return fail(&state, &app, error);
                }
                let core_for_frame = core_for_enable.clone();
                get_frame(core_for_enable, move |frame_result| {
                    let (frame_id, loader) = match frame_result {
                        Ok(value) => value,
                        Err(error) => return fail(&state, &app, error),
                    };
                    *state.initial_loader.lock().unwrap() = Some(loader);
                    runtime_eval(
                        core_for_frame.clone(),
                        "window.fixtureOps.positionKnownAnchor('item-040',0.3)".into(),
                        None,
                        move |position| {
                            let positioned = match position {
                                Ok(value) if value["status"] == "positioned" => value,
                                Ok(value) => {
                                    return fail(
                                        &state,
                                        &app,
                                        format!(
                                            "synthetic positioning failed: {}",
                                            value["status"]
                                        ),
                                    );
                                }
                                Err(error) => return fail(&state, &app, error),
                            };
                            let _ = positioned;
                            create_isolated_world(
                                core_for_frame.clone(),
                                frame_id,
                                move |context| {
                                    let context = match context {
                                        Ok(value) => value,
                                        Err(error) => return fail(&state, &app, error),
                                    };
                                    let expression = format!("({PROBE}).capture()");
                                    runtime_eval(
                                        core_for_frame.clone(),
                                        expression,
                                        Some(context),
                                        move |capture| {
                                            let capture = match capture {
                                                Ok(value) => value,
                                                Err(error) => return fail(&state, &app, error),
                                            };
                                            let anchor = match validate_capture(&capture) {
                                                Ok(value) => value,
                                                Err(error) => return fail(&state, &app, error),
                                            };
                                            write_json(&state.anchor_path, anchor.clone());
                                            state.phase.store(2, Ordering::SeqCst);
                                            let uri = CoTaskMemPWSTR::from(RESUME_URL);
                                            let uri = uri.as_ref();
                                            if let Err(error) =
                                                unsafe { core_for_frame.Navigate(*uri.as_pcwstr()) }
                                            {
                                                return fail(
                                                    &state,
                                                    &app,
                                                    format!(
                                                        "failed to create second fixture document: {error}"
                                                    ),
                                                );
                                            }
                                        },
                                    );
                                },
                            );
                        },
                    );
                });
            },
        );
    });
}

fn start_restore(core: ICoreWebView2, state: State, app: tauri::AppHandle) {
    let anchor: Value = match fs::read_to_string(&state.anchor_path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
    {
        Some(value) => value,
        None => {
            return fail(
                &state,
                &app,
                "synthetic anchor persistence file missing/invalid".into(),
            );
        }
    };
    if !validate_anchor_record(&anchor) {
        return fail(&state, &app, "host rejected persisted anchor record".into());
    }
    cdp(core.clone(), "Page.enable", json!({}), move |enabled| {
        if let Err(error) = enabled {
            return fail(&state, &app, error);
        }
        cdp(core.clone(), "Runtime.enable", json!({}), move |enabled| {
            if let Err(error) = enabled {
                return fail(&state, &app, error);
            }
            let core_for_frame = core.clone();
            get_frame(core.clone(), move |frame_result| {
                let (frame_id, current_loader) = match frame_result {
                    Ok(value) => value,
                    Err(error) => return fail(&state, &app, error),
                };
                let initial_loader = state
                    .initial_loader
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_default();
                if current_loader == initial_loader {
                    return fail(&state, &app, "document generation did not change".into());
                }
                runtime_eval(
                    core_for_frame.clone(),
                    "window.fixtureOps.prepend(7)".into(),
                    None,
                    move |inserted| {
                        if let Err(error) = inserted {
                            return fail(&state, &app, error);
                        }
                        create_isolated_world(core_for_frame.clone(), frame_id, move |context| {
                            let context = match context {
                                Ok(value) => value,
                                Err(error) => return fail(&state, &app, error),
                            };
                            let probe_info = format!(
                                "(()=>{{const p=({PROBE});return {{pageGlobalVisible:p.pageGlobalVisible,sharedDom:document.querySelector('[data-synthetic-id=\"new-001\"]')!==null}}}})()"
                            );
                            runtime_eval(
                                core_for_frame.clone(),
                                probe_info,
                                Some(context),
                                move |info| {
                                    let info = match info {
                                        Ok(value) => value,
                                        Err(error) => return fail(&state, &app, error),
                                    };
                                    runtime_eval(core_for_frame.clone(), "({probeGlobal:typeof window.__f31cProbeMarker,hostInvoke:typeof window.__TAURI_INTERNALS__})".into(), None, move |main_world| {
                                let main_world = match main_world { Ok(value) => value, Err(error) => return fail(&state, &app, error) };
                                if info["pageGlobalVisible"] != false || info["sharedDom"] != true
                                    || main_world["probeGlobal"] != "undefined" {
                                    return fail(&state, &app, format!(
                                        "WebView2 isolated-world assertion failed: pageGlobalVisible={}, sharedDom={}, mainProbeGlobal={}",
                                        info["pageGlobalVisible"], info["sharedDom"], main_world["probeGlobal"]
                                    ));
                                }
                                let expression = format!("({PROBE}).restore({anchor})");
                                runtime_eval(core_for_frame.clone(), expression, Some(context), move |restored| {
                                    let restored = match restored { Ok(value) => value, Err(error) => return fail(&state, &app, error) };
                                    let expected_id = anchor["id"].as_str().unwrap_or_default().to_string();
                                    if restored["status"] != "restored" || restored["id"] != expected_id {
                                        return fail(&state, &app, format!("semantic restoration mismatch: {restored}"));
                                    }
                                    runtime_eval(core_for_frame.clone(), "window.fixtureOps.scrollToNext('item-040')".into(), None, move |older| {
                                        let older = match older { Ok(value) => value, Err(error) => return fail(&state, &app, error) };
                                        let record = json!({
                                            "status": "PASS",
                                            "runtime": "WebView2 via ICoreWebView2.CallDevToolsProtocolMethod",
                                            "evidenceKind": "agent-executed synthetic local fixture",
                                            "webViewDestroyed": false,
                                            "documentGenerationChanged": true,
                                            "savedSyntheticId": expected_id,
                                            "restoredSyntheticId": restored["id"],
                                            "semanticMatch": true,
                                            "requestedViewportRatio": anchor["viewportRatio"],
                                            "measuredErrorViewportHeights": restored["errorViewportHeights"],
                                            "nextOlder": older,
                                            "nextOlderCorrect": older["id"] == "item-041" && older["visible"] == true,
                                            "isolatedGlobals": main_world["probeGlobal"] == "undefined" && info["pageGlobalVisible"] == false,
                                            "sharedDom": info["sharedDom"],
                                            "tauriInternalSymbolPresent": main_world["hostInvoke"] != "undefined",
                                            "configuredCapabilities": 0,
                                            "declaredApplicationCommandHandlers": 0,
                                            "profileRetained": true
                                        });
                                        write_json(&state.output_dir.join("webview2-results.json"), record.clone());
                                        state.phase.store(4, Ordering::SeqCst);
                                        if record["nextOlderCorrect"] == true { app.exit(0); } else { app.exit(2); }
                                    });
                                });
                            });
                                },
                            );
                        });
                    },
                );
            });
        });
    });
}

fn validate_capture(value: &Value) -> Result<Value, String> {
    if value["status"] != "captured" {
        return Err(format!("capture status was {}", value["status"]));
    }
    let record = json!({ "v": 1, "id": value["id"], "viewportRatio": value["viewportRatio"] });
    if validate_anchor_record(&record) {
        Ok(record)
    } else {
        Err("host rejected page-derived anchor".into())
    }
}

fn validate_anchor_record(value: &Value) -> bool {
    if value.as_object().is_none_or(|object| {
        object.len() != 3
            || !object.contains_key("v")
            || !object.contains_key("id")
            || !object.contains_key("viewportRatio")
    }) {
        return false;
    }
    if value["v"] != 1 {
        return false;
    }
    let Some(id) = value["id"].as_str() else {
        return false;
    };
    if id.len() > 2048 || !id.starts_with("https://fixture.invalid/posts/") {
        return false;
    }
    let slug = id.trim_start_matches("https://fixture.invalid/posts/");
    if slug.is_empty()
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return false;
    }
    value["viewportRatio"]
        .as_f64()
        .is_some_and(|ratio| ratio.is_finite() && (0.0..=1.0).contains(&ratio))
}

fn fail(state: &State, app: &tauri::AppHandle, error: String) {
    state.phase.store(4, Ordering::SeqCst);
    write_json(
        &state.output_dir.join("webview2-results.json"),
        json!({
            "status": "FAIL",
            "runtime": "WebView2 via ICoreWebView2.CallDevToolsProtocolMethod",
            "error": error,
            "profileRetained": true
        }),
    );
    app.exit(1);
}

fn write_json(path: &PathBuf, value: Value) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(
        path,
        format!(
            "{}\n",
            serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into())
        ),
    );
}
