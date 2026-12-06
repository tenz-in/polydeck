//! Dedicated process for empirical streaming-preflight CPU/memory sampling.

#[cfg(windows)]
fn main() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "near-limit".into());
    let iterations = args
        .next()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20);
    let input = match mode.as_str() {
        "near-limit" => {
            let prefix = "<rss><!--";
            let suffix = "--></rss>";
            format!(
                "{prefix}{}{suffix}",
                "x".repeat(
                    polydeck_d5_1_spike::xml_preflight_max_input() - prefix.len() - suffix.len()
                )
            )
            .into_bytes()
        }
        "hostile-depth" => format!("{}x{}", "<x>".repeat(65), "</x>".repeat(65)).into_bytes(),
        "hostile-elements" => format!("<r>{}</r>", "<x/>".repeat(50_001)).into_bytes(),
        "hostile-namespace" => format!(
            "<r xmlns:p=\"{}\"/>",
            "x".repeat(polydeck_d5_1_spike::xml_preflight_max_input() - 32)
        )
        .into_bytes(),
        "hostile-text" => {
            let mut xml = String::from("<r>");
            for _ in 0..16 {
                xml.push_str(&"a".repeat(65_536));
                xml.push_str("<!--cut-->");
            }
            xml.push_str("b</r>");
            xml.into_bytes()
        }
        "doctype" => b"<!DOCTYPE rss [<!ENTITY x \"x\">]><rss>&x;</rss>".to_vec(),
        _ => {
            eprintln!(
                "expected near-limit, hostile-depth, hostile-elements, hostile-namespace, hostile-text, or doctype"
            );
            std::process::exit(2);
        }
    };

    let running = Arc::new(AtomicBool::new(true));
    let peak_private = Arc::new(AtomicUsize::new(0));
    let peak_ws = Arc::new(AtomicUsize::new(0));
    let sample_running = Arc::clone(&running);
    let sample_private = Arc::clone(&peak_private);
    let sample_ws = Arc::clone(&peak_ws);
    let sampler = std::thread::spawn(move || {
        let process = unsafe { GetCurrentProcess() };
        while sample_running.load(Ordering::Acquire) {
            let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
            counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let ok = unsafe {
                GetProcessMemoryInfo(process, &mut counters as *mut _ as *mut _, counters.cb)
            };
            if ok != 0 {
                sample_private.fetch_max(counters.PrivateUsage, Ordering::Relaxed);
                sample_ws.fetch_max(counters.PeakWorkingSetSize, Ordering::Relaxed);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    let start = Instant::now();
    let mut accepted = 0usize;
    for _ in 0..iterations {
        if polydeck_d5_1_spike::preflight_xml_structure(&input).is_ok() {
            accepted += 1;
        }
    }
    let elapsed = start.elapsed();
    running.store(false, Ordering::Release);
    sampler.join().unwrap();
    println!(
        "{{\"mode\":\"{mode}\",\"input_bytes\":{},\"iterations\":{iterations},\"elapsed_ms_total\":{},\"accepted\":{accepted},\"sampled_peak_private_usage_bytes\":{},\"peak_working_set_bytes\":{}}}",
        input.len(),
        elapsed.as_millis(),
        peak_private.load(Ordering::Relaxed),
        peak_ws.load(Ordering::Relaxed)
    );
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows-only process-memory probe");
    std::process::exit(2);
}
