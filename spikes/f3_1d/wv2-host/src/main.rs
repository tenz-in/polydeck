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
use tauri::{
    WebviewUrl, WebviewWindowBuilder,
    webview::{PageLoadEvent, Url},
};
use windows::core::PWSTR;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR,
    Microsoft::Web::WebView2::Win32::ICoreWebView2,
};

const PROBE: &str = include_str!("../../../f3_1b/anchor_probe.js");
const RESUME_URL: &str = "https://tauri.localhost/feed.html?case=resume";
const PUBLIC_BSKY_URL: &str = "https://bsky.app/profile/bsky.app";
const BSKY_CAPTURE: &str = r#"(()=>{
  if(location.origin!=='https://bsky.app'||!location.pathname.startsWith('/profile/'))return {status:'wrong-origin-or-route'};
  const x=Math.round(innerWidth*.5), y=Math.round(innerHeight*.4), hits=document.elementsFromPoint(x,y).slice(0,8);
  let scanned=0;
  for(const hit of hits){for(let root=hit,depth=0;root&&depth<32;root=root.parentElement,depth++){
    const walker=document.createTreeWalker(root,NodeFilter.SHOW_ELEMENT);const matches=new Map();let node;
    while((node=walker.nextNode())&&++scanned<=1200){if(node.tagName==='A'){const u=new URL(node.href,location.href);if(u.origin==='https://bsky.app'&&/^\/profile\/[^/]+\/post\/[^/?#]+$/.test(u.pathname)){const r=node.getBoundingClientRect();if(r.bottom>0&&r.top<innerHeight)matches.set(u.href,r.top/innerHeight)}}}
    if(matches.size)return matches.size===1?{status:'captured',id:[...matches.keys()][0],viewportRatio:[...matches.values()][0]}:{status:'ambiguous-anchor'};
    if(scanned>1200)break;
  }}
  return {status:scanned>1200?'scan-limit':'no-visible-post-link'};
})()"#;

#[derive(Clone)]
struct State {
    output_dir: PathBuf,
    anchor_path: PathBuf,
    phase: Arc<AtomicU8>,
    initial_loader: Arc<Mutex<Option<String>>>,
    live_bsky: bool,
    live_anchor: Arc<Mutex<Option<Value>>>,
    origin_diagnostics: Arc<Mutex<Vec<Value>>>,
}

fn main() {
    let live_bsky = std::env::args().any(|arg| arg == "--site=bluesky");
    let repo = fs::canonicalize(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
        .expect("resolve repository root");
    let output_dir = repo.join(if live_bsky {
        "target/f3_1e"
    } else {
        "target/f3_1d"
    });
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
        live_bsky,
        live_anchor: Arc::new(Mutex::new(None)),
        origin_diagnostics: Arc::new(Mutex::new(Vec::new())),
    };
    if live_bsky { record_origin_value(&state, "application-start", json!({"phase": "before-setup"}), None); }

    let builder_state = state.clone();
    let result = tauri::Builder::default()
        .setup(move |app| {
            if builder_state.live_bsky { record_origin_value(&builder_state, "tauri-setup", json!({"entered": true}), None); }
            let app_handle = app.handle().clone();
            let initial_url = if builder_state.live_bsky {
                WebviewUrl::External(PUBLIC_BSKY_URL.parse().expect("valid public URL"))
            } else {
                WebviewUrl::App("feed.html?case=initial".into())
            };
            let timeout_state = builder_state.clone();
            let navigation_live_bsky = builder_state.live_bsky;
            let diagnostics_enabled = builder_state.live_bsky;
            let post_setup_state = builder_state.clone();
            let navigation_state = builder_state.clone();
            let window = WebviewWindowBuilder::new(app, "fixture", initial_url)
                .title(if builder_state.live_bsky { "F3.1E — Public Bluesky Feasibility" } else { "F3.1D — Local WebView2 Anchor Fixture" })
                .inner_size(1000.0, 760.0)
                .resizable(false)
                .devtools(false)
                .use_https_scheme(true)
                .data_directory(profile_dir.clone())
                .on_navigation(move |url| {
                    if navigation_live_bsky {
                        let allowed = url.scheme() == "https"
                            && url.host_str() == Some("bsky.app")
                            && url.username().is_empty()
                            && url.password().is_none()
                            && url.path().starts_with("/");
                        record_origin(&navigation_state, "navigation-starting", Some(url), Some(allowed));
                        return allowed;
                    }
                    url.scheme() == "https"
                        && url.host_str() == Some("tauri.localhost")
                        && url.path() == "/feed.html"
                        && url.username().is_empty()
                        && url.password().is_none()
                        && matches!(url.query(), Some("case=initial" | "case=resume"))
                })
                .on_page_load(move |window, payload| {
                    if builder_state.live_bsky {
                        record_origin(&builder_state, match payload.event() { PageLoadEvent::Started => "tauri-page-load-started", PageLoadEvent::Finished => "tauri-page-load-finished" }, Some(payload.url()), None);
                    }
                    if payload.event() != PageLoadEvent::Finished {
                        return;
                    }
                    // Tauri/Wry can report a finished bootstrap document while the
                    // external WebView navigation is still settling. Never use that
                    // event to query the frame tree or execute the site probe.
                    if builder_state.live_bsky {
                        let loaded = payload.url();
                        if loaded.scheme() != "https"
                            || loaded.host_str() != Some("bsky.app")
                            || !loaded.username().is_empty()
                            || loaded.password().is_some()
                        {
                            return;
                        }
                    }
                    let stage = builder_state.phase.load(Ordering::SeqCst);
                    match stage {
                        0 if builder_state.phase.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_ok() => {
                            let state = builder_state.clone();
                            let app = app_handle.clone();
                            if state.live_bsky {
                                let _ = window.with_webview(move |platform| {
                                    let core = match unsafe { platform.controller().CoreWebView2() } {
                                        Ok(core) => core,
                                        Err(error) => return fail(&state, &app, format!("WebView2 controller unavailable: {error}")),
                                    };
                                    let native_source = core_source_origin(&core);
                                    record_origin_value(&state, "corewebview2-source", native_source.clone(), None);
                                    start_live_capture(core, state, app, native_source);
                                });
                                return;
                            }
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
                            if state.live_bsky {
                                let _ = window.with_webview(move |platform| {
                                    let core = match unsafe { platform.controller().CoreWebView2() } {
                                        Ok(core) => core,
                                        Err(error) => return fail(&state, &app, format!("WebView2 controller unavailable after reload: {error}")),
                                    };
                                    let native_source = core_source_origin(&core);
                                    record_origin_value(&state, "corewebview2-source-after-reload", native_source.clone(), None);
                                    start_live_restore(core, state, app, native_source);
                                });
                                return;
                            }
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
            if diagnostics_enabled { record_origin_value(&post_setup_state, "webview-window-built", json!({"built": true}), None); }

            let timeout_app = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(90));
                if timeout_state.phase.load(Ordering::SeqCst) != 4 {
                    fail(&timeout_state, &timeout_app, "90-second WebView2 probe deadline exceeded".into());
                }
            });
            window.show()?;
            if diagnostics_enabled { record_origin_value(&post_setup_state, "window-show-requested", json!({"shown": true}), None); }
            Ok(())
        })
        .run(tauri::generate_context!());

    if live_bsky { record_origin_value(&state, "tauri-run-returned", json!({"returned": true}), None); }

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

fn origin_summary(raw: &str) -> Value {
    match Url::parse(raw) {
        Ok(url) => {
            let hostname = url.host_str();
            let host_class = match hostname {
                Some("bsky.app") => "approved-host",
                Some("tauri.localhost") => "local-app-host",
                Some(_) => "other-host",
                None => "no-host",
            };
            json!({"scheme": url.scheme(), "hostClass": host_class,
                "hostname": hostname.filter(|host| *host == "bsky.app" || *host == "tauri.localhost"),
                "hasCredentials": !url.username().is_empty() || url.password().is_some()})
        }
        Err(_) => json!({"scheme": "unparseable", "hostClass": "unparseable", "hostname": null, "hasCredentials": false}),
    }
}

fn record_origin(state: &State, stage: &str, url: Option<&Url>, allowed: Option<bool>) {
    let summary = url.map(|url| origin_summary(url.as_str())).unwrap_or_else(|| json!({}));
    record_origin_value(state, stage, summary, allowed);
}

fn record_origin_value(state: &State, stage: &str, summary: Value, allowed: Option<bool>) {
    let mut events = state.origin_diagnostics.lock().unwrap();
    let mut event = json!({"stage": stage, "origin": summary});
    if let Some(allowed) = allowed { event["allowedByHarness"] = json!(allowed); }
    events.push(event);
    write_json(&state.output_dir.join("origin-diagnostics.json"), json!({"phase": "F3.1F", "events": *events}));
}

fn core_source_origin(core: &ICoreWebView2) -> Value {
    let mut source = PWSTR::null();
    match unsafe { core.Source(&mut source) } {
        Ok(()) => origin_summary(&CoTaskMemPWSTR::from(source).to_string()),
        Err(_) => json!({"scheme": "unavailable", "hostClass": "unavailable", "hostname": null, "hasCredentials": false}),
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

fn enable_cdp_domains(core: ICoreWebView2, callback: impl FnOnce(Result<(), String>) + 'static) {
    cdp(core.clone(), "Page.enable", json!({}), move |page| {
        if let Err(error) = page.map_err(|error| error.to_string()) {
            return callback(Err(error));
        }
        cdp(core, "Runtime.enable", json!({}), move |runtime| {
            callback(runtime.map(|_| ()).map_err(|error| error.to_string()));
        });
    });
}

fn get_bsky_frame(
    core: ICoreWebView2,
    native_source: Value,
    state: State,
    callback: impl FnOnce(Result<(String, String, bool), String>) + 'static,
) {
    cdp(core, "Page.getFrameTree", json!({}), move |result| {
        let parsed = result.and_then(|value| {
            let frame = &value["frameTree"]["frame"];
            let id = frame["id"]
                .as_str()
                .ok_or("missing main frame id")?
                .to_string();
            let loader = frame["loaderId"]
                .as_str()
                .ok_or("missing document loader id")?
                .to_string();
            let raw_url = frame["url"].as_str().ok_or("missing main frame URL")?;
            let url = Url::parse(raw_url)
                .map_err(|_| "invalid main frame URL")?;
            let summary = origin_summary(raw_url);
            record_origin_value(&state, "cdp-main-frame", summary.clone(),
                Some(url.scheme() == "https" && url.host_str() == Some("bsky.app") && url.username().is_empty() && url.password().is_none()));
            let callback_origin = state.origin_diagnostics.lock().unwrap().iter().rev()
                .find(|item| item["stage"] == "tauri-page-load-finished")
                .map(|item| item["origin"].clone()).unwrap_or(Value::Null);
            record_origin_value(&state, "origin-consistency", json!({
                "tauriCallbackMatchesNativeSource": callback_origin == native_source,
                "nativeSourceMatchesCdpMainFrame": native_source == summary,
                "callbackAndCdpMatch": callback_origin == summary,
                "frameIdPresent": !id.is_empty(), "loaderIdPresent": !loader.is_empty()
            }), None);
            if url.scheme() != "https"
                || url.host_str() != Some("bsky.app")
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err("main frame is outside the reviewed HTTPS Bluesky origin".into());
            }
            Ok((id, loader, url.path().starts_with("/profile/")))
        });
        callback(parsed);
    });
}

fn validate_bsky_anchor(value: &Value) -> Result<Value, String> {
    if value.as_object().is_none_or(|object| {
        object.len() != 3
            || !object.contains_key("status")
            || !object.contains_key("id")
            || !object.contains_key("viewportRatio")
    }) {
        return Err("host rejected unexpected anchor result schema".into());
    }
    if value["status"] != "captured" {
        return Err("no unique visible Bluesky post permalink was found".into());
    }
    let id = value["id"].as_str().ok_or("missing permalink")?;
    let url = Url::parse(id).map_err(|_| "invalid permalink")?;
    let segments: Vec<_> = url
        .path_segments()
        .ok_or("invalid permalink path")?
        .collect();
    if url.scheme() != "https"
        || url.host_str() != Some("bsky.app")
        || !url.username().is_empty()
        || url.password().is_some()
        || segments.len() != 4
        || segments[0] != "profile"
        || segments[2] != "post"
        || segments[1].is_empty()
        || segments[3].is_empty()
        || id.len() > 2048
    {
        return Err("host rejected the page-derived Bluesky permalink".into());
    }
    let ratio = value["viewportRatio"]
        .as_f64()
        .ok_or("missing geometry ratio")?;
    if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
        return Err("host rejected page-derived viewport geometry".into());
    }
    Ok(json!({"id": id, "viewportRatio": ratio}))
}

fn start_live_capture(core: ICoreWebView2, state: State, app: tauri::AppHandle, native_source: Value) {
    let core_for_ops = core.clone();
    enable_cdp_domains(core, move |enabled| {
        if let Err(error) = enabled {
            return fail(&state, &app, error);
        }
        get_bsky_frame(core_for_ops.clone(), native_source, state.clone(), move |frame| {
            let (frame_id, loader, is_profile) = match frame {
                Ok(value) => value,
                Err(error) => return fail(&state, &app, error),
            };
            *state.initial_loader.lock().unwrap() = Some(loader);
            if !is_profile {
                write_json(
                    &state.output_dir.join("bluesky-feasibility-results.json"),
                    json!({
                        "status": "INCONCLUSIVE",
                        "site": "Bluesky",
                        "authenticated": false,
                        "anchorDetected": false,
                        "reason": "unauthenticated route was not a public profile page",
                        "frameOrigin": "https://bsky.app",
                        "profileRouteLoaded": false
                    }),
                );
                state.phase.store(4, Ordering::SeqCst);
                app.exit(0);
                return;
            }
            create_isolated_world(core_for_ops.clone(), frame_id, move |context| {
                let context = match context {
                    Ok(value) => value,
                    Err(error) => return fail(&state, &app, error),
                };
                runtime_eval(
                    core_for_ops.clone(),
                    BSKY_CAPTURE.into(),
                    Some(context),
                    move |captured| {
                        let captured = match captured {
                            Ok(value) => value,
                            Err(error) => return fail(&state, &app, error),
                        };
                        let anchor = match validate_bsky_anchor(&captured) {
                            Ok(value) => value,
                            Err(_) => {
                                write_json(
                                    &state.output_dir.join("bluesky-feasibility-results.json"),
                                    json!({
                                        "status": "INCONCLUSIVE",
                                        "site": "Bluesky public official-account profile",
                                        "authenticated": false,
                                        "anchorDetected": false,
                                        "reason": captured["status"],
                                        "documentGenerationChecked": true,
                                        "providerFeedAcceptance": "not tested by public profile route"
                                    }),
                                );
                                state.phase.store(4, Ordering::SeqCst);
                                app.exit(0);
                                return;
                            }
                        };
                        *state.live_anchor.lock().unwrap() = Some(anchor);
                        state.phase.store(2, Ordering::SeqCst);
                        if let Err(error) = unsafe { core_for_ops.Reload() } {
                            return fail(
                                &state,
                                &app,
                                format!("public Bluesky document reload failed: {error}"),
                            );
                        }
                    },
                );
            });
        });
    });
}

fn start_live_restore(core: ICoreWebView2, state: State, app: tauri::AppHandle, native_source: Value) {
    let anchor = match state.live_anchor.lock().unwrap().clone() {
        Some(value) => value,
        None => {
            return fail(
                &state,
                &app,
                "volatile Bluesky anchor missing after document reload".into(),
            );
        }
    };
    let core_for_ops = core.clone();
    enable_cdp_domains(core, move |enabled| {
        if let Err(error) = enabled {
            return fail(&state, &app, error);
        }
        get_bsky_frame(core_for_ops.clone(), native_source, state.clone(), move |frame| {
            let (frame_id, loader, is_profile) = match frame {
                Ok(value) => value,
                Err(error) => return fail(&state, &app, error),
            };
            if !is_profile {
                write_json(
                    &state.output_dir.join("bluesky-feasibility-results.json"),
                    json!({
                        "status": "INCONCLUSIVE",
                        "site": "Bluesky",
                        "authenticated": false,
                        "anchorDetected": true,
                        "sameItemRestoredAfterDocumentReload": false,
                        "reason": "document left public profile route after reload"
                    }),
                );
                state.live_anchor.lock().unwrap().take();
                state.phase.store(4, Ordering::SeqCst);
                app.exit(2);
                return;
            }
            let old_loader = state
                .initial_loader
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_default();
            if old_loader.is_empty() || old_loader == loader {
                return fail(
                    &state,
                    &app,
                    "WebView2 document generation did not change after reload".into(),
                );
            }
            let record_json = serde_json::to_string(&anchor).unwrap_or_else(|_| "null".into());
            let expression = format!(
                r#"(async(record)=>{{
              if(location.origin!=='https://bsky.app'||!location.pathname.startsWith('/profile/'))return {{status:'wrong-origin-or-route'}};
              if(!record||typeof record.id!=='string'||!Number.isFinite(record.viewportRatio)||record.viewportRatio<0||record.viewportRatio>1)return {{status:'invalid-record'}};
              const wanted=new URL(record.id);if(wanted.origin!=='https://bsky.app'||!/^\\/profile\\/[^/]+\\/post\\/[^/?#]+$/.test(wanted.pathname))return {{status:'invalid-record'}};
              let scanned=0,matches=[];const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_ELEMENT);let node;
              while((node=walker.nextNode())&&++scanned<=20000){{if(node.tagName==='A'&&node.href===record.id){{matches.push(node);if(matches.length>1)return {{status:'ambiguous-anchor'}}}}}}
              if(scanned>20000)return {{status:'scan-limit'}};if(matches.length!==1)return {{status:'anchor-not-currently-rendered'}};
              const link=matches[0];let container=document.scrollingElement||document.documentElement;
              for(let p=link.parentElement,steps=0;p&&p!==document.body&&steps<32;p=p.parentElement,steps++){{const s=getComputedStyle(p);if(/(auto|scroll)/.test(s.overflowY)&&p.scrollHeight>p.clientHeight+1){{container=p;break}}}}
              const nested=container!==document.scrollingElement&&container!==document.documentElement&&container!==document.body;
              const viewportTop=nested?container.getBoundingClientRect().top+container.clientTop:0;
              const viewportHeight=nested?container.clientHeight:innerHeight;if(!Number.isFinite(viewportHeight)||viewportHeight<=0)return {{status:'invalid-viewport'}};
              const before=link.getBoundingClientRect().top;container.scrollTop+=before-(viewportTop+record.viewportRatio*viewportHeight);
              await new Promise(requestAnimationFrame);const after=link.getBoundingClientRect().top;
              const ratio=(after-viewportTop)/viewportHeight;
              return {{status:'restored',id:record.id,errorViewportHeights:Number.isFinite(ratio)?Math.abs(ratio-record.viewportRatio):null}};
            }})({record_json})"#
            );
            create_isolated_world(core_for_ops.clone(), frame_id, move |context| {
                let context = match context {
                    Ok(value) => value,
                    Err(error) => return fail(&state, &app, error),
                };
                runtime_eval(core_for_ops, expression, Some(context), move |restored| {
                    let restored = match restored {
                        Ok(value) => value,
                        Err(error) => return fail(&state, &app, error),
                    };
                    let matched =
                        restored["status"] == "restored" && restored["id"] == anchor["id"];
                    let error = restored["errorViewportHeights"].as_f64();
                    let result = json!({
                        "status": if matched { "PASS" } else { "INCONCLUSIVE" },
                        "site": "Bluesky public official-account profile",
                        "authenticated": false,
                        "anchorDetected": true,
                        "sameItemRestoredAfterDocumentReload": matched,
                        "documentGenerationChanged": true,
                        "webViewControllerDestroyed": false,
                        "measuredErrorViewportHeights": error,
                        "postIdentifierPersisted": false,
                        "anchorStorage": "process-memory only; discarded on exit",
                        "feedContext": "public profile timeline; not Following feed",
                        "olderContentContinuity": "not established by this public profile test",
                        "automation": "one bounded capture, one reload, one bounded restore; no auto-load or repeated scrolling"
                    });
                    write_json(
                        &state.output_dir.join("bluesky-feasibility-results.json"),
                        result,
                    );
                    state.live_anchor.lock().unwrap().take();
                    state.phase.store(4, Ordering::SeqCst);
                    app.exit(if matched { 0 } else { 2 });
                });
            });
        });
    });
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
