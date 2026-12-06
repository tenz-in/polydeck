//! Windows-only synchronous facade over cancellable GetAddrInfoExW.
//!
//! The call is synchronous to its caller and creates no helper thread; the
//! intended caller is one of the fixed feed workers. A timeout issues
//! GetAddrInfoExCancel and waits for the operation completion event before
//! releasing OVERLAPPED, the cancel handle, or the result buffer. It never
//! leaves a resolver helper thread behind. Microsoft documents that some
//! synchronous namespace providers are not stopped by cancellation and may
//! continue consuming resources; this safe ownership wait can therefore be
//! unbounded. Callers must keep it off the UI thread and use a fixed worker
//! count and queue. This code does not establish a bounded shutdown duration.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Networking::WinSock::{
    ADDRINFOEXW, AF_INET, AF_INET6, AF_UNSPEC, FreeAddrInfoExW, GetAddrInfoExCancel,
    GetAddrInfoExOverlappedResult, GetAddrInfoExW, IPPROTO_TCP, NS_DNS, SOCK_STREAM, SOCKADDR_IN,
    SOCKADDR_IN6, TIMEVAL, WSA_IO_PENDING, WSADATA, WSAStartup,
};
use windows_sys::Win32::System::IO::OVERLAPPED;
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const WAIT_SLICE: Duration = Duration::from_millis(25);
const INFINITE: u32 = u32::MAX;

static WINSOCK: OnceLock<i32> = OnceLock::new();

pub fn resolve(host: &str, port: u16, timeout: Duration) -> Result<Vec<SocketAddr>, String> {
    let status = *WINSOCK.get_or_init(|| {
        let mut data = WSADATA::default();
        unsafe { WSAStartup(0x0202, &mut data) }
    });
    if status != 0 {
        return Err(format!("WSAStartup failed with {status}"));
    }

    let name: Vec<u16> = host.encode_utf16().chain(std::iter::once(0)).collect();
    let hints = ADDRINFOEXW {
        ai_family: AF_UNSPEC as i32,
        ai_socktype: SOCK_STREAM,
        ai_protocol: IPPROTO_TCP,
        ..Default::default()
    };
    let mut result: *mut ADDRINFOEXW = std::ptr::null_mut();
    let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    if event.is_null() {
        return Err("CreateEventW failed".into());
    }
    let overlapped = OVERLAPPED {
        hEvent: event,
        ..Default::default()
    };
    let mut cancel_handle = std::ptr::null_mut();
    let started = Instant::now();
    let timeout_value = TIMEVAL {
        tv_sec: timeout.as_secs().min(i32::MAX as u64) as i32,
        tv_usec: timeout.subsec_micros() as i32,
    };
    let status = unsafe {
        GetAddrInfoExW(
            name.as_ptr(),
            std::ptr::null(),
            NS_DNS,
            std::ptr::null(),
            &hints,
            &mut result,
            &timeout_value,
            &overlapped,
            None,
            &mut cancel_handle,
        )
    };

    let completed_status = if status == WSA_IO_PENDING {
        let mut cancellation_sent = false;
        loop {
            let elapsed = started.elapsed();
            if elapsed >= timeout && !cancellation_sent {
                unsafe { GetAddrInfoExCancel(&cancel_handle) };
                cancellation_sent = true;
            }
            let wait = if cancellation_sent {
                INFINITE
            } else {
                WAIT_SLICE
                    .min(timeout.saturating_sub(elapsed))
                    .as_millis()
                    .max(1) as u32
            };
            let wait_status = unsafe { WaitForSingleObject(event, wait) };
            if wait_status == WAIT_OBJECT_0 {
                break unsafe { GetAddrInfoExOverlappedResult(&overlapped) };
            }
            if wait_status != WAIT_TIMEOUT {
                unsafe {
                    GetAddrInfoExCancel(&cancel_handle);
                    WaitForSingleObject(event, INFINITE);
                }
                break -1;
            }
        }
    } else {
        status
    };

    let addresses = if completed_status == 0 {
        unsafe { collect_addresses(result, port) }
    } else {
        Err(format!("GetAddrInfoExW failed with {completed_status}"))
    };
    if !result.is_null() {
        unsafe { FreeAddrInfoExW(result) };
    }
    unsafe { CloseHandle(event) };
    addresses
}

unsafe fn collect_addresses(
    mut current: *mut ADDRINFOEXW,
    port: u16,
) -> Result<Vec<SocketAddr>, String> {
    let mut addresses = Vec::new();
    while !current.is_null() {
        if addresses.len() >= super::MAX_DNS_ANSWERS {
            return Err("DNS answer count exceeded the bounded resolver capacity".into());
        }
        let info = unsafe { &*current };
        if !info.ai_addr.is_null() {
            let address = match info.ai_family {
                family if family == AF_INET as i32 => {
                    let address = unsafe { &*(info.ai_addr as *const SOCKADDR_IN) };
                    let octets = unsafe { address.sin_addr.S_un.S_addr }.to_ne_bytes();
                    Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(octets)), port))
                }
                family if family == AF_INET6 as i32 => {
                    let address = unsafe { &*(info.ai_addr as *const SOCKADDR_IN6) };
                    let octets = unsafe { address.sin6_addr.u.Byte };
                    let scope = unsafe { address.Anonymous.sin6_scope_id };
                    Some(SocketAddr::V6(SocketAddrV6::new(
                        Ipv6Addr::from(octets),
                        port,
                        address.sin6_flowinfo,
                        scope,
                    )))
                }
                _ => None,
            };
            if let Some(address) = address {
                addresses.push(address);
            }
        }
        current = info.ai_next;
    }
    if addresses.is_empty() {
        Err("DNS returned no supported socket addresses".into())
    } else {
        Ok(addresses)
    }
}
