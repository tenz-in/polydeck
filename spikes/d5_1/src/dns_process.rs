//! Isolated resolver child-process boundary. Only this exact owned child may
//! be terminated when the DNS deadline expires; the application and its feed
//! workers are never force-terminated.

use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use std::{mem, ptr};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use super::MAX_DNS_ANSWERS;

pub const DNS_SHUTDOWN_DEADLINE: Duration = Duration::from_secs(4);

struct OwnedKillJob(HANDLE);
impl Drop for OwnedKillJob {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn resolve_with_helper(
    helper: &Path,
    host: &str,
    port: u16,
    deadline: Duration,
) -> Result<Vec<SocketAddr>, String> {
    if host.is_empty() || host.len() > 253 || host.chars().any(|ch| ch.is_control() || ch == '\0') {
        return Err("invalid DNS host input".into());
    }
    let end = Instant::now() + deadline.min(DNS_SHUTDOWN_DEADLINE);
    let mut child = Command::new(helper)
        .arg("--resolve")
        .arg(host)
        .arg(port.to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("DNS helper start failed: {error}"))?;
    let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
    if job.is_null() {
        let _ = child.kill();
        let _ = child.wait();
        return Err("could not create owned DNS helper job object".into());
    }
    let _owned_job = OwnedKillJob(job);
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let configured = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as *const _,
            mem::size_of_val(&limits) as u32,
        )
    };
    let assigned = if configured != 0 {
        unsafe { AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) }
    } else {
        0
    };
    if configured == 0 || assigned == 0 {
        let _ = child.kill();
        let _ = child.wait();
        return Err("could not assign DNS helper to kill-on-close job object".into());
    }
    // The child waits for this start token. If the parent exits in the spawn
    // to Job Object interval, the pipe closes and the child exits without
    // beginning DNS. Once assigned, parent exit closes the Job and terminates
    // the child.
    let Some(mut child_stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("DNS helper start pipe was unavailable; child was reaped".into());
    };
    if child_stdin.write_all(b"GO\n").is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return Err("DNS helper start token failed; child was reaped".into());
    }
    drop(child_stdin);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = child
                    .wait_with_output()
                    .map_err(|error| format!("DNS helper output failed: {error}"))?;
                if !status.success() {
                    return Err(format!(
                        "DNS helper failed: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ));
                }
                let text = std::str::from_utf8(&output.stdout)
                    .map_err(|_| "DNS helper returned invalid UTF-8")?;
                let mut result = Vec::new();
                for line in text.lines() {
                    if result.len() >= MAX_DNS_ANSWERS {
                        return Err("DNS helper exceeded answer cap".into());
                    }
                    let ip: IpAddr = line
                        .parse()
                        .map_err(|_| "DNS helper returned malformed address")?;
                    result.push(SocketAddr::new(ip, port));
                }
                if result.is_empty() {
                    return Err("DNS helper returned no addresses".into());
                }
                return Ok(result);
            }
            Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                // Terminate only the child this resolver invocation created,
                // then reap it before returning so no helper is orphaned.
                let kill_result = child.kill();
                let wait_result = child.wait();
                return Err(format!(
                    "DNS helper deadline expired; child killed and reaped ({kill_result:?}, {wait_result:?})"
                ));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "DNS helper status query failed and child was reaped: {error}"
                ));
            }
        }
    }
}
