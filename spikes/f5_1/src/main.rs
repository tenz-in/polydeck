#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(not(windows))]
fn main() {
    eprintln!("The F5.1 request-interception runtime spike is Windows-only.");
}

#[cfg(windows)]
mod windows_spike {
    use std::{
        collections::BTreeMap,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, AtomicU64, Ordering},
        },
        thread,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    use adblock::{
        Engine,
        lists::{FilterSet, ParseOptions},
        request::Request,
    };
    use tauri::{
        LogicalPosition, LogicalSize, WebviewUrl,
        webview::{Webview, WebviewBuilder},
        window::WindowBuilder,
    };
    use url::Url;
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, ICoreWebView2, ICoreWebView2_2,
        },
        WebResourceRequestedEventHandler,
    };
    use windows::core::{HSTRING, Interface, PCWSTR, w};

    const WINDOW_WIDTH: f64 = 1440.0;
    const WINDOW_HEIGHT: f64 = 900.0;
    #[cfg(test)]
    const TEST_PORT: u16 = 49301;

    #[derive(Default)]
    struct Metrics {
        allowed: AtomicU64,
        blocked: AtomicU64,
        exceptions: AtomicU64,
        matching_ns: AtomicU64,
        max_matching_ns: AtomicU64,
    }

    #[derive(Clone, Copy)]
    struct SurfacePolicy {
        enabled: bool,
        local_site_exception: bool,
    }

    struct FixtureServer {
        stop: Arc<AtomicBool>,
        request_counts: Arc<Mutex<BTreeMap<String, u64>>>,
        join: Option<thread::JoinHandle<()>>,
        origin: String,
    }

    impl FixtureServer {
        fn start(run_id: String) -> Result<Self, Box<dyn std::error::Error>> {
            let listener = TcpListener::bind(("127.0.0.1", 0))?;
            listener.set_nonblocking(true)?;
            let address = listener.local_addr()?;
            let origin = format!("http://127.0.0.1:{}", address.port());
            let stop = Arc::new(AtomicBool::new(false));
            let request_counts = Arc::new(Mutex::new(BTreeMap::new()));
            let stop_thread = stop.clone();
            let counts_thread = request_counts.clone();
            let run_id_thread = run_id.clone();
            let join = thread::Builder::new()
                .name("f5-1-loopback-fixture".into())
                .spawn(move || {
                    while !stop_thread.load(Ordering::Relaxed) {
                        match listener.accept() {
                            Ok((stream, _)) => {
                                serve_fixture(stream, &counts_thread, &run_id_thread)
                            }
                            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                                thread::sleep(Duration::from_millis(10));
                            }
                            Err(_) => break,
                        }
                    }
                })?;
            Ok(Self {
                stop,
                request_counts,
                join: Some(join),
                origin,
            })
        }

        fn stop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    impl Drop for FixtureServer {
        fn drop(&mut self) {
            self.stop();
        }
    }

    fn serve_fixture(mut stream: TcpStream, counts: &Mutex<BTreeMap<String, u64>>, run_id: &str) {
        let mut bytes = [0u8; 8192];
        let Ok(count) = stream.read(&mut bytes) else {
            return;
        };
        let head = String::from_utf8_lossy(&bytes[..count]);
        let target = head
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .unwrap_or("/");
        let path = target.split('?').next().unwrap_or("/");
        if let Ok(mut counts) = counts.lock() {
            let view = path.split('/').nth(2).unwrap_or("other");
            *counts
                .entry(format!("{}:{}", view, category(path)))
                .or_default() += 1;
        }
        let (status, content_type, body) = if let Some(case_name) = fixture_case(path) {
            let body = fixture_html(case_name, run_id).into_bytes();
            ("200 OK", "text/html; charset=utf-8", body)
        } else if path.ends_with("/assets/site.css") {
            ("200 OK", "text/css", b"body{font:16px Segoe UI,sans-serif;background:#f5f8fc;color:#182336;margin:20px}img{width:80px;height:60px;border:1px solid #789;object-fit:contain}.card{display:inline-block;margin:8px;padding:8px;border:1px solid #cad5e4}".to_vec())
        } else if path.ends_with("/assets/allowed.png")
            || path.ends_with("/ads/ad.png")
            || path.ends_with("/track/pixel.png")
        {
            ("200 OK", "image/png", transparent_png().to_vec())
        } else {
            (
                "404 Not Found",
                "text/plain",
                b"fixture resource not found".to_vec(),
            )
        };
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.write_all(&body);
        let _ = stream.flush();
    }

    fn fixture_case(path: &str) -> Option<&str> {
        let parts = path.split('/').collect::<Vec<_>>();
        if parts.len() == 4 && parts[1] == "f5" && parts[3].is_empty() {
            Some(parts[2])
        } else {
            None
        }
    }

    #[cfg(test)]
    #[test]
    fn fixture_routing_does_not_eagerly_index_non_document_paths() {
        assert_eq!(fixture_case("/f5/blocking/"), Some("blocking"));
        assert_eq!(fixture_case("/f5/disabled/assets/site.css"), None);
        assert_eq!(fixture_case("/"), None);
    }

    fn category(path: &str) -> &'static str {
        if path.contains("/ads/") {
            "synthetic-ad"
        } else if path.contains("/track/") {
            "synthetic-tracker"
        } else if path.ends_with("/assets/allowed.png") {
            "legitimate-image"
        } else if path.ends_with("/assets/site.css") {
            "legitimate-style"
        } else if path.starts_with("/f5/") {
            "synthetic-document"
        } else {
            "other-fixture-request"
        }
    }

    fn fixture_html(case_name: &str, run_id: &str) -> String {
        format!(
            "<!doctype html><html><head><meta charset=utf-8><title>F5.1 synthetic {case_name}</title><link rel=stylesheet href=/f5/{case_name}/assets/site.css?run={run_id}></head><body><h1>F5.1 synthetic request test</h1><p>Policy: <b>{case_name}</b>. All requests are loopback-only; no live sites or user profiles are used.</p><div id=result>Loading fixture resources…</div><div class=card>Advertising fixture<br><img id=ad src=/f5/{case_name}/ads/ad.png?run={run_id}></div><div class=card>Tracker fixture<br><img id=tracker src=/f5/{case_name}/track/pixel.png?run={run_id}></div><div class=card>Allowed site image<br><img id=legit src=/f5/{case_name}/assets/allowed.png?run={run_id}></div><script>const done=Promise.all(['ad','tracker','legit'].map(id=>new Promise(resolve=>{{const i=document.getElementById(id);i.onload=()=>resolve([id,!!i.naturalWidth]);i.onerror=()=>resolve([id,false]);setTimeout(()=>resolve([id,!!i.naturalWidth]),2500)}})));done.then(rows=>{{document.getElementById('result').textContent=rows.map(([n,ok])=>n+': '+(ok?'loaded':'blocked')).join(' | ')}});</script><p>Actions are local fixture rendering only. No account or remote site actions are possible.</p></body></html>"
        )
    }

    fn transparent_png() -> &'static [u8] {
        // A 1x1 transparent PNG used only by the local fixture server.
        &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 8, 215, 99, 96, 0, 2, 0,
            0, 5, 0, 1, 167, 24, 56, 124, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ]
    }

    fn build_engine(_fixture_port: u16) -> Arc<Engine> {
        let filter_text = "||127.0.0.1^*/f5/blocking/ads/ad.png$image\n||127.0.0.1^*/f5/blocking/track/pixel.png$image\n";
        let mut filter_set = FilterSet::new(false);
        filter_set.add_filter_list(filter_text.to_owned(), ParseOptions::default());
        Arc::new(Engine::new_with_filter_set(filter_set))
    }

    fn context_name(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
        match context {
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
            _ => "other",
        }
    }

    fn source_host(source: &str) -> Option<String> {
        Url::parse(source)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
    }

    fn request_should_block(
        engine: &Engine,
        policy: SurfacePolicy,
        uri: &str,
        source: &str,
        context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
        method: &str,
    ) -> (bool, bool) {
        let exception =
            policy.local_site_exception && source_host(source).as_deref() == Some("127.0.0.1");
        if !policy.enabled || exception {
            return (false, exception);
        }
        let blocked = Request::new(uri, source, context_name(context), method)
            .is_ok_and(|request| engine.check_network_request(&request).should_block());
        (blocked, false)
    }

    fn install_filter(
        view: &Webview,
        engine: Arc<Engine>,
        metrics: Arc<Metrics>,
        policy: SurfacePolicy,
        fixture_port: u16,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let registration_error = Arc::new(Mutex::new(None::<String>));
        let error_sink = registration_error.clone();
        view.with_webview(move |platform| unsafe {
            let controller = platform.controller();
            let core: ICoreWebView2 = match controller.CoreWebView2() {
                Ok(core) => core,
                Err(error) => {
                    *error_sink.lock().unwrap() = Some(format!("controller:{:#x}", error.code().0));
                    return;
                }
            };
            let core_for_handler = core.clone();
            let environment = match core
                .cast::<ICoreWebView2_2>()
                .and_then(|core2| core2.Environment())
            {
                Ok(environment) => environment,
                Err(error) => {
                    *error_sink.lock().unwrap() =
                        Some(format!("environment:{:#x}", error.code().0));
                    return;
                }
            };
            // The fixture binds an ephemeral TCP port. Include that port in the
            // WebView2 wildcard; omitting it would register successfully while
            // matching none of the actual loopback requests.
            let filter = HSTRING::from(format!("http://127.0.0.1:{fixture_port}/*"));
            if core
                .AddWebResourceRequestedFilter(
                    PCWSTR(filter.as_ptr()),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                )
                .is_err()
            {
                *error_sink.lock().unwrap() = Some("web-resource-filter-registration".into());
                return;
            }
            let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let request = args.Request()?;
                let mut raw_uri = Default::default();
                let mut raw_method = Default::default();
                request.Uri(&mut raw_uri)?;
                request.Method(&mut raw_method)?;
                let uri = webview2_com::take_pwstr(raw_uri);
                let method = webview2_com::take_pwstr(raw_method);
                let mut raw_source = Default::default();
                core_for_handler.Source(&mut raw_source)?;
                let source = webview2_com::take_pwstr(raw_source);
                let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                args.ResourceContext(&mut context)?;
                let started = Instant::now();
                let (blocked, exception) =
                    request_should_block(&engine, policy, &uri, &source, context, &method);
                let elapsed = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                metrics.matching_ns.fetch_add(elapsed, Ordering::Relaxed);
                metrics
                    .max_matching_ns
                    .fetch_max(elapsed, Ordering::Relaxed);
                if exception {
                    metrics.exceptions.fetch_add(1, Ordering::Relaxed);
                }
                if blocked {
                    metrics.blocked.fetch_add(1, Ordering::Relaxed);
                    let response = environment.CreateWebResourceResponse(
                        None,
                        204,
                        w!("No Content"),
                        w!("Content-Length: 0\r\nCache-Control: no-store"),
                    )?;
                    args.SetResponse(&response)?;
                } else {
                    metrics.allowed.fetch_add(1, Ordering::Relaxed);
                }
                Ok(())
            }));
            let mut token = 0i64;
            if core.add_WebResourceRequested(&handler, &mut token).is_err() {
                *error_sink.lock().unwrap() = Some("web-resource-event-registration".into());
            }
        })
        .map_err(|error| format!("with-webview:{error}"))?;
        if let Some(error) = registration_error
            .lock()
            .map_err(|_| "request-hook registration state poisoned")?
            .take()
        {
            return Err(
                std::io::Error::other(format!("WebView2 request hook failed: {error}")).into(),
            );
        }
        eprintln!(
            "view_filter_installed=true; fixture_host_loopback=true; filter_port_match=true; installed_before_navigation=true"
        );
        Ok(())
    }

    fn write_results(
        metrics: &Metrics,
        counts: &BTreeMap<String, u64>,
        shared_engine: bool,
        runtime_seconds: f64,
    ) -> std::io::Result<()> {
        let counts_json = counts
            .iter()
            .map(|(name, count)| format!("\"{name}\":{count}"))
            .collect::<Vec<_>>()
            .join(",");
        let result = format!(
            "{{\"webviews\":3,\"shared_engine\":{shared_engine},\"requests_allowed\":{},\"requests_blocked\":{},\"site_exception_hits\":{},\"matcher_total_ns\":{},\"matcher_max_ns\":{},\"fixture_server_counts\":{{{counts_json}}},\"runtime_seconds\":{runtime_seconds:.3},\"normal_close_observed\":true,\"remote_network_used\":false}}",
            metrics.allowed.load(Ordering::Relaxed),
            metrics.blocked.load(Ordering::Relaxed),
            metrics.exceptions.load(Ordering::Relaxed),
            metrics.matching_ns.load(Ordering::Relaxed),
            metrics.max_matching_ns.load(Ordering::Relaxed),
        );
        let results_path = std::env::current_dir()?.join("target/f5_1/f5_1_runtime_results.json");
        if let Some(parent) = results_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(results_path, result)
    }

    fn safe_navigation(url: &Url, expected_port: u16) -> bool {
        url.as_str() == "about:blank"
            || (url.scheme() == "http"
                && url.host_str() == Some("127.0.0.1")
                && url.port() == Some(expected_port)
                && url.username().is_empty()
                && url.password().is_none()
                && url.path().starts_with("/f5/"))
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let run_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_nanos()
            .to_string();
        let mut server = FixtureServer::start(run_id.clone())?;
        let app_started = Instant::now();
        let origin = server.origin.clone();
        let port = Url::parse(&origin)?.port().ok_or("loopback port missing")?;
        let engine = build_engine(port);
        let metrics = Arc::new(Metrics::default());
        let engine_shared = engine.clone();
        let shared_engine_across_views = Arc::ptr_eq(&engine, &engine_shared);
        let metrics_shared = metrics.clone();
        let metrics_on_close = metrics.clone();
        let request_counts_on_close = server.request_counts.clone();
        let shared_engine_on_close = shared_engine_across_views;
        let started_on_close = app_started;
        let policies = [
            (
                "blocking",
                SurfacePolicy {
                    enabled: true,
                    local_site_exception: false,
                },
            ),
            (
                "disabled",
                SurfacePolicy {
                    enabled: false,
                    local_site_exception: false,
                },
            ),
            (
                "exception",
                SurfacePolicy {
                    enabled: true,
                    local_site_exception: true,
                },
            ),
        ];

        tauri::Builder::default()
            .on_window_event(move |_, event| {
                if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                    let counts = request_counts_on_close
                        .lock()
                        .map(|value| value.clone())
                        .unwrap_or_default();
                    let _ = write_results(
                        &metrics_on_close,
                        &counts,
                        shared_engine_on_close,
                        started_on_close.elapsed().as_secs_f64(),
                    );
                }
            })
            .setup(move |app| {
                let window = WindowBuilder::new(app, "f5-1-request-filter")
                    .title("F5.1 — Synthetic WebView2 request-filter spike")
                    .inner_size(WINDOW_WIDTH, WINDOW_HEIGHT)
                    .center()
                    .build()?;
                let width = WINDOW_WIDTH / policies.len() as f64;
                for (index, (case_name, policy)) in policies.into_iter().enumerate() {
                    let url = Url::parse(&format!("{origin}/f5/{case_name}/?run={run_id}"))?;
                    let port_for_nav = port;
                    // Start at a non-network document, register the interception filter and
                    // callback, then navigate. This makes hook installation precede every
                    // controlled fixture request instead of racing the initial page load.
                    let blank = Url::parse("about:blank")?;
                    let builder = WebviewBuilder::new(
                        format!("f5-1-{case_name}"),
                        WebviewUrl::External(blank),
                    )
                    .devtools(false)
                    .on_navigation(move |target| safe_navigation(target, port_for_nav));
                    let child = window.add_child(
                        builder,
                        LogicalPosition::new(index as f64 * width, 0.0),
                        LogicalSize::new(width, WINDOW_HEIGHT),
                    )?;
                    install_filter(
                        &child,
                        engine_shared.clone(),
                        metrics_shared.clone(),
                        policy,
                        port,
                    )
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                    child.navigate(url)?;
                }
                Ok(())
            })
            .run(tauri::generate_context!())?;

        server.stop();
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn adblock_engine_blocks_only_the_two_synthetic_network_rules() {
            let engine = build_engine(TEST_PORT);
            let source = "http://127.0.0.1:49301/f5/blocking/";
            let image = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE;
            let blocking = SurfacePolicy {
                enabled: true,
                local_site_exception: false,
            };
            assert_eq!(
                request_should_block(
                    &engine,
                    blocking,
                    "http://127.0.0.1:49301/f5/blocking/ads/ad.png",
                    source,
                    image,
                    "GET"
                ),
                (true, false)
            );
            assert_eq!(
                request_should_block(
                    &engine,
                    blocking,
                    "http://127.0.0.1:49301/f5/blocking/track/pixel.png",
                    source,
                    image,
                    "GET"
                ),
                (true, false)
            );
            assert_eq!(
                request_should_block(
                    &engine,
                    blocking,
                    "http://127.0.0.1:49301/f5/blocking/assets/allowed.png",
                    source,
                    image,
                    "GET"
                ),
                (false, false)
            );
            assert_eq!(
                request_should_block(
                    &engine,
                    blocking,
                    "http://127.0.0.1:49301/f5/blocking/ads/ad.png",
                    "http://127.0.0.1:49301/f5/blocking/",
                    image,
                    "GET"
                ),
                (true, false),
                "the matcher must handle an ephemeral loopback port"
            );
            assert_eq!(
                request_should_block(
                    &engine,
                    blocking,
                    "http://127.0.0.1:49301/f5/blocking/ads/ad.png?run=42",
                    source,
                    image,
                    "GET"
                ),
                (true, false),
                "the matcher must ignore a synthetic cache-busting query"
            );
        }

        #[test]
        fn disabling_filter_and_local_site_exception_allow_requests() {
            let engine = build_engine(TEST_PORT);
            let source = "http://127.0.0.1/f5/blocking/";
            let target = "http://127.0.0.1/f5/blocking/ads/ad.png";
            let image = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE;
            assert_eq!(
                request_should_block(
                    &engine,
                    SurfacePolicy {
                        enabled: false,
                        local_site_exception: false
                    },
                    target,
                    source,
                    image,
                    "GET"
                ),
                (false, false)
            );
            assert_eq!(
                request_should_block(
                    &engine,
                    SurfacePolicy {
                        enabled: true,
                        local_site_exception: true
                    },
                    target,
                    source,
                    image,
                    "GET"
                ),
                (false, true)
            );
        }
    }
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    windows_spike::run()
}
