#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("This runtime probe is Windows-only.");
}

#[cfg(windows)]
mod probe {
    use std::{
        collections::{BTreeMap, HashSet},
        env,
        fs::{self, OpenOptions},
        io::{self, Write},
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, Ordering},
        },
        thread,
        time::{Duration, Instant},
    };

    use tauri::{
        LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize, Rect, Webview,
        WebviewBuilder, WebviewUrl, Window, WindowEvent,
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
            Threading::{
                GetCurrentProcessId, GetProcessTimes, OpenProcess,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    };

    const SHELL_HEIGHT_DIP: f64 = 88.0;
    const WIDTHS_DIP: [f64; 8] = [420.0, 560.0, 380.0, 500.0, 450.0, 600.0, 360.0, 520.0];

    #[derive(Clone, Copy)]
    struct Viewport {
        offset_dip: f64,
        selected: usize,
    }

    struct ProbeState {
        root: PathBuf,
        view_count: usize,
        viewport: Mutex<Viewport>,
        content_views: Mutex<Vec<Webview<tauri::Wry>>>,
        shell: Mutex<Option<Webview<tauri::Wry>>>,
        ready_events: Mutex<Vec<(String, u128)>>,
        interactions: Mutex<Vec<(u128, usize, f64, f64)>>,
        stop_metrics: AtomicBool,
        started: Instant,
    }

    fn parse_args() -> Result<(usize, PathBuf), String> {
        let mut args = env::args_os().skip(1);
        let mut views = 8usize;
        let mut root = None;
        while let Some(arg) = args.next() {
            if arg == "--views" {
                views = args
                    .next()
                    .and_then(|x| x.to_string_lossy().parse().ok())
                    .ok_or_else(|| "--views requires 4 or 8".to_owned())?;
            } else if arg == "--user-data-root" {
                root = args.next().map(PathBuf::from);
            } else {
                return Err(format!("unexpected argument: {}", arg.to_string_lossy()));
            }
        }
        if !matches!(views, 4 | 8) {
            return Err("--views must be exactly 4 or 8".into());
        }
        let root = root.ok_or_else(|| {
            "Pass --user-data-root <disposable-directory>; no default profile is used.".to_owned()
        })?;
        Ok((views, root))
    }

    fn rounded_edges(view_count: usize, scale: f64) -> Vec<i32> {
        let mut edges = Vec::with_capacity(view_count + 1);
        let mut logical = 0.0;
        edges.push(0);
        for width in WIDTHS_DIP.iter().take(view_count) {
            logical += width;
            edges.push((logical * scale).round() as i32);
        }
        edges
    }

    fn workspace_extent(view_count: usize) -> f64 {
        WIDTHS_DIP.iter().take(view_count).sum()
    }

    fn clamped_viewport(view_count: usize, viewport_width: f64, requested: Viewport) -> Viewport {
        let max_offset = (workspace_extent(view_count) - viewport_width).max(0.0);
        let selected = requested.selected.min(view_count.saturating_sub(1));
        Viewport {
            offset_dip: requested.offset_dip.clamp(0.0, max_offset),
            selected,
        }
    }

    fn select_and_reveal(
        view_count: usize,
        viewport_width: f64,
        prior: Viewport,
        selected: usize,
    ) -> Viewport {
        let selected = selected.min(view_count.saturating_sub(1));
        let start: f64 = WIDTHS_DIP.iter().take(selected).sum();
        let end = start + WIDTHS_DIP[selected];
        let mut offset = prior.offset_dip;
        if start < offset {
            offset = start;
        }
        if end > offset + viewport_width {
            offset = end - viewport_width;
        }
        clamped_viewport(
            view_count,
            viewport_width,
            Viewport {
                offset_dip: offset,
                selected,
            },
        )
    }

    fn apply_geometry(
        window: &Window,
        state: &ProbeState,
        requested: Viewport,
    ) -> Result<Viewport, String> {
        let factor = window.scale_factor().map_err(|e| e.to_string())?;
        let physical = window.inner_size().map_err(|e| e.to_string())?;
        let logical_width = physical.width as f64 / factor;
        let vp = clamped_viewport(state.view_count, logical_width, requested);
        let edges = rounded_edges(state.view_count, factor);
        let x_offset = (vp.offset_dip * factor).round() as i32;
        let shell_bottom = (SHELL_HEIGHT_DIP * factor).round() as i32;
        let bottom = physical.height as i32;
        let content_height = (bottom - shell_bottom).max(1);

        if let Some(shell) = state
            .shell
            .lock()
            .map_err(|_| "shell lock poisoned")?
            .as_ref()
        {
            shell
                .set_bounds(Rect {
                    position: PhysicalPosition::new(0, 0).into(),
                    size: PhysicalSize::new(physical.width, shell_bottom.max(1) as u32).into(),
                })
                .map_err(|e| e.to_string())?;
            let js = format!(
                "window.setViewport({}, {}, {}, {})",
                vp.offset_dip,
                vp.selected,
                logical_width,
                workspace_extent(state.view_count)
            );
            let _ = shell.eval(&js);
        }

        let views = state
            .content_views
            .lock()
            .map_err(|_| "view lock poisoned")?;
        for (index, view) in views.iter().enumerate() {
            let left = edges[index] - x_offset;
            let right = edges[index + 1] - x_offset;
            let width = (right - left).max(1) as u32;
            view.set_bounds(Rect {
                position: PhysicalPosition::new(left, shell_bottom).into(),
                size: PhysicalSize::new(width, content_height as u32).into(),
            })
            .map_err(|e| e.to_string())?;
        }
        Ok(vp)
    }

    #[derive(Clone, Copy)]
    enum ViewportAction {
        Select,
        Scroll,
    }

    fn parse_command(value: &str, view_count: usize) -> Option<(Viewport, ViewportAction)> {
        const PREFIX: &str = "https://tauri.localhost/probe-control?";
        let query = value.strip_prefix(PREFIX)?;
        if query.len() > 80 {
            return None;
        }
        let mut offset = None;
        let mut selected = None;
        let mut action = None;
        for pair in query.split('&') {
            let (key, raw) = pair.split_once('=')?;
            match key {
                "offset" if offset.is_none() => {
                    if raw.is_empty() || raw.len() > 16 || !raw.bytes().all(|b| b.is_ascii_digit())
                    {
                        return None;
                    }
                    offset = raw.parse::<u32>().ok().map(|v| v as f64);
                }
                "selected" if selected.is_none() => {
                    if raw.is_empty() || raw.len() > 3 || !raw.bytes().all(|b| b.is_ascii_digit()) {
                        return None;
                    }
                    selected = raw.parse::<u8>().ok().map(usize::from);
                }
                "action" if action.is_none() => {
                    action = Some(match raw {
                        "select" => ViewportAction::Select,
                        "scroll" => ViewportAction::Scroll,
                        _ => return None,
                    });
                }
                _ => return None,
            }
        }
        let request = Viewport {
            offset_dip: offset?,
            selected: selected?,
        };
        if request.selected >= view_count || !request.offset_dip.is_finite() {
            return None;
        }
        Some((request, action?))
    }

    fn filetime_value(value: FILETIME) -> u64 {
        ((value.dwHighDateTime as u64) << 32) | value.dwLowDateTime as u64
    }

    #[derive(Clone)]
    struct ProcessInfo {
        pid: u32,
        parent: u32,
        name: String,
    }

    fn process_snapshot() -> io::Result<Vec<ProcessInfo>> {
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut rows = Vec::new();
        let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) };
        while ok != 0 {
            let name_end = entry
                .szExeFile
                .iter()
                .position(|x| *x == 0)
                .unwrap_or(entry.szExeFile.len());
            rows.push(ProcessInfo {
                pid: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&entry.szExeFile[..name_end]),
            });
            ok = unsafe { Process32NextW(snapshot, &mut entry) };
        }
        unsafe {
            CloseHandle(snapshot);
        }
        Ok(rows)
    }

    fn process_family(root: u32, rows: &[ProcessInfo]) -> Vec<ProcessInfo> {
        let mut ids = HashSet::from([root]);
        loop {
            let before = ids.len();
            for row in rows {
                if ids.contains(&row.parent) {
                    ids.insert(row.pid);
                }
            }
            if ids.len() == before {
                break;
            }
        }
        rows.iter()
            .filter(|r| ids.contains(&r.pid))
            .cloned()
            .collect()
    }

    fn process_metrics(pid: u32) -> Option<(u64, usize, u64, u64)> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
            ..Default::default()
        };
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let memory_ok = unsafe {
            GetProcessMemoryInfo(
                handle,
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
                counters.cb,
            )
        } != 0;
        let times_ok =
            unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
                != 0;
        unsafe {
            CloseHandle(handle);
        }
        if memory_ok && times_ok {
            Some((
                filetime_value(creation),
                counters.PrivateWorkingSetSize,
                filetime_value(kernel),
                filetime_value(user),
            ))
        } else {
            None
        }
    }

    fn start_metrics(state: Arc<ProbeState>) {
        let output = state.root.join("process-family.csv");
        let _ = fs::write(
            &output,
            "sample_id,elapsed_s,pid,creation_filetime,parent_pid,image,private_working_set_bytes,kernel_100ns,user_100ns,attribution\n",
        );
        thread::spawn(move || {
            let root_pid = unsafe { GetCurrentProcessId() };
            let mut prior_cpu = BTreeMap::<(u32, u64), (u64, u64)>::new();
            let mut prior_at = Instant::now();
            let mut sample_id = 0u64;
            let mut csv = OpenOptions::new().append(true).open(&output).ok();
            while !state.stop_metrics.load(Ordering::Relaxed) {
                if let (Ok(rows), Some(file)) = (process_snapshot(), csv.as_mut()) {
                    let family = process_family(root_pid, &rows);
                    let now = Instant::now();
                    let elapsed = now.duration_since(prior_at).as_secs_f64().max(0.001);
                    let elapsed_total = state.started.elapsed().as_secs_f64();
                    let mut cpu_delta = 0u64;
                    for row in &family {
                        if let Some((created, pws, kernel, user)) = process_metrics(row.pid) {
                            let key = (row.pid, created);
                            if let Some((old_k, old_u)) = prior_cpu.get(&key) {
                                cpu_delta +=
                                    kernel.saturating_sub(*old_k) + user.saturating_sub(*old_u);
                            }
                            prior_cpu.insert(key, (kernel, user));
                            let _ = writeln!(
                                file,
                                "{},{:.3},{},{},{},{},{},,,recursive Toolhelp32 PID family; private working set via PROCESS_MEMORY_COUNTERS_EX2",
                                sample_id,
                                elapsed_total,
                                row.pid,
                                created,
                                row.parent,
                                row.name,
                                pws
                            );
                        }
                    }
                    let cores = thread::available_parallelism()
                        .map(usize::from)
                        .unwrap_or(1)
                        .max(1) as f64;
                    let _ = writeln!(
                        file,
                        "{},{:.3},0,0,0,FAMILY_CPU,{},{:.3},,interval mean normalized by logical CPU count",
                        sample_id,
                        elapsed_total,
                        family.len(),
                        (cpu_delta as f64 / 10_000_000.0 / elapsed / cores) * 100.0
                    );
                    let _ = file.flush();
                    sample_id += 1;
                    prior_at = now;
                }
                thread::sleep(Duration::from_secs(5));
            }
        });
    }

    fn write_summary(state: &ProbeState) {
        let ready = state.ready_events.lock().unwrap_or_else(|e| e.into_inner());
        let interactions = state.interactions.lock().unwrap_or_else(|e| e.into_inner());
        let startup = state.started.elapsed().as_millis();
        let mut json = format!(
            "{{\n  \"prototype\": true,\n  \"content_view_count\": {},\n  \"shell_webview_count\": 1,\n  \"configured_columns\": {},\n  \"elapsed_run_ms_at_close\": {},\n  \"page_load_finished_events\": [",
            state.view_count, state.view_count, startup
        );
        for (i, (label, ms)) in ready.iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            json.push_str(&format!(
                "{{\"label\":\"{}\",\"elapsed_ms\":{}}}",
                label, ms
            ));
        }
        json.push_str("],\n  \"horizontal_geometry_updates\": [");
        for (i, (elapsed, selected, offset, latency)) in interactions.iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            json.push_str(&format!("{{\"elapsed_ms\":{},\"selected\":{},\"offset_dip\":{},\"bounds_update_ms\":{:.3}}}", elapsed, selected, offset, latency));
        }
        json.push_str("],\n  \"shutdown_note\":\"normal close requested; process-family cleanup must be observed after exit\"\n}\n");
        let _ = fs::write(state.root.join("summary.json"), json);
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let (view_count, root) = parse_args().map_err(io::Error::other)?;
        fs::create_dir_all(&root)?;
        let profile = root.join("webview2-profile");
        fs::create_dir_all(&profile)?;
        let state = Arc::new(ProbeState {
            root,
            view_count,
            viewport: Mutex::new(Viewport {
                offset_dip: 0.0,
                selected: 0,
            }),
            content_views: Mutex::new(Vec::with_capacity(view_count)),
            shell: Mutex::new(None),
            ready_events: Mutex::new(Vec::new()),
            interactions: Mutex::new(Vec::new()),
            stop_metrics: AtomicBool::new(false),
            started: Instant::now(),
        });
        let state_for_setup = state.clone();
        tauri::Builder::default()
            .setup(move |app| {
                let window = tauri::WindowBuilder::new(app, "f4-2a-probe")
                    .title(format!(
                        "F4.2A Horizontal Workspace Prototype — {} views",
                        view_count
                    ))
                    .inner_size(1280.0, 820.0)
                    .build()?;
                let view_started = Instant::now();
                for index in 0..view_count {
                    let page_start = state_for_setup.started;
                    let ready_state = state_for_setup.clone();
                    let builder = WebviewBuilder::new(
                        format!("fixture-{}", index + 1),
                        WebviewUrl::App("column_fixture.html".into()),
                    )
                    .use_https_scheme(true)
                    .data_directory(profile.clone())
                    .devtools(false)
                    .initialization_script(format!("window.PROBE_COLUMN_ID = {};", index + 1))
                    .on_page_load(move |_, payload| {
                        if payload.event() == tauri::webview::PageLoadEvent::Finished {
                            if let Ok(mut rows) = ready_state.ready_events.lock() {
                                let label = format!("fixture-{}", index + 1);
                                if !rows.iter().any(|(existing, _)| existing == &label) {
                                    rows.push((label, page_start.elapsed().as_millis()));
                                }
                            }
                        }
                    });
                    let width = WIDTHS_DIP[index];
                    let view = window.add_child(
                        builder,
                        LogicalPosition::new(0.0, SHELL_HEIGHT_DIP),
                        LogicalSize::new(width, 600.0),
                    )?;
                    state_for_setup
                        .content_views
                        .lock()
                        .map_err(|_| io::Error::other("view lock poisoned"))?
                        .push(view);
                }

                let command_state = state_for_setup.clone();
                let command_window = window.clone();
                let shell = WebviewBuilder::new(
                    "workspace-shell",
                    WebviewUrl::App("workspace_shell.html".into()),
                )
                .use_https_scheme(true)
                .data_directory(profile)
                .devtools(false)
                .initialization_script(format!("window.PROBE_VIEW_COUNT = {};", view_count))
                .on_navigation(move |url| {
                    // Permit only the one bundled initial shell document. Every other
                    // navigation must be the narrow, validated geometry command route.
                    if url.as_str() == "https://tauri.localhost/workspace_shell.html" {
                        return true;
                    }
                    let Some((request, action)) =
                        parse_command(url.as_str(), command_state.view_count)
                    else {
                        return false;
                    };
                    let state = command_state.clone();
                    let queued_window = command_window.clone();
                    let started = Instant::now();
                    let _ = command_window.run_on_main_thread(move || {
                        let width = queued_window
                            .inner_size()
                            .map(|s| s.width as f64 / queued_window.scale_factor().unwrap_or(1.0))
                            .unwrap_or(0.0);
                        let next = match action {
                            ViewportAction::Select => select_and_reveal(
                                state.view_count,
                                width,
                                request,
                                request.selected,
                            ),
                            ViewportAction::Scroll => {
                                clamped_viewport(state.view_count, width, request)
                            }
                        };
                        if let Ok(mut vp) = state.viewport.lock() {
                            *vp = next;
                        }
                        if let Ok(actual) = apply_geometry(&queued_window, &state, next) {
                            if let Ok(mut rows) = state.interactions.lock() {
                                rows.push((
                                    state.started.elapsed().as_millis(),
                                    actual.selected,
                                    actual.offset_dip,
                                    started.elapsed().as_secs_f64() * 1000.0,
                                ));
                            }
                            if let Some(view) = state
                                .content_views
                                .lock()
                                .ok()
                                .and_then(|views| views.get(actual.selected).cloned())
                            {
                                let _ = view.set_focus();
                            }
                        }
                    });
                    false
                })
                .on_page_load({
                    let ready_state = state_for_setup.clone();
                    move |_, payload| {
                        if payload.event() == tauri::webview::PageLoadEvent::Finished {
                            if let Ok(mut rows) = ready_state.ready_events.lock() {
                                rows.push((
                                    "workspace-shell".into(),
                                    ready_state.started.elapsed().as_millis(),
                                ));
                            }
                        }
                    }
                });
                let shell = window.add_child(
                    shell,
                    LogicalPosition::new(0.0, 0.0),
                    LogicalSize::new(1280.0, SHELL_HEIGHT_DIP),
                )?;
                *state_for_setup
                    .shell
                    .lock()
                    .map_err(|_| io::Error::other("shell lock poisoned"))? = Some(shell);
                let _ = apply_geometry(
                    &window,
                    &state_for_setup,
                    Viewport {
                        offset_dip: 0.0,
                        selected: 0,
                    },
                );

                let resize_state = state_for_setup.clone();
                let resize_window = window.clone();
                window.on_window_event(move |event| match event {
                    WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                        let state = resize_state.clone();
                        let window = resize_window.clone();
                        let _ = resize_window.run_on_main_thread(move || {
                            let vp = state.viewport.lock().map(|v| *v).unwrap_or(Viewport {
                                offset_dip: 0.0,
                                selected: 0,
                            });
                            let width = window
                                .inner_size()
                                .map(|s| s.width as f64 / window.scale_factor().unwrap_or(1.0))
                                .unwrap_or(0.0);
                            let vp = select_and_reveal(state.view_count, width, vp, vp.selected);
                            if let Ok(mut stored) = state.viewport.lock() {
                                *stored = vp;
                            }
                            let _ = apply_geometry(&window, &state, vp);
                        });
                    }
                    WindowEvent::CloseRequested { .. } => {
                        resize_state.stop_metrics.store(true, Ordering::Relaxed);
                        write_summary(&resize_state);
                    }
                    _ => {}
                });
                eprintln!(
                    "F4.2A created {view_count} local fixture views in {:.1} ms",
                    view_started.elapsed().as_secs_f64() * 1000.0
                );
                start_metrics(state_for_setup.clone());
                Ok(())
            })
            .build(tauri::generate_context!())?
            .run(|_, _| {});
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::{
            Viewport, ViewportAction, clamped_viewport, parse_command, rounded_edges,
            select_and_reveal,
        };

        #[test]
        fn shared_edges_partition_each_adjacent_column_without_gaps() {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                let edges = rounded_edges(8, scale);
                assert_eq!(edges.len(), 9);
                assert!(edges.windows(2).all(|pair| pair[1] > pair[0]));
            }
        }

        #[test]
        fn offset_is_clamped_and_selection_reveals_last_column() {
            let clamped = clamped_viewport(
                8,
                1000.0,
                Viewport {
                    offset_dip: 9999.0,
                    selected: 7,
                },
            );
            assert!(clamped.offset_dip <= 2790.0);
            let revealed = select_and_reveal(
                8,
                1000.0,
                Viewport {
                    offset_dip: 0.0,
                    selected: 0,
                },
                7,
            );
            assert!(revealed.offset_dip > 0.0);
            assert_eq!(revealed.selected, 7);
        }

        #[test]
        fn route_action_is_explicit_and_rejects_ambiguous_queries() {
            let (scroll, action) = parse_command(
                "https://tauri.localhost/probe-control?offset=1330&selected=7&action=scroll",
                8,
            )
            .unwrap();
            assert_eq!(scroll.offset_dip, 1330.0);
            assert_eq!(scroll.selected, 7);
            assert!(matches!(action, ViewportAction::Scroll));

            let (select, action) = parse_command(
                "https://tauri.localhost/probe-control?offset=1330&selected=7&action=select",
                8,
            )
            .unwrap();
            assert_eq!(select.offset_dip, 1330.0);
            assert_eq!(select.selected, 7);
            assert!(matches!(action, ViewportAction::Select));

            assert!(
                parse_command(
                    "https://tauri.localhost/probe-control?offset=1330&selected=7",
                    8
                )
                .is_none()
            );
            assert!(parse_command(
                "https://tauri.localhost/probe-control?offset=1330&selected=7&action=scroll&extra=1",
                8
            )
            .is_none());
        }
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = probe::run() {
        eprintln!("F4.2A prototype failed: {error}");
        std::process::exit(1);
    }
}
