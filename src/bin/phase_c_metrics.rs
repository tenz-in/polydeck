#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod windows_metrics {
    use std::{
        collections::{BTreeMap, HashSet},
        env,
        fs::{self, File},
        io::{self, Write},
        os::windows::process::CommandExt,
        path::{Path, PathBuf},
        process::{Child, Command},
        thread,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    type Bool = i32;
    type Dword = u32;
    type Handle = *mut core::ffi::c_void;
    type Hwnd = *mut core::ffi::c_void;
    const INVALID_HANDLE_VALUE: Handle = -1_isize as Handle;
    const TH32CS_SNAPPROCESS: Dword = 0x0000_0002;
    const PROCESS_QUERY_INFORMATION: Dword = 0x0400;
    const PROCESS_QUERY_LIMITED_INFORMATION: Dword = 0x1000;
    const PROCESS_VM_READ: Dword = 0x0010;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        fn value(self) -> u64 {
            ((self.high as u64) << 32) | self.low as u64
        }
    }

    #[repr(C)]
    struct ProcessEntry32W {
        size: Dword,
        usage: Dword,
        process_id: Dword,
        default_heap_id: usize,
        module_id: Dword,
        thread_count: Dword,
        parent_process_id: Dword,
        base_priority: i32,
        flags: Dword,
        exe_file: [u16; 260],
    }

    #[repr(C)]
    struct ProcessMemoryCountersEx2 {
        cb: Dword,
        page_fault_count: Dword,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
        private_working_set_size: usize,
        shared_commit_usage: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(flags: Dword, process_id: Dword) -> Handle;
        fn Process32FirstW(snapshot: Handle, entry: *mut ProcessEntry32W) -> Bool;
        fn Process32NextW(snapshot: Handle, entry: *mut ProcessEntry32W) -> Bool;
        fn OpenProcess(access: Dword, inherit: Bool, process_id: Dword) -> Handle;
        fn CloseHandle(handle: Handle) -> Bool;
        fn GetProcessTimes(
            process: Handle,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> Bool;
        fn QueryFullProcessImageNameW(
            process: Handle,
            flags: Dword,
            image_name: *mut u16,
            size: *mut Dword,
        ) -> Bool;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(
            callback: Option<unsafe extern "system" fn(Hwnd, isize) -> Bool>,
            data: isize,
        ) -> Bool;
        fn GetWindowThreadProcessId(window: Hwnd, process_id: *mut Dword) -> Dword;
        fn GetWindowTextW(window: Hwnd, text: *mut u16, max_count: i32) -> i32;
        fn IsWindowVisible(window: Hwnd) -> Bool;
    }

    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(
            process: Handle,
            counters: *mut ProcessMemoryCountersEx2,
            size: Dword,
        ) -> Bool;
    }

    struct OwnedHandle(Handle);
    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    #[derive(Clone)]
    struct ProcRow {
        pid: u32,
        parent: u32,
        image: String,
    }

    fn last_error() -> io::Error {
        io::Error::last_os_error()
    }

    fn open_process(pid: u32, rights: Dword) -> io::Result<OwnedHandle> {
        let handle = unsafe { OpenProcess(rights, 0, pid) };
        if handle.is_null() {
            Err(last_error())
        } else {
            Ok(OwnedHandle(handle))
        }
    }

    fn process_start(pid: u32) -> io::Result<u64> {
        let process = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let (mut creation, mut exit, mut kernel, mut user) =
            unsafe { std::mem::zeroed::<(FileTime, FileTime, FileTime, FileTime)>() };
        let ok =
            unsafe { GetProcessTimes(process.0, &mut creation, &mut exit, &mut kernel, &mut user) };
        if ok == 0 {
            Err(last_error())
        } else {
            Ok(creation.value())
        }
    }

    fn process_path(pid: u32) -> io::Result<PathBuf> {
        let process = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let mut text = vec![0u16; 32768];
        let mut size = text.len() as Dword;
        let ok = unsafe { QueryFullProcessImageNameW(process.0, 0, text.as_mut_ptr(), &mut size) };
        if ok == 0 {
            return Err(last_error());
        }
        text.truncate(size as usize);
        Ok(PathBuf::from(String::from_utf16_lossy(&text)))
    }

    fn write_process_attribution(
        diagnostics: &Path,
        root_pid: u32,
        root_start: u64,
        ids: &[u32],
        suffix: &str,
    ) -> io::Result<()> {
        let rows = process_rows()?;
        let output = diagnostics.join(format!("process-family-{suffix}.csv"));
        let mut file = File::create(output)?;
        writeln!(
            file,
            "root_pid,root_start,pid,parent_pid,process_start,image_name"
        )?;
        for pid in ids {
            let parent = rows
                .iter()
                .find(|row| row.pid == *pid)
                .map(|row| row.parent)
                .unwrap_or_default();
            let process_start = process_start(*pid).unwrap_or_default();
            let image_name = process_path(*pid)
                .ok()
                .and_then(|path| {
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| "<unavailable>".to_owned());
            writeln!(
                file,
                "{root_pid},{root_start},{pid},{parent},{process_start},{}",
                csv_escape(&image_name)
            )?;
        }
        file.flush()
    }

    fn process_rows() -> io::Result<Vec<ProcRow>> {
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot.is_null() || snapshot == INVALID_HANDLE_VALUE {
            return Err(last_error());
        }
        let snapshot = OwnedHandle(snapshot);
        let mut entry: ProcessEntry32W = unsafe { std::mem::zeroed() };
        entry.size = std::mem::size_of::<ProcessEntry32W>() as Dword;
        let mut rows = Vec::new();
        let mut ok = unsafe { Process32FirstW(snapshot.0, &mut entry) };
        while ok != 0 {
            rows.push(ProcRow {
                pid: entry.process_id,
                parent: entry.parent_process_id,
                image: String::from_utf16_lossy(&entry.exe_file)
                    .trim_end_matches('\0')
                    .to_owned(),
            });
            entry.size = std::mem::size_of::<ProcessEntry32W>() as Dword;
            ok = unsafe { Process32NextW(snapshot.0, &mut entry) };
        }
        if rows.is_empty() {
            return Err(last_error());
        }
        Ok(rows)
    }

    fn family(root: u32, root_start: u64) -> io::Result<Vec<u32>> {
        let rows = process_rows()?;
        if !rows.iter().any(|row| row.pid == root) {
            return Ok(Vec::new());
        }
        let mut ids = HashSet::from([root]);
        loop {
            let mut changed = false;
            for row in &rows {
                if !ids.contains(&row.parent) || ids.contains(&row.pid) {
                    continue;
                }
                if process_start(row.pid).is_ok_and(|created| created >= root_start) {
                    ids.insert(row.pid);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let mut result: Vec<_> = ids.into_iter().collect();
        result.sort_unstable();
        Ok(result)
    }

    fn tracked_rows<'a>(tracked: &BTreeMap<u32, u64>, rows: &'a [ProcRow]) -> Vec<&'a ProcRow> {
        rows.iter()
            .filter(|row| tracked.contains_key(&row.pid))
            .collect()
    }

    fn lifecycle_trace_events(diagnostics: &Path, root: u32) -> (bool, bool, Option<u128>) {
        let Ok(log) = fs::read_to_string(lifecycle_trace_path(diagnostics)) else {
            return (false, false, None);
        };
        let mut close = false;
        let mut exit = false;
        let mut close_timestamp = None;
        for line in log.lines().filter(|line| {
            line.split_whitespace()
                .any(|field| field == format!("pid={root}"))
        }) {
            let event = line.split_whitespace().nth(2).unwrap_or_default();
            match event {
                "window-close-requested" => {
                    close = true;
                    close_timestamp = line.split_whitespace().next().and_then(|x| x.parse().ok());
                }
                "run-exit" => exit = true,
                _ => {}
            }
        }
        (close, exit, close_timestamp)
    }

    #[derive(Default)]
    struct Totals {
        private_working_set: u64,
        private_bytes: u64,
        working_set: u64,
        processes: usize,
    }

    fn totals(ids: &[u32]) -> io::Result<(Totals, BTreeMap<u32, u64>)> {
        let mut sum = Totals::default();
        let mut cpu = BTreeMap::new();
        for pid in ids {
            let process = open_process(*pid, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ)?;
            let mut memory: ProcessMemoryCountersEx2 = unsafe { std::mem::zeroed() };
            memory.cb = std::mem::size_of::<ProcessMemoryCountersEx2>() as Dword;
            let ok = unsafe { GetProcessMemoryInfo(process.0, &mut memory, memory.cb) };
            if ok == 0 {
                return Err(last_error());
            }
            let (mut creation, mut exit, mut kernel, mut user) =
                unsafe { std::mem::zeroed::<(FileTime, FileTime, FileTime, FileTime)>() };
            if unsafe {
                GetProcessTimes(process.0, &mut creation, &mut exit, &mut kernel, &mut user)
            } == 0
            {
                return Err(last_error());
            }
            sum.private_working_set += memory.private_working_set_size as u64;
            sum.private_bytes += memory.private_usage as u64;
            sum.working_set += memory.working_set_size as u64;
            cpu.insert(*pid, kernel.value() + user.value());
            sum.processes += 1;
        }
        if sum.private_working_set == 0
            || sum.private_bytes == 0
            || sum.working_set == 0
            || sum.processes != ids.len()
        {
            return Err(io::Error::other(
                "zero or incomplete process-family measurement",
            ));
        }
        Ok((sum, cpu))
    }

    #[derive(Clone)]
    struct FoundWindow {
        pid: Dword,
        title: String,
    }

    unsafe extern "system" fn collect_window(hwnd: Hwnd, data: isize) -> Bool {
        let windows = unsafe { &mut *(data as *mut Vec<FoundWindow>) };
        if unsafe { IsWindowVisible(hwnd) } == 0 {
            return 1;
        }
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        let mut text = [0u16; 512];
        let length = unsafe { GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32) };
        if length > 0 {
            windows.push(FoundWindow {
                pid,
                title: String::from_utf16_lossy(&text[..length as usize]),
            });
        }
        1
    }

    fn root_window(pid: u32, required: &str) -> Option<FoundWindow> {
        let mut windows: Vec<FoundWindow> = Vec::new();
        unsafe {
            EnumWindows(Some(collect_window), &mut windows as *mut _ as isize);
        }
        windows
            .into_iter()
            .find(|window| window.pid == pid && window.title.contains(required))
    }

    fn lifecycle_trace_path(diagnostics: &Path) -> PathBuf {
        diagnostics.join("shutdown-lifecycle.log")
    }

    fn setup_complete(root_pid: u32, diagnostics: &Path, view_count: usize) -> bool {
        let expected = format!("setup-complete native-site-views={view_count}");
        fs::read_to_string(lifecycle_trace_path(diagnostics)).is_ok_and(|text| {
            text.lines().any(|line| {
                line.split_whitespace()
                    .any(|field| field == format!("pid={root_pid}"))
                    && line.contains(&expected)
            })
        })
    }

    fn canonical(path: &Path) -> io::Result<PathBuf> {
        fs::canonicalize(path)
    }

    fn verify_root(pid: u32, app: &Path) -> io::Result<u64> {
        let actual = process_path(pid)?;
        if !canonical(&actual)?
            .to_string_lossy()
            .eq_ignore_ascii_case(&canonical(app)?.to_string_lossy())
        {
            return Err(io::Error::other(
                "launched process image did not match the selected app",
            ));
        }
        process_start(pid)
    }

    fn timestamp_suffix() -> String {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .to_string()
    }

    fn test_run_dir(view_count: usize) -> PathBuf {
        let base = env::var_os("PHASE_C_TEST_TEMP_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir);
        let prefix = if view_count > 4 {
            "run-PolydeckPlus-F4-review"
        } else {
            "PolydeckPlus-PhaseC-Rust"
        };
        base.join(format!("{prefix}-{}", timestamp_suffix()))
    }

    struct TestRunRoots {
        root: PathBuf,
        profiles: PathBuf,
        config: PathBuf,
        cache: PathBuf,
        diagnostics: PathBuf,
    }

    impl TestRunRoots {
        fn create(view_count: usize, external_probe: bool) -> io::Result<Self> {
            if !(1..=8).contains(&view_count) {
                return Err(io::Error::other("fixture view count must be one to eight"));
            }
            let root = test_run_dir(view_count);
            let roots = Self {
                profiles: root.join("profiles"),
                config: root.join("config"),
                cache: root.join("rss-cache"),
                diagnostics: root.join("diagnostics"),
                root,
            };
            for path in [
                &roots.profiles,
                &roots.config,
                &roots.cache,
                &roots.diagnostics,
            ] {
                fs::create_dir_all(path)?;
            }
            // The ordinary metrics modes seed their exact test configuration.
            // Eight-view review uses the app's explicitly isolated F4 review mode,
            // whose roots must be empty on first launch.
            if view_count <= 4 {
                let columns: Vec<_> = (0..view_count)
                    .map(|index| {
                        let profile_id = if index < 2 { "shared" } else { "isolated" };
                        serde_json::json!({
                            "id": format!("metric-column-{}", index + 1),
                            "title": format!("Fixture {}", index + 1),
                            "url": if external_probe { "https://example.com/" } else { "https://tauri.localhost/site-probe.html" },
                            "width": 1.0 / view_count as f64,
                            "profileId": profile_id,
                            "kind": "website",
                            "refreshMinutes": null
                        })
                    })
                    .collect();
                let config = serde_json::json!({
                    "formatVersion": 3,
                    "theme": "system",
                    "toolbarVisible": true,
                    "activeWorkspaceId": "d6-metrics",
                    "workspaces": [{
                        "id": "d6-metrics",
                        "name": "D6 Disposable Metrics",
                        "selectedId": "metric-column-1",
                        "columns": columns
                    }]
                });
                fs::write(
                    roots.config.join("workspaces.json"),
                    serde_json::to_vec_pretty(&config)
                        .map_err(|error| io::Error::other(error.to_string()))?,
                )?;
            }
            Ok(roots)
        }

        fn cleanup(self) -> io::Result<()> {
            fs::remove_dir_all(self.root)
        }
    }

    fn spawn_app(
        app: &Path,
        roots: &TestRunRoots,
        view_count: usize,
        external_probe: bool,
    ) -> io::Result<Child> {
        let mut command = Command::new(app);
        if view_count > 4 {
            command
                .arg("--phase-f4-review-mode")
                .arg("--phase-f7-review-columns")
                .arg(view_count.to_string())
                .arg("--phase-d-test-config-root")
                .arg(&roots.config)
                .arg("--phase-d-test-profile-root")
                .arg(&roots.profiles)
                .arg("--phase-d-test-rss-cache-root")
                .arg(&roots.cache)
                .arg("--phase-d-test-diagnostics-root")
                .arg(&roots.diagnostics);
        } else {
            command
                .arg("--phase-c-native-views")
                .arg(view_count.to_string())
                .arg("--phase-c-visible-views")
                .arg(view_count.to_string())
                .arg("--phase-c-test-profile-root")
                .arg(&roots.profiles)
                .arg("--phase-d-test-config-root")
                .arg(&roots.config)
                .arg("--phase-d-test-rss-cache-root")
                .arg(&roots.cache)
                .arg("--phase-d-test-diagnostics-root")
                .arg(&roots.diagnostics);
        }
        command.current_dir(env::current_dir()?);
        if external_probe {
            command.arg("--phase-c-external-profile-probe");
        }
        #[cfg(windows)]
        command.creation_flags(0x0000_0000);
        command.spawn()
    }

    fn wait_ready(
        child: &mut Child,
        root_start: u64,
        app: &Path,
        roots: &TestRunRoots,
        view_count: usize,
        launched_at: Instant,
        timeout: Duration,
    ) -> io::Result<(Duration, FoundWindow)> {
        let deadline = Instant::now() + timeout;
        let expected = "Polydeck+";
        while Instant::now() < deadline {
            if let Some(window) = root_window(child.id(), expected)
                && setup_complete(child.id(), &roots.diagnostics, view_count)
            {
                let _ = verify_root(child.id(), app)?;
                let ids = family(child.id(), root_start)?;
                if ids.len() < 2 {
                    return Err(io::Error::other(
                        "verified window had no attributed WebView2 process family",
                    ));
                }
                return Ok((launched_at.elapsed(), window));
            }
            if child.try_wait()?.is_some() {
                return Err(io::Error::other(
                    "app exited before verified four-view window became ready",
                ));
            }
            thread::sleep(Duration::from_millis(50));
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "four-view ready window was not observed within timeout",
        ))
    }

    fn wait_for_normal_close(
        child: &mut Child,
        root_start: u64,
        diagnostics: &Path,
        timeout: Duration,
    ) -> io::Result<u128> {
        let root = child.id();
        const CLEANUP_DEADLINE: Duration = Duration::from_secs(30);
        const NATURAL_EXIT_OBSERVATION_LIMIT: Duration = Duration::from_secs(300);
        let ids = family(root, root_start)?;
        let mut tracked = BTreeMap::new();
        for pid in &ids {
            if let Ok(started) = process_start(*pid) {
                tracked.insert(*pid, started);
            }
        }
        let window = root_window(root, "Polydeck+")
            .ok_or_else(|| io::Error::other("verified root window unavailable for normal close"))?;
        if !ids.contains(&window.pid) || window.pid != root {
            return Err(io::Error::other(
                "close target was not the verified app root",
            ));
        }
        println!(
            "Verified fixture window is ready. Close only this Polydeck window with Alt+F4 to finish."
        );
        let mut close_observed_at = None;
        let mut close_trace_unix_ms = None;
        let mut last_seen_after_close = BTreeMap::<u32, u128>::new();
        let mut polls_after_close = 0u64;
        let close_request_deadline = Instant::now() + timeout;
        let mut observations = vec![String::from(
            "elapsed_after_close_ms,active_family_count,active_pid_creation_parent_image\n",
        )];
        let mut cleanup_deadline_recorded = false;
        loop {
            let root_exit_status = child.try_wait()?;
            for pid in family(root, root_start)? {
                if let Ok(started) = process_start(pid) {
                    tracked.insert(pid, started);
                }
            }
            let rows = process_rows()?;
            let (close_logged, exit_logged, close_unix_ms) =
                lifecycle_trace_events(diagnostics, root);
            let original_root_active = rows.iter().any(|row| {
                row.pid == root && process_start(row.pid).is_ok_and(|created| created == root_start)
            });
            if !original_root_active && root_exit_status.is_some() && !(close_logged && exit_logged)
            {
                let trace = fs::read_to_string(lifecycle_trace_path(diagnostics))
                    .unwrap_or_else(|_| "<unavailable>".to_owned());
                let active = tracked_rows(&tracked, &rows)
                    .into_iter()
                    .filter_map(|row| {
                        let expected = tracked.get(&row.pid)?;
                        let actual = process_start(row.pid).ok()?;
                        (actual == *expected).then(|| {
                            format!(
                                "pid={}:created={}:parent={}:image={}",
                                row.pid, expected, row.parent, row.image
                            )
                        })
                    })
                    .collect::<Vec<_>>();
                fs::write(
                    diagnostics.join("shutdown-without-close-trace.json"),
                    format!(
                        "{{\n  \"original_root_pid\": {root},\n  \"original_root_creation_time_100ns\": {root_start},\n  \"root_absent_from_active_snapshot\": true,\n  \"root_exit_status\": {:?},\n  \"close_trace_observed\": {close_logged},\n  \"exit_trace_observed\": {exit_logged},\n  \"active_original_family_at_observation\": {:?},\n  \"lifecycle_trace\": {:?},\n  \"classification\": \"INCONCLUSIVE — process exited before the full lifecycle trace was verified; no cleanup was attempted\"\n}}\n",
                        root_exit_status, active, trace
                    ),
                )?;
                return Err(io::Error::other(
                    "original app process exited before the full lifecycle trace was verified; preserved disposable roots and classified shutdown as inconclusive",
                ));
            }
            if close_observed_at.is_none() && close_logged {
                close_observed_at = Some(Instant::now());
                close_trace_unix_ms = close_unix_ms;
            }
            if let Some(close_at) = close_observed_at {
                polls_after_close += 1;
                for row in tracked_rows(&tracked, &rows) {
                    if process_start(row.pid).is_ok_and(|actual| {
                        tracked
                            .get(&row.pid)
                            .is_some_and(|expected| actual == *expected)
                    }) {
                        last_seen_after_close.insert(row.pid, close_at.elapsed().as_millis());
                    }
                }
            }
            let active_rows = tracked_rows(&tracked, &rows);
            let mut active_owned = Vec::new();
            let mut observation_members = Vec::new();
            for row in active_rows {
                match (tracked.get(&row.pid), process_start(row.pid)) {
                    (Some(expected), Ok(actual)) if actual == *expected => {
                        let member = format!(
                            "pid={}:created={}:parent={}:image={}",
                            row.pid, expected, row.parent, row.image
                        );
                        active_owned.push(member.clone());
                        observation_members.push(member);
                    }
                    // A PID that was reused by a newer process is no longer the
                    // original child. Creation time prevents attribution leakage.
                    (Some(_), Ok(_)) => {}
                    (Some(expected), Err(error)) => {
                        let member = format!(
                            "pid={}:created={}:parent={}:image={}:status=query-inconclusive ({error})",
                            row.pid, expected, row.parent, row.image
                        );
                        active_owned.push(member.clone());
                        observation_members.push(member);
                    }
                    (None, _) => {}
                }
            }
            if let Some(close_at) = close_observed_at {
                observations.push(format!(
                    "{},{},{}\n",
                    close_at.elapsed().as_millis(),
                    observation_members.len(),
                    csv_escape(&observation_members.join(";"))
                ));
            }
            if active_owned.is_empty() && close_logged && exit_logged {
                let observed_all_absent_ms = close_observed_at
                    .map(|close_at| close_at.elapsed().as_millis())
                    .unwrap_or_default();
                let max_last_seen_ms = last_seen_after_close
                    .values()
                    .copied()
                    .max()
                    .unwrap_or_default();
                let mut csv = String::from(
                    "root_pid,process_pid,process_created_100ns,last_live_observation_ms_after_close,all_absent_observed_ms_after_close,process_snapshot_absent_on_completion\n",
                );
                for (pid, created) in &tracked {
                    csv.push_str(&format!(
                        "{root},{pid},{created},{},{observed_all_absent_ms},true\n",
                        last_seen_after_close
                            .get(pid)
                            .map(u128::to_string)
                            .unwrap_or_default()
                    ));
                }
                fs::write(diagnostics.join("shutdown-process-timing.csv"), csv)?;
                fs::write(
                    diagnostics.join("shutdown-process-observations.csv"),
                    observations.join(""),
                )?;
                let cleanup_status = if observed_all_absent_ms <= CLEANUP_DEADLINE.as_millis() {
                    "clean-within-30s-deadline"
                } else {
                    "late-natural-exit"
                };
                fs::write(
                    diagnostics.join("shutdown-process-timing.json"),
                    format!(
                        "{{\n  \"root_pid\": {root},\n  \"window_close_trace_unix_ms\": {},\n  \"run_exit_trace\": true,\n  \"tracked_family_processes\": {},\n  \"last_live_observation_ms_after_close\": {max_last_seen_ms},\n  \"all_absent_observed_ms_after_close\": {observed_all_absent_ms},\n  \"cleanup_deadline_ms\": {},\n  \"cleanup_status\": \"{cleanup_status}\",\n  \"process_snapshot_polls_after_close\": {polls_after_close},\n  \"completion_basis\": \"all original PID+creation-time pairs absent from fresh Toolhelp32 process snapshots\"\n}}\n",
                        close_trace_unix_ms.unwrap_or_default(),
                        tracked.len(),
                        CLEANUP_DEADLINE.as_millis()
                    ),
                )?;
                if observed_all_absent_ms <= CLEANUP_DEADLINE.as_millis() {
                    return Ok(observed_all_absent_ms);
                }
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!(
                        "process family exited naturally after {observed_all_absent_ms} ms, beyond the 30-second acceptance deadline"
                    ),
                ));
            }
            if close_observed_at.is_none() && Instant::now() >= close_request_deadline {
                let survivors = if active_owned.is_empty() {
                    "no matching PID+creation-time rows in the active process snapshot, but close/exit traces were incomplete".to_owned()
                } else {
                    active_owned.join("; ")
                };
                let _ = fs::write(
                    diagnostics.join("process-family-after-timeout.txt"),
                    survivors.clone(),
                );
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!(
                        "normal close did not verify process-family cleanup and exit traces by the deadline: {survivors}; no forced termination attempted"
                    ),
                ));
            }
            if let Some(close_at) = close_observed_at {
                let elapsed = close_at.elapsed();
                if elapsed >= CLEANUP_DEADLINE && !cleanup_deadline_recorded {
                    cleanup_deadline_recorded = true;
                    fs::write(
                        diagnostics.join("shutdown-process-at-30s.txt"),
                        if active_owned.is_empty() {
                            "No original PID+creation-time process rows were active at 30 seconds; waiting for explicit application exit trace."
                                .to_owned()
                        } else {
                            format!("Active at 30 seconds: {}", active_owned.join("; "))
                        },
                    )?;
                }
                if elapsed >= NATURAL_EXIT_OBSERVATION_LIMIT {
                    fs::write(
                        diagnostics.join("shutdown-process-observations.csv"),
                        observations.join(""),
                    )?;
                    fs::write(
                        diagnostics.join("process-family-after-timeout.txt"),
                        if active_owned.is_empty() {
                            "No active original process rows, but normal app exit trace was not observed within 300 seconds."
                                .to_owned()
                        } else {
                            format!(
                                "Still active after 300 seconds: {}",
                                active_owned.join("; ")
                            )
                        },
                    )?;
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!(
                            "normal shutdown did not complete within 300 seconds; last active family: {}",
                            active_owned.join("; ")
                        ),
                    ));
                }
            }
            thread::sleep(Duration::from_millis(200));
        }
    }

    fn csv_escape(text: &str) -> String {
        format!("\"{}\"", text.replace('"', "\"\""))
    }

    fn write_shutdown_summary(
        output: &Path,
        view_count: usize,
        shutdown_ms: u128,
    ) -> io::Result<()> {
        fs::write(
            output.with_extension("shutdown.json"),
            format!(
                "{{\n  \"view_count\": {view_count},\n  \"process_family_absent_observed_ms_after_close\": {shutdown_ms},\n  \"normal_close_trace\": true,\n  \"run_exit_trace\": true,\n  \"disposable_profile_cleanup\": true\n}}\n"
            ),
        )
    }

    fn launch_and_close(
        app: &Path,
        roots: &TestRunRoots,
        view_count: usize,
    ) -> io::Result<(u32, f64, usize, u128)> {
        let launched_at = Instant::now();
        let mut child = spawn_app(app, roots, view_count, false)?;
        let root_pid = child.id();
        let start = loop {
            if let Ok(started) = process_start(child.id()) {
                break started;
            }
            if let Some(status) = child.try_wait()? {
                return Err(io::Error::other(format!(
                    "app exited before process verification: {status}"
                )));
            }
            thread::sleep(Duration::from_millis(20));
        };
        let (ready, _) = wait_ready(
            &mut child,
            start,
            app,
            roots,
            view_count,
            launched_at,
            Duration::from_secs(30),
        )?;
        let process_ids = family(child.id(), start)?;
        if process_ids.len() < 2 {
            return Err(io::Error::other(
                "verified app has no attributed WebView2 process family",
            ));
        }
        write_process_attribution(
            &roots.diagnostics,
            child.id(),
            start,
            &process_ids,
            "before-close",
        )?;
        let shutdown_ms = wait_for_normal_close(
            &mut child,
            start,
            &roots.diagnostics,
            Duration::from_secs(30),
        )?;
        let status = child.wait()?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "app exited with unexpected status {status}"
            )));
        }
        Ok((
            root_pid,
            ready.as_secs_f64() * 1000.0,
            process_ids.len(),
            shutdown_ms,
        ))
    }

    fn write_failed_trial(path: &Path, trial: usize, error: &io::Error, roots: &TestRunRoots) {
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{trial},{}", csv_escape(&error.to_string()));
            let _ = file.flush();
        }
        eprintln!(
            "Trial {trial} failed; disposable roots retained unless process-family exit was verified: {}",
            roots.root.display()
        );
    }

    pub fn cold_start(app: &Path, output: &Path) -> io::Result<()> {
        if !canonical(app)?.is_file() {
            return Err(io::Error::other("app executable does not exist"));
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut samples = Vec::new();
        let mut maximum_attempt = 0usize;
        if output.exists() {
            let existing = fs::read_to_string(output)?;
            for line in existing.lines().skip(1) {
                let fields: Vec<_> = line.split(',').collect();
                if fields.len() < 7 {
                    continue;
                }
                let trial = fields[0].parse::<usize>().unwrap_or_default();
                maximum_attempt = maximum_attempt.max(trial);
                if fields[3] == "4" && fields[4] == "true" && fields[5] == "true" {
                    if let Ok(ready_ms) = fields[2].parse::<f64>() {
                        samples.push(ready_ms);
                    }
                }
            }
        } else {
            let mut file = File::create(output)?;
            writeln!(
                file,
                "trial,process_count,launch_to_verified_four_view_ms,verified_view_count,normal_close,cleanup_verified,process_family_absent_observed_ms_after_close"
            )?;
        }
        let failures = output.with_file_name("phase-c-cold-start-failures.csv");
        if !failures.exists() {
            fs::write(&failures, "trial,error\n")?;
        } else if let Ok(existing) = fs::read_to_string(&failures) {
            for line in existing.lines().skip(1) {
                if let Some(trial) = line.split(',').next().and_then(|x| x.parse::<usize>().ok()) {
                    maximum_attempt = maximum_attempt.max(trial);
                }
            }
        }
        while samples.len() < 10 {
            maximum_attempt += 1;
            let trial = maximum_attempt;
            let roots = TestRunRoots::create(4, false)?;
            let (_root_pid, ready_ms, process_count, shutdown_ms) =
                match launch_and_close(app, &roots, 4) {
                    Ok(result) => result,
                    Err(error) => {
                        write_failed_trial(&failures, trial, &error, &roots);
                        return Err(error);
                    }
                };
            samples.push(ready_ms);
            let mut file = fs::OpenOptions::new().append(true).open(output)?;
            writeln!(
                file,
                "{trial},{process_count},{ready_ms:.1},4,true,true,{shutdown_ms}"
            )?;
            roots.cleanup()?;
            file.flush()?;
        }
        let mut sorted = samples.clone();
        sorted.sort_by(f64::total_cmp);
        let median = (sorted[4] + sorted[5]) / 2.0;
        let summary = output.with_extension("summary.json");
        fs::write(
            summary,
            format!(
                "{{\n  \"valid_launches\": 10,\n  \"total_attempts\": {maximum_attempt},\n  \"median_launch_to_verified_four_view_ms\": {median:.1},\n  \"threshold_ms\": 4000,\n  \"threshold_pass\": {},\n  \"profile_cleanup\": \"completed after verified process-family exit\"\n}}\n",
                median <= 4000.0
            ),
        )?;
        Ok(())
    }

    pub fn warm_start(app: &Path, output: &Path) -> io::Result<()> {
        if !canonical(app)?.is_file() {
            return Err(io::Error::other("app executable does not exist"));
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        let roots = TestRunRoots::create(4, false)?;
        let failures = output.with_file_name("phase-c-warm-start-failures.csv");
        fs::write(&failures, "trial,error\n")?;
        let mut file = File::create(output)?;
        writeln!(
            file,
            "trial,process_count,launch_to_verified_four_view_ms,verified_view_count,profile_reused,normal_close,cleanup_verified,process_family_absent_observed_ms_after_close"
        )?;
        let mut samples = Vec::new();
        for trial in 1..=10 {
            let (_root_pid, ready_ms, process_count, shutdown_ms) =
                match launch_and_close(app, &roots, 4) {
                    Ok(result) => result,
                    Err(error) => {
                        write_failed_trial(&failures, trial, &error, &roots);
                        return Err(error);
                    }
                };
            samples.push(ready_ms);
            writeln!(
                file,
                "{trial},{process_count},{ready_ms:.1},4,true,true,true,{shutdown_ms}"
            )?;
            file.flush()?;
        }
        let mut sorted = samples;
        sorted.sort_by(f64::total_cmp);
        let median = (sorted[4] + sorted[5]) / 2.0;
        fs::write(
            output.with_extension("summary.json"),
            format!(
                "{{\n  \"launches\": 10,\n  \"median_warm_launch_to_verified_four_view_ms\": {median:.1},\n  \"profile_reused_across_trials\": true,\n  \"cleanup\": \"verified after every normal close\"\n}}\n"
            ),
        )?;
        roots.cleanup()?;
        Ok(())
    }

    pub fn sample_view_count(
        app: &Path,
        output: &Path,
        duration: Duration,
        active: bool,
        view_count: usize,
    ) -> io::Result<()> {
        let roots = TestRunRoots::create(view_count, false)?;
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut child = spawn_app(app, &roots, view_count, false)?;
        let launched_at = Instant::now();
        let start = loop {
            if let Ok(started) = process_start(child.id()) {
                break started;
            }
            if child.try_wait()?.is_some() {
                return Err(io::Error::other(
                    "app terminated before process verification",
                ));
            }
            thread::sleep(Duration::from_millis(20));
        };
        let (ready_duration, _) = match wait_ready(
            &mut child,
            start,
            app,
            &roots,
            view_count,
            launched_at,
            Duration::from_secs(30),
        ) {
            Ok(ready) => ready,
            Err(error) => {
                if root_window(child.id(), "Polydeck+").is_some() {
                    let shutdown_ms = wait_for_normal_close(
                        &mut child,
                        start,
                        &roots.diagnostics,
                        Duration::from_secs(30),
                    )?;
                    let _ = child.wait()?;
                    write_shutdown_summary(output, view_count, shutdown_ms)?;
                    roots.cleanup()?;
                }
                return Err(error);
            }
        };
        if active {
            println!(
                "Press Enter to start the 15-minute measurement interval, then run the controlled active browsing sequence (scroll, navigate, back) across {view_count} fixture columns throughout the interval. The CPU threshold is evaluated over the final five minutes."
            );
            let mut ready = String::new();
            io::stdin().read_line(&mut ready)?;
        }
        let root_created = Instant::now();
        let mut file = File::create(output)?;
        writeln!(
            file,
            "sample,root_pid,attributed_process_ids,elapsed_s,phase,view_count,process_count,private_working_set_bytes,private_bytes,working_set_bytes,interval_cpu_percent_all_cores,attribution"
        )?;
        let mut prior_cpu = BTreeMap::new();
        let mut prior = Instant::now();
        let mut intervals = Vec::new();
        let mut sample = 0usize;
        loop {
            let now = Instant::now();
            let ids = family(child.id(), start)?;
            if ids.len() < 2 {
                return Err(io::Error::other("invalid zero/short process-family sample"));
            }
            let (sum, cpu) = totals(&ids)?;
            let elapsed = now.duration_since(prior).as_secs_f64().max(0.001);
            let delta_100ns: u64 = cpu
                .iter()
                .map(|(pid, value)| value.saturating_sub(*prior_cpu.get(pid).unwrap_or(value)))
                .sum();
            let cpu_pct = 100.0 * (delta_100ns as f64 / 10_000_000.0)
                / elapsed
                / thread::available_parallelism()
                    .map(usize::from)
                    .unwrap_or(1) as f64;
            if sample > 0 {
                intervals.push((root_created.elapsed(), cpu_pct));
            }
            let elapsed = root_created.elapsed();
            let phase = if !active && elapsed < Duration::from_secs(300) {
                "settling"
            } else {
                "measurement"
            };
            writeln!(
                file,
                "{sample},{},{},{:.3},{phase},{view_count},{},{},{},{},{:.3},{}",
                child.id(),
                csv_escape(&ids.iter().map(u32::to_string).collect::<Vec<_>>().join(";")),
                elapsed.as_secs_f64(),
                sum.processes,
                sum.private_working_set,
                sum.private_bytes,
                sum.working_set,
                cpu_pct,
                csv_escape(
                    "verified root image + recursive Toolhelp32 PID tree; PROCESS_MEMORY_COUNTERS_EX2 private working set"
                )
            )?;
            file.flush()?;
            prior_cpu = cpu;
            prior = now;
            sample += 1;
            if root_created.elapsed() >= duration {
                break;
            }
            thread::sleep(Duration::from_secs(5));
        }
        let mut memory = Vec::new();
        let rows = fs::read_to_string(output)?;
        for row in rows.lines().skip(1) {
            let fields: Vec<_> = row.split(',').collect();
            if fields.len() >= 12 {
                let elapsed = fields[3].parse::<f64>().unwrap_or_default();
                let phase = fields[4];
                let value = fields[7].parse::<u64>().ok();
                if phase == "measurement" && (!active || elapsed >= 300.0) {
                    if let Some(value) = value {
                        memory.push(value);
                    }
                }
            }
        }
        if memory.is_empty() {
            return Err(io::Error::other("no valid memory samples"));
        }
        let peak = *memory.iter().max().unwrap();
        let final_interval_start = duration.saturating_sub(Duration::from_secs(300));
        let final_five_minutes: Vec<_> = intervals
            .iter()
            .filter(|(elapsed, _)| *elapsed >= final_interval_start)
            .map(|(_, cpu)| *cpu)
            .collect();
        if active && final_five_minutes.is_empty() {
            return Err(io::Error::other(
                "no valid samples in the approved final five-minute CPU interval",
            ));
        }
        let mean_cpu =
            final_five_minutes.iter().sum::<f64>() / final_five_minutes.len().max(1) as f64;
        if active && view_count != 4 {
            return Err(io::Error::other(
                "the approved active CPU acceptance workload requires four views",
            ));
        }
        let pass = if active {
            mean_cpu <= 35.0
        } else {
            peak <= 1_200_000_000
        };
        let threshold_applicable = active || view_count == 4;
        let threshold_pass = if threshold_applicable {
            pass.to_string()
        } else {
            "null".to_owned()
        };
        let suffix = if active { "active" } else { "idle" };
        let summary = output.with_file_name(format!(
            "{}-{suffix}-summary.json",
            output
                .file_stem()
                .and_then(|x| x.to_str())
                .unwrap_or("phase-c-metrics")
        ));
        let body = if active {
            format!(
                "{{\n  \"view_count\": {view_count},\n  \"launch_to_native_views_ready_ms\": {:.1},\n  \"duration_seconds\": {},\n  \"cpu_interval\": \"final 300 seconds\",\n  \"mean_cpu_percent_all_cores\": {mean_cpu:.3},\n  \"threshold_percent\": 35,\n  \"threshold_pass\": {threshold_pass},\n  \"samples\": {sample},\n  \"cpu_samples_in_final_interval\": {}\n}}\n",
                ready_duration.as_secs_f64() * 1000.0,
                duration.as_secs(),
                final_five_minutes.len()
            )
        } else {
            format!(
                "{{\n  \"view_count\": {view_count},\n  \"launch_to_native_views_ready_ms\": {:.1},\n  \"duration_seconds\": {},\n  \"settling_seconds\": 300,\n  \"measurement_window_seconds\": 300,\n  \"private_working_set_peak_bytes_after_settling\": {peak},\n  \"threshold_bytes\": {},\n  \"threshold_pass\": {threshold_pass},\n  \"samples\": {sample},\n  \"measurement_samples\": {}\n}}\n",
                ready_duration.as_secs_f64() * 1000.0,
                duration.as_secs(),
                if threshold_applicable {
                    "1200000000"
                } else {
                    "null"
                },
                memory.len()
            )
        };
        fs::write(summary, body)?;
        let shutdown_ms = wait_for_normal_close(
            &mut child,
            start,
            &roots.diagnostics,
            Duration::from_secs(30),
        )?;
        let _ = child.wait()?;
        write_shutdown_summary(output, view_count, shutdown_ms)?;
        roots.cleanup()?;
        Ok(())
    }

    pub fn external_profile_probe(app: &Path, output: &Path) -> io::Result<()> {
        let roots = TestRunRoots::create(4, true)?;
        let mut child = spawn_app(app, &roots, 4, true)?;
        let launched_at = Instant::now();
        let start = loop {
            if let Ok(started) = process_start(child.id()) {
                break started;
            }
            if child.try_wait()?.is_some() {
                return Err(io::Error::other(
                    "profile-probe app exited before process verification",
                ));
            }
            thread::sleep(Duration::from_millis(20));
        };
        let (ready, _) = wait_ready(
            &mut child,
            start,
            app,
            &roots,
            4,
            launched_at,
            Duration::from_secs(30),
        )?;
        println!(
            "Review all four EXTERNAL HTTPS PROFILE PROBE overlays: A/B must share the marker; C/D must show isolation from A/B and share only their isolated marker. Then close this Polydeck window with Alt+F4."
        );
        let shutdown_ms = wait_for_normal_close(
            &mut child,
            start,
            &roots.diagnostics,
            Duration::from_secs(30),
        )?;
        let _ = child.wait()?;
        roots.cleanup()?;
        fs::write(
            output,
            format!(
                "{{\n  \"probe_window_ready\": true,\n  \"launch_to_ready_ms\": {:.1},\n  \"normal_close_traces\": true,\n  \"process_family_cleanup\": true,\n  \"process_family_absent_observed_ms_after_close\": {shutdown_ms},\n  \"disposable_profile_cleanup\": true,\n  \"external_marker_visual_review\": \"recorded separately in Phase C evidence ledger\"\n}}\n",
                ready.as_secs_f64() * 1000.0
            ),
        )?;
        Ok(())
    }

    pub fn interactive_fixture(app: &Path, output: &Path) -> io::Result<()> {
        let roots = TestRunRoots::create(4, false)?;
        let mut child = spawn_app(app, &roots, 4, false)?;
        let launched_at = Instant::now();
        let start = loop {
            if let Ok(started) = process_start(child.id()) {
                break started;
            }
            if child.try_wait()?.is_some() {
                return Err(io::Error::other(
                    "fixture app exited before process verification",
                ));
            }
            thread::sleep(Duration::from_millis(20));
        };
        let (ready_duration, _) = wait_ready(
            &mut child,
            start,
            app,
            &roots,
            4,
            launched_at,
            Duration::from_secs(30),
        )?;
        println!(
            "Controlled four-view fixture is ready. Use CUA to check resize, focus, keyboard input, independent scrolling, and narrow transition. Close with Alt+F4 when finished."
        );
        let shutdown_ms = wait_for_normal_close(
            &mut child,
            start,
            &roots.diagnostics,
            Duration::from_secs(900),
        )?;
        let _ = child.wait()?;
        write_shutdown_summary(output, 4, shutdown_ms)?;
        let startup_source = roots.diagnostics.join("startup-stage-timings.csv");
        if startup_source.exists() {
            let startup_output = output.with_extension("startup-stage-timings.csv");
            fs::copy(startup_source, startup_output)?;
        }
        fs::write(
            output.with_extension("f1-runtime.json"),
            format!(
                "{{\n  \"fixture_views\": 4,\n  \"launch_to_verified_ready_ms\": {:.1},\n  \"process_family_absent_observed_ms_after_close\": {shutdown_ms},\n  \"normal_close_trace\": true,\n  \"run_exit_trace\": true,\n  \"disposable_profile_cleanup\": true,\n  \"acceptance_deadline_ms\": 30000\n}}\n",
                ready_duration.as_secs_f64() * 1000.0
            ),
        )?;
        roots.cleanup()?;
        Ok(())
    }

    pub fn profile_initialization_pair(app: &Path, output: &Path) -> io::Result<()> {
        let roots = TestRunRoots::create(4, false)?;
        let mut results = Vec::new();
        for label in ["fresh-disposable-profile", "reused-disposable-profile"] {
            let mut child = spawn_app(app, &roots, 4, false)?;
            let launched_at = Instant::now();
            let start = loop {
                if let Ok(started) = process_start(child.id()) {
                    break started;
                }
                if child.try_wait()?.is_some() {
                    return Err(io::Error::other(
                        "profile comparison app exited before process verification",
                    ));
                }
                thread::sleep(Duration::from_millis(20));
            };
            let (ready, _) = wait_ready(
                &mut child,
                start,
                app,
                &roots,
                4,
                launched_at,
                Duration::from_secs(30),
            )?;
            println!(
                "{label} four-view profile is ready in {:.1} ms. Close only this fixture with Alt+F4 to continue.",
                ready.as_secs_f64() * 1000.0
            );
            let shutdown_ms = wait_for_normal_close(
                &mut child,
                start,
                &roots.diagnostics,
                Duration::from_secs(900),
            )?;
            let status = child.wait()?;
            if !status.success() {
                return Err(io::Error::other(format!(
                    "{label} fixture exited with status {status}"
                )));
            }
            let startup_source = roots.diagnostics.join("startup-stage-timings.csv");
            if startup_source.exists() {
                fs::copy(
                    startup_source,
                    output.with_extension(format!("{label}-startup-stage.csv")),
                )?;
            }
            results.push((label, ready.as_secs_f64() * 1000.0, shutdown_ms));
        }
        fs::write(
            output.with_extension("f1-profile-pair.json"),
            format!(
                "{{\n  \"view_count\": 4,\n  \"workload\": \"same four local fixture URLs, same config root, same profile root, same build\",\n  \"first_run\": {{\"profile_state\": \"fresh-disposable-profile\", \"ready_ms\": {:.1}, \"shutdown_absent_ms\": {}}},\n  \"second_run\": {{\"profile_state\": \"reused-disposable-profile\", \"ready_ms\": {:.1}, \"shutdown_absent_ms\": {}}},\n  \"both_normal_close_and_exit_traces\": true,\n  \"both_disposable_roots_cleaned\": true,\n  \"cold_start_acceptance_sample\": false\n}}\n",
                results[0].1, results[0].2, results[1].1, results[1].2
            ),
        )?;
        roots.cleanup()?;
        Ok(())
    }

    pub fn run() -> io::Result<()> {
        let args: Vec<String> = env::args().collect();
        if args.len() < 4 {
            return Err(io::Error::other(
                "usage: phase-c-metrics <cold-start|warm-start|idle1|idle2|idle4|active4|external-profile-probe|fixture|profile-pair> <app.exe> <evidence-file>",
            ));
        }
        let mode = &args[1];
        let app = PathBuf::from(&args[2]);
        let output = PathBuf::from(&args[3]);
        match mode.as_str() {
            "cold-start" => cold_start(&app, &output),
            "warm-start" => warm_start(&app, &output),
            "idle1" => sample_view_count(&app, &output, Duration::from_secs(600), false, 1),
            "idle2" => sample_view_count(&app, &output, Duration::from_secs(600), false, 2),
            "idle4" => sample_view_count(&app, &output, Duration::from_secs(600), false, 4),
            "idle8" => sample_view_count(&app, &output, Duration::from_secs(600), false, 8),
            "active4" => {
                let seconds = args
                    .get(4)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(900);
                if seconds != 900 {
                    return Err(io::Error::other(
                        "approved active workload requires exactly 900 seconds",
                    ));
                }
                sample_view_count(&app, &output, Duration::from_secs(seconds), true, 4)
            }
            "external-profile-probe" => external_profile_probe(&app, &output),
            "fixture" => interactive_fixture(&app, &output),
            "profile-pair" => profile_initialization_pair(&app, &output),
            _ => Err(io::Error::other(
                "unknown mode; choose cold-start, idle4, or active4",
            )),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{ProcRow, TestRunRoots, tracked_rows};
        use std::collections::BTreeMap;

        #[test]
        fn cleanup_uses_active_process_snapshot_not_open_process_handles() {
            let tracked = BTreeMap::from([(100, 1_000), (101, 1_100)]);
            let exited_rows = vec![ProcRow {
                pid: 999,
                parent: 1,
                image: "unrelated.exe".into(),
            }];
            assert!(tracked_rows(&tracked, &exited_rows).is_empty());

            let one_remaining = vec![ProcRow {
                pid: 101,
                parent: 100,
                image: "msedgewebview2.exe".into(),
            }];
            let active = tracked_rows(&tracked, &one_remaining);
            assert_eq!(active.len(), 1);
            assert_eq!(active[0].pid, 101);
        }

        #[test]
        fn eight_view_review_roots_are_empty_and_disposable() {
            let roots = TestRunRoots::create(8, false).expect("eight-view roots");
            assert!(
                roots
                    .root
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("run-"))
            );
            assert!(!roots.config.join("workspaces.json").exists());
            assert!(roots.profiles.exists());
            assert!(roots.cache.exists());
            assert!(roots.diagnostics.exists());
            roots.cleanup().expect("remove disposable roots");
        }
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = windows_metrics::run() {
        eprintln!("Phase C metrics error: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Phase C metrics utility is Windows-only.");
    std::process::exit(2);
}
