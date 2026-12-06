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

    fn lifecycle_trace_path() -> io::Result<PathBuf> {
        let local_app_data = env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("Windows LOCALAPPDATA is unavailable"))?;
        Ok(PathBuf::from(local_app_data)
            .join("PolydeckPlus")
            .join("phase-c")
            .join("diagnostics")
            .join("shutdown-lifecycle.log"))
    }

    fn setup_complete(root_pid: u32) -> bool {
        fs::read_to_string(lifecycle_trace_path().unwrap_or_default()).is_ok_and(|text| {
            text.lines().any(|line| {
                line.split_whitespace()
                    .any(|field| field == format!("pid={root_pid}"))
                    && line.contains("setup-complete native-site-views=4")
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

    fn test_profile_dir() -> PathBuf {
        let base = env::var_os("PHASE_C_TEST_TEMP_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir);
        base.join(format!("PolydeckPlus-PhaseC-Rust-{}", timestamp_suffix()))
    }

    fn spawn_app(app: &Path, root: &Path, external_probe: bool) -> io::Result<Child> {
        fs::create_dir_all(root)?;
        let mut command = Command::new(app);
        command
            .args([
                "--phase-c-native-views",
                "4",
                "--phase-c-visible-views",
                "4",
                "--phase-c-test-profile-root",
            ])
            .arg(root)
            .current_dir(env::current_dir()?);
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
        _profile_root: &Path,
        timeout: Duration,
    ) -> io::Result<(Duration, FoundWindow)> {
        let start = Instant::now();
        let deadline = start + timeout;
        let expected = "Polydeck+ — Phase C Technical Spikes";
        while Instant::now() < deadline {
            if let Some(window) = root_window(child.id(), expected)
                && setup_complete(child.id())
            {
                let _ = verify_root(child.id(), app)?;
                let ids = family(child.id(), root_start)?;
                if ids.len() < 2 {
                    return Err(io::Error::other(
                        "four-view window had no attributed WebView2 process family",
                    ));
                }
                return Ok((start.elapsed(), window));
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

    fn wait_for_normal_close(root: u32, root_start: u64, timeout: Duration) -> io::Result<()> {
        let ids = family(root, root_start)?;
        let mut tracked = BTreeMap::new();
        for pid in &ids {
            if let Ok(started) = process_start(*pid) {
                tracked.insert(*pid, started);
            }
        }
        let window = root_window(root, "Polydeck+ — Phase C Technical Spikes")
            .ok_or_else(|| io::Error::other("verified root window unavailable for normal close"))?;
        if !ids.contains(&window.pid) || window.pid != root {
            return Err(io::Error::other(
                "close target was not the verified app root",
            ));
        }
        println!(
            "Four-view state verified. Close only this Polydeck window with Alt+F4 to finish."
        );
        let deadline = Instant::now() + timeout;
        loop {
            for pid in family(root, root_start)? {
                if let Ok(started) = process_start(pid) {
                    tracked.insert(pid, started);
                }
            }
            let any_alive = tracked
                .iter()
                .any(|(pid, expected)| process_start(*pid).is_ok_and(|actual| actual == *expected));
            if !any_alive {
                if !fs::read_to_string(lifecycle_trace_path()?).is_ok_and(|log| {
                    let root_lines: Vec<_> = log
                        .lines()
                        .filter(|line| {
                            line.split_whitespace()
                                .any(|field| field == format!("pid={root}"))
                        })
                        .collect();
                    root_lines
                        .iter()
                        .any(|line| line.contains("window-close-requested"))
                        && root_lines.iter().any(|line| line.contains("run-exit"))
                }) {
                    return Err(io::Error::other(
                        "normal close was not verified by window-close and RunEvent::Exit traces",
                    ));
                }
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "graceful process-family close exceeded timeout; no forced termination attempted",
                ));
            }
            thread::sleep(Duration::from_millis(200));
        }
    }

    fn csv_escape(text: &str) -> String {
        format!("\"{}\"", text.replace('"', "\"\""))
    }

    pub fn cold_start(app: &Path, output: &Path) -> io::Result<()> {
        if !canonical(app)?.is_file() {
            return Err(io::Error::other("app executable does not exist"));
        }
        let mut file = File::create(output)?;
        writeln!(
            file,
            "trial,launch_to_verified_four_view_ms,verified_window,attributed_process_count,normal_close,cleanup_verified"
        )?;
        let mut samples = Vec::new();
        for trial in 1..=10 {
            let profile = test_profile_dir();
            let mut child = spawn_app(app, &profile, false)?;
            let start = loop {
                if let Ok(started) = process_start(child.id()) {
                    break started;
                }
                if child.try_wait()?.is_some() {
                    return Err(io::Error::other(format!(
                        "trial {trial}: app terminated before process verification"
                    )));
                }
                thread::sleep(Duration::from_millis(20));
            };
            let (ready, _) =
                match wait_ready(&mut child, start, app, &profile, Duration::from_secs(30)) {
                    Ok(ready) => ready,
                    Err(error) => {
                        if root_window(child.id(), "Polydeck+ — Phase C Technical Spikes").is_some()
                        {
                            wait_for_normal_close(child.id(), start, Duration::from_secs(300))?;
                            let _ = child.wait()?;
                            fs::remove_dir_all(profile)?;
                        }
                        return Err(error);
                    }
                };
            let count = family(child.id(), start)?.len();
            wait_for_normal_close(child.id(), start, Duration::from_secs(300))?;
            let _ = child.wait()?;
            samples.push(ready.as_secs_f64() * 1000.0);
            writeln!(
                file,
                "{trial},{:.1},true,{count},true,true",
                samples[trial - 1]
            )?;
            fs::remove_dir_all(profile)?;
            file.flush()?;
        }
        let mut sorted = samples.clone();
        sorted.sort_by(f64::total_cmp);
        let median = (sorted[4] + sorted[5]) / 2.0;
        let summary = output.with_extension("summary.json");
        fs::write(
            summary,
            format!(
                "{{\n  \"launches\": 10,\n  \"median_launch_to_verified_four_view_ms\": {median:.1},\n  \"threshold_ms\": 4000,\n  \"threshold_pass\": {},\n  \"profile_cleanup\": \"completed after verified process-family exit\"\n}}\n",
                median <= 4000.0
            ),
        )?;
        Ok(())
    }

    pub fn sample_four_view(
        app: &Path,
        output: &Path,
        duration: Duration,
        active: bool,
    ) -> io::Result<()> {
        let profile = test_profile_dir();
        let mut child = spawn_app(app, &profile, false)?;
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
        if let Err(error) = wait_ready(&mut child, start, app, &profile, Duration::from_secs(30)) {
            if root_window(child.id(), "Polydeck+ — Phase C Technical Spikes").is_some() {
                wait_for_normal_close(child.id(), start, Duration::from_secs(300))?;
                let _ = child.wait()?;
                fs::remove_dir_all(profile)?;
            }
            return Err(error);
        }
        if active {
            println!(
                "Press Enter to start the 15-minute measurement interval, then run the controlled active browsing sequence (scroll, navigate, back) in the four fixture columns throughout the interval. The CPU threshold is evaluated over the final five minutes."
            );
            let mut ready = String::new();
            io::stdin().read_line(&mut ready)?;
        }
        let root_created = Instant::now();
        let mut file = File::create(output)?;
        writeln!(
            file,
            "sample,elapsed_s,phase,view_count,process_count,private_working_set_bytes,private_bytes,working_set_bytes,interval_cpu_percent_all_cores,attribution"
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
                "{sample},{:.3},{phase},4,{},{},{},{},{:.3},{}",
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
            if fields.len() >= 7 {
                let elapsed = fields[1].parse::<f64>().unwrap_or_default();
                let phase = fields[2];
                let value = fields[5].parse::<u64>().ok();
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
        let threshold = if active { 35.0 } else { 1_200_000_000.0 };
        let pass = if active {
            mean_cpu <= threshold
        } else {
            peak as f64 <= threshold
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
                "{{\n  \"duration_seconds\": {},\n  \"cpu_interval\": \"final 300 seconds\",\n  \"mean_cpu_percent_all_cores\": {mean_cpu:.3},\n  \"threshold_percent\": 35,\n  \"threshold_pass\": {pass},\n  \"samples\": {sample},\n  \"cpu_samples_in_final_interval\": {}\n}}\n",
                duration.as_secs(),
                final_five_minutes.len()
            )
        } else {
            format!(
                "{{\n  \"duration_seconds\": {},\n  \"settling_seconds\": 300,\n  \"measurement_window_seconds\": 300,\n  \"private_working_set_peak_bytes_after_settling\": {peak},\n  \"threshold_bytes\": 1200000000,\n  \"threshold_pass\": {pass},\n  \"samples\": {sample},\n  \"measurement_samples\": {}\n}}\n",
                duration.as_secs(),
                memory.len()
            )
        };
        fs::write(summary, body)?;
        wait_for_normal_close(child.id(), start, Duration::from_secs(300))?;
        let _ = child.wait()?;
        fs::remove_dir_all(profile)?;
        Ok(())
    }

    pub fn external_profile_probe(app: &Path, output: &Path) -> io::Result<()> {
        let profile = test_profile_dir();
        let mut child = spawn_app(app, &profile, true)?;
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
        let (ready, _) = wait_ready(&mut child, start, app, &profile, Duration::from_secs(30))?;
        println!(
            "Review all four EXTERNAL HTTPS PROFILE PROBE overlays: A/B must share the marker; C/D must show isolation from A/B and share only their isolated marker. Then close this Polydeck window with Alt+F4."
        );
        wait_for_normal_close(child.id(), start, Duration::from_secs(300))?;
        let _ = child.wait()?;
        fs::remove_dir_all(&profile)?;
        fs::write(
            output,
            format!(
                "{{\n  \"probe_window_ready\": true,\n  \"launch_to_ready_ms\": {:.1},\n  \"normal_close_traces\": true,\n  \"process_family_cleanup\": true,\n  \"disposable_profile_cleanup\": true,\n  \"external_marker_visual_review\": \"recorded separately in Phase C evidence ledger\"\n}}\n",
                ready.as_secs_f64() * 1000.0
            ),
        )?;
        Ok(())
    }

    pub fn interactive_fixture(app: &Path) -> io::Result<()> {
        let profile = test_profile_dir();
        let mut child = spawn_app(app, &profile, false)?;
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
        let _ = wait_ready(&mut child, start, app, &profile, Duration::from_secs(30))?;
        println!(
            "Controlled four-view fixture is ready. Use CUA to check resize, focus, keyboard input, independent scrolling, and narrow transition. Close with Alt+F4 when finished."
        );
        wait_for_normal_close(child.id(), start, Duration::from_secs(900))?;
        let _ = child.wait()?;
        fs::remove_dir_all(profile)?;
        Ok(())
    }

    pub fn run() -> io::Result<()> {
        let args: Vec<String> = env::args().collect();
        if args.len() < 4 {
            return Err(io::Error::other(
                "usage: phase-c-metrics <cold-start|idle4|active4|external-profile-probe|fixture> <app.exe> <evidence-file>",
            ));
        }
        let mode = &args[1];
        let app = PathBuf::from(&args[2]);
        let output = PathBuf::from(&args[3]);
        match mode.as_str() {
            "cold-start" => cold_start(&app, &output),
            "idle4" => sample_four_view(&app, &output, Duration::from_secs(600), false),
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
                sample_four_view(&app, &output, Duration::from_secs(seconds), true)
            }
            "external-profile-probe" => external_profile_probe(&app, &output),
            "fixture" => interactive_fixture(&app),
            _ => Err(io::Error::other(
                "unknown mode; choose cold-start, idle4, or active4",
            )),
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
