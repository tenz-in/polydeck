//! Disposable D5.1-only feed/network harness. This crate is deliberately not
//! referenced from the production application or its Cargo workspace.

use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use feed_rs::model::{Entry, Feed};
use ureq::config::Config;
use ureq::http::{Uri, uri::PathAndQuery};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{Connector, NativeTlsConnector, NextTimeout, TcpConnector};
use ureq::{Agent, Error};

#[cfg(windows)]
mod dns_process;
#[cfg(windows)]
mod windows_dns;
mod xml_preflight;

pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 200;
pub const MAX_SUMMARY_BYTES: usize = 4 * 1024;
pub const MAX_REDIRECTS: usize = 5;
pub const MAX_DNS_ANSWERS: usize = 15;
pub const GLOBAL_TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_CONCURRENT_REFRESHES: usize = 2;
pub const REFRESH_QUEUE_CAPACITY: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    InvalidUrl,
    UnsafeDestination,
    TooManyRedirects,
    InvalidRedirect,
    ResponseTooLarge,
    CompressedResponse,
    MissingLocation,
    Http(String),
    Io(String),
    Parse(String),
}

pub fn parse_https_uri(value: &str) -> Result<Uri, FetchError> {
    parse_https_uri_with_port_policy(value, false)
}

fn parse_https_uri_with_port_policy(value: &str, allow_test_port: bool) -> Result<Uri, FetchError> {
    let uri: Uri = value.parse().map_err(|_| FetchError::InvalidUrl)?;
    if uri.scheme_str() != Some("https") {
        return Err(FetchError::InvalidUrl);
    }
    let authority = uri.authority().ok_or(FetchError::InvalidUrl)?;
    if authority.as_str().contains('@')
        || authority.host().is_empty()
        || (!allow_test_port && authority.port_u16().is_some_and(|port| port != 443))
    {
        return Err(FetchError::InvalidUrl);
    }
    if let Ok(ip) = authority.host().parse::<IpAddr>() {
        if !is_public_destination(ip) {
            return Err(FetchError::UnsafeDestination);
        }
    }
    Ok(uri)
}

pub fn is_public_destination(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, d] = ip.octets();
            !(a == 0
                || a == 10
                || a == 127
                || (a == 100 && (64..=127).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && b == 168)
                || (a == 192 && b == 0 && c == 0)
                || (a == 192 && b == 0 && c == 2)
                || (a == 192 && b == 31 && c == 196)
                || (a == 192 && b == 52 && c == 193)
                || (a == 192 && b == 88 && c == 99)
                || (a == 192 && b == 175 && c == 48)
                || (a == 198 && b == 18)
                || (a == 198 && b == 19)
                || (a == 198 && b == 51 && c == 100)
                || (a == 203 && b == 0 && c == 113)
                || a >= 224
                || (a == 255 && b == 255 && c == 255 && d == 255))
        }
        IpAddr::V6(ip) => {
            if let Some(v4) = ip.to_ipv4_mapped() {
                return is_public_destination(IpAddr::V4(v4));
            }
            let s = ip.segments();
            let global_unicast = (s[0] & 0xe000) == 0x2000;
            // Exclude the IANA IPv6 special-purpose allocations within
            // 2000::/3, including protocol-assignment, benchmarking,
            // tunnelling, documentation, and service ranges. Snapshot:
            // IANA registry updated 2025-10-09.
            let special_2001 = s[0] == 0x2001
                && ((s[1] & 0xfe00) == 0
                    || (s[1] == 0x0002 && s[2] == 0)
                    || s[1] == 0x0003
                    || (s[1] == 0x0004 && s[2] == 0x0112)
                    || (s[1] & 0xfff0) == 0x0010
                    || (s[1] & 0xfff0) == 0x0020
                    || (s[1] & 0xfff0) == 0x0030
                    || s[1] == 0x0db8);
            let transition_6to4 = s[0] == 0x2002;
            let as112_service = s[0] == 0x2620 && s[1] == 0x004f && s[2] == 0x8000;
            let documentation_3fff = s[0] == 0x3fff && (s[1] & 0xf000) == 0;
            global_unicast
                && !special_2001
                && !transition_6to4
                && !as112_service
                && !documentation_3fff
                && !ip.is_multicast()
        }
    }
}

pub fn validate_answer_set(addrs: &[SocketAddr]) -> Result<(), FetchError> {
    if addrs.is_empty() || addrs.len() > MAX_DNS_ANSWERS {
        return Err(FetchError::UnsafeDestination);
    }
    if addrs.iter().any(|addr| !is_public_destination(addr.ip())) {
        return Err(FetchError::UnsafeDestination);
    }
    Ok(())
}

/// The ureq resolver receives and returns the exact socket addresses used by
/// the connector. Resolve once, reject mixed/non-public answers, then return
/// that same set; the connector does not perform a second DNS lookup.
#[derive(Debug, Clone, Default)]
pub struct PinnedPublicResolver;

impl Resolver for PinnedPublicResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        if uri.scheme_str() != Some("https")
            || uri.authority().is_none_or(|authority| {
                authority.as_str().contains('@')
                    || authority.port_u16().is_some_and(|port| port != 443)
            })
        {
            return Err(Error::HostNotFound);
        }
        let authority = uri.authority().ok_or(Error::HostNotFound)?;
        let port = authority.port_u16().unwrap_or(443);
        let dns_timeout = if timeout.after.is_not_happening() {
            Duration::from_secs(15)
        } else {
            *timeout.after
        };
        #[cfg(windows)]
        let resolved = {
            let _ = config;
            #[cfg(test)]
            let addresses = windows_dns::resolve(authority.host(), port, dns_timeout);
            #[cfg(not(test))]
            let addresses = {
                let helper = default_dns_helper_path().ok_or(Error::HostNotFound)?;
                dns_process::resolve_with_helper(&helper, authority.host(), port, dns_timeout)
            };
            addresses.map_err(|_| Error::HostNotFound)?
        };
        #[cfg(not(windows))]
        let resolved: Vec<SocketAddr> = {
            let _ = (authority, port, dns_timeout, config);
            return Err(Error::HostNotFound);
        };
        let mut addresses = DefaultResolver::default().empty();
        for address in resolved {
            if addresses.len() >= MAX_DNS_ANSWERS {
                return Err(Error::HostNotFound);
            }
            addresses.push(address);
        }
        let collected: Vec<_> = addresses.iter().copied().collect();
        validate_answer_set(&collected).map_err(|_| Error::HostNotFound)?;
        // Reject a full resolver buffer: it may represent a truncated answer
        // set and could hide a private address among later DNS answers.
        if addresses.len() >= MAX_DNS_ANSWERS {
            return Err(Error::HostNotFound);
        }
        Ok(std::mem::replace(
            &mut addresses,
            DefaultResolver::default().empty(),
        ))
    }
}

#[cfg(all(windows, not(test)))]
fn default_dns_helper_path() -> Option<std::path::PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let parent = executable.parent()?;
    let adjacent = parent.join("d5_dns_helper.exe");
    if adjacent.is_file() {
        return Some(adjacent);
    }
    // Cargo integration tests place their harness under `target/<profile>/deps`
    // while the corresponding helper binary is one directory above.
    if let Some(directory) = parent.parent() {
        let cargo_helper = directory.join("d5_dns_helper.exe");
        if cargo_helper.is_file() {
            return Some(cargo_helper);
        }
    }
    // The production app also implements the helper protocol as a hidden
    // subcommand, so the exact same packaged executable can own resolver work.
    Some(executable)
}

#[cfg(windows)]
pub fn resolve_dns_locally(
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<Vec<SocketAddr>, String> {
    windows_dns::resolve(host, port, timeout)
}

pub fn preflight_xml_structure(bytes: &[u8]) -> Result<(), String> {
    xml_preflight::preflight(bytes).map_err(|error| error.0.into())
}

pub fn xml_preflight_max_input() -> usize {
    xml_preflight::MAX_INPUT
}

#[cfg(windows)]
pub fn resolve_dns_with_helper(
    path: &std::path::Path,
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<Vec<SocketAddr>, String> {
    dns_process::resolve_with_helper(path, host, port, timeout)
}

pub fn configured_agent() -> Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let config = Agent::config_builder()
        .https_only(true)
        .proxy(None)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_global(Some(GLOBAL_TIMEOUT))
        .timeout_resolve(Some(Duration::from_secs(3)))
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_recv_response(Some(Duration::from_secs(5)))
        .timeout_recv_body(Some(Duration::from_secs(10)))
        .tls_config(tls)
        .build();
    let connector = ().chain(TcpConnector::default()).chain(NativeTlsConnector::default());
    Agent::with_parts(config, connector, PinnedPublicResolver)
}

#[cfg(test)]
fn redirect_target(current: &Uri, location: &str) -> Result<Uri, FetchError> {
    redirect_target_with_port_policy(current, location, false)
}

fn redirect_target_with_port_policy(
    current: &Uri,
    location: &str,
    allow_test_port: bool,
) -> Result<Uri, FetchError> {
    let absolute_uri = location
        .parse::<Uri>()
        .ok()
        .filter(|uri| uri.scheme_str().is_some());
    let target = if let Some(location_uri) = absolute_uri {
        location_uri.to_string()
    } else if location.starts_with("//") {
        format!("https:{location}")
    } else {
        if location.contains('#') || location.contains('\\') {
            return Err(FetchError::InvalidRedirect);
        }
        let reference_text = if location.starts_with('/') {
            location.to_owned()
        } else {
            format!("/{location}")
        };
        let reference: PathAndQuery = reference_text
            .parse()
            .map_err(|_| FetchError::InvalidRedirect)?;
        let authority = current.authority().ok_or(FetchError::InvalidRedirect)?;
        let current_path = current
            .path_and_query()
            .map(|value| value.path())
            .unwrap_or("/");
        let location_path = if location.starts_with('?') {
            ""
        } else {
            reference.path()
        };
        let mut path = if location_path.is_empty() {
            current_path.to_owned()
        } else if location_path.starts_with('/') {
            location_path.to_owned()
        } else {
            let directory = current_path
                .rsplit_once('/')
                .map(|(dir, _)| dir)
                .unwrap_or("");
            format!("{directory}/{location_path}")
        };
        path = remove_dot_segments(&path);
        if let Some(query) = reference.query() {
            path.push('?');
            path.push_str(query);
        } else if location_path.is_empty() {
            if let Some(query) = current.path_and_query().and_then(|value| value.query()) {
                path.push('?');
                path.push_str(query);
            }
        }
        format!("https://{authority}{path}")
    };
    parse_https_uri_with_port_policy(&target, allow_test_port)
        .map_err(|_| FetchError::InvalidRedirect)
}

fn remove_dot_segments(path: &str) -> String {
    let trailing_slash = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    let mut segments = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            value => segments.push(value),
        }
    }
    let mut output = format!("/{}", segments.join("/"));
    if trailing_slash && !output.ends_with('/') {
        output.push('/');
    }
    output
}

pub fn bounded_body<R: Read>(reader: R, declared: Option<u64>) -> Result<Vec<u8>, FetchError> {
    bounded_body_with_limit(reader, declared, MAX_RESPONSE_BYTES)
}

fn bounded_body_with_limit<R: Read>(
    reader: R,
    declared: Option<u64>,
    max_bytes: usize,
) -> Result<Vec<u8>, FetchError> {
    if declared.is_some_and(|length| length > max_bytes as u64) {
        return Err(FetchError::ResponseTooLarge);
    }
    let mut bytes = Vec::new();
    reader
        .take((max_bytes + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| FetchError::Io(error.to_string()))?;
    if bytes.len() > max_bytes {
        return Err(FetchError::ResponseTooLarge);
    }
    Ok(bytes)
}

pub fn fetch_bounded(agent: &Agent, input: &str) -> Result<(Uri, Vec<u8>), FetchError> {
    fetch_bounded_with_policy(agent, input, GLOBAL_TIMEOUT, false)
}

/// Fetch an HTTPS resource while constraining every redirect to the original
/// host and effective port. This is used for fixed-origin list updates.
pub fn fetch_bounded_same_origin(agent: &Agent, input: &str) -> Result<(Uri, Vec<u8>), FetchError> {
    fetch_bounded_same_origin_with_limit(agent, input, MAX_RESPONSE_BYTES)
}

pub fn fetch_bounded_same_origin_with_limit(
    agent: &Agent,
    input: &str,
    max_response_bytes: usize,
) -> Result<(Uri, Vec<u8>), FetchError> {
    if max_response_bytes == 0 || max_response_bytes > 8 * 1024 * 1024 {
        return Err(FetchError::ResponseTooLarge);
    }
    fetch_bounded_with_redirect_policy(
        agent,
        input,
        GLOBAL_TIMEOUT,
        false,
        true,
        max_response_bytes,
    )
}

fn fetch_bounded_with_policy(
    agent: &Agent,
    input: &str,
    total_timeout: Duration,
    allow_test_port: bool,
) -> Result<(Uri, Vec<u8>), FetchError> {
    fetch_bounded_with_redirect_policy(
        agent,
        input,
        total_timeout,
        allow_test_port,
        false,
        MAX_RESPONSE_BYTES,
    )
}

fn fetch_bounded_with_redirect_policy(
    agent: &Agent,
    input: &str,
    total_timeout: Duration,
    allow_test_port: bool,
    same_origin_only: bool,
    max_response_bytes: usize,
) -> Result<(Uri, Vec<u8>), FetchError> {
    let initial = parse_https_uri_with_port_policy(input, allow_test_port)?;
    let mut current = initial.clone();
    let deadline = std::time::Instant::now() + total_timeout;
    for redirects in 0..=MAX_REDIRECTS {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return Err(FetchError::Http("Total refresh deadline exceeded.".into()));
        }
        let mut response = agent
            .get(current.to_string())
            .config()
            .timeout_global(Some(remaining))
            .build()
            .header("Accept-Encoding", "identity")
            .call()
            .map_err(|error| FetchError::Http(error.to_string()))?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            if redirects == MAX_REDIRECTS {
                return Err(FetchError::TooManyRedirects);
            }
            let location = response
                .headers()
                .get("Location")
                .and_then(|value| value.to_str().ok())
                .ok_or(FetchError::MissingLocation)?;
            current = redirect_target_with_port_policy(&current, location, allow_test_port)?;
            if same_origin_only && !same_origin(&initial, &current) {
                return Err(FetchError::InvalidRedirect);
            }
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(FetchError::Http(format!("HTTP {status}")));
        }
        if response
            .headers()
            .get("Content-Encoding")
            .is_some_and(|value| !value.as_bytes().eq_ignore_ascii_case(b"identity"))
        {
            return Err(FetchError::CompressedResponse);
        }
        let declared = response
            .headers()
            .get("Content-Length")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse().ok());
        let bytes = bounded_body_with_limit(
            response.body_mut().as_reader(),
            declared,
            max_response_bytes,
        )?;
        return Ok((current, bytes));
    }
    Err(FetchError::TooManyRedirects)
}

fn same_origin(left: &Uri, right: &Uri) -> bool {
    let Some(left) = left.authority() else {
        return false;
    };
    let Some(right) = right.authority() else {
        return false;
    };
    left.host().eq_ignore_ascii_case(right.host())
        && left.port_u16().unwrap_or(443) == right.port_u16().unwrap_or(443)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDto {
    pub stable_id: String,
    pub title: String,
    pub published: Option<String>,
    pub source: String,
    pub summary_text: Option<String>,
    pub summary_html_omitted: bool,
    pub article_url: Option<String>,
}

pub fn parse_xml_feed(bytes: &[u8], feed_url: &str) -> Result<(Feed, Vec<EntryDto>), FetchError> {
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(FetchError::ResponseTooLarge);
    }
    let feed = parse_after_preflight(bytes)?;
    let source = feed
        .title
        .as_ref()
        .map(|text| text.content.clone())
        .unwrap_or_default();
    let items = feed
        .entries
        .iter()
        .take(MAX_ENTRIES)
        .map(|entry| normalize_entry(entry, feed_url, &source))
        .collect();
    Ok((feed, items))
}

fn parse_after_preflight(bytes: &[u8]) -> Result<Feed, FetchError> {
    preflight_then(bytes, || {
        feed_rs::parser::parse(bytes).map_err(|error| FetchError::Parse(error.to_string()))
    })
}

fn preflight_then<T>(
    bytes: &[u8],
    parser: impl FnOnce() -> Result<T, FetchError>,
) -> Result<T, FetchError> {
    xml_preflight::preflight(bytes).map_err(|error| FetchError::Parse(error.0.into()))?;
    parser()
}

fn normalize_entry(entry: &Entry, feed_url: &str, source: &str) -> EntryDto {
    let title = entry
        .title
        .as_ref()
        .map(|text| text.content.clone())
        .unwrap_or_else(|| "Untitled entry".into());
    let published = entry
        .published
        .as_ref()
        .or(entry.updated.as_ref())
        .map(ToString::to_string);
    let article_url = entry
        .links
        .iter()
        .find(|link| link.rel.as_deref().is_none_or(|rel| rel == "alternate"))
        .map(|link| link.href.as_str())
        .and_then(|href| parse_https_uri(href).ok())
        .map(|uri| uri.to_string());
    let stable_id = if !entry.id.is_empty() && !looks_like_generated_uuid(&entry.id) {
        format!("{}|id:{}", feed_url, entry.id)
    } else if let Some(url) = &article_url {
        format!("{}|link:{}", feed_url, url)
    } else {
        format!("{}|fallback:{}|{:?}", feed_url, title.trim(), published)
    };
    let mut summary_html_omitted = false;
    let summary_text = entry.summary.as_ref().and_then(|summary| {
        if summary.content_type.as_str() == "text/plain" {
            Some(truncate_utf8(&summary.content, MAX_SUMMARY_BYTES))
        } else {
            summary_html_omitted = true;
            None
        }
    });
    EntryDto {
        stable_id,
        title,
        published,
        source: source.to_owned(),
        summary_text,
        summary_html_omitted,
        article_url,
    }
}

fn looks_like_generated_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 36
        && [8, 13, 18, 23]
            .into_iter()
            .all(|index| bytes[index] == b'-')
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| [8, 13, 18, 23].contains(&index) || byte.is_ascii_hexdigit())
}

fn truncate_utf8(value: &str, max_bytes: usize) -> String {
    let mut end = value.len().min(max_bytes);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
}

type Job = Box<dyn FnOnce() + Send + 'static>;
struct QueuedJob {
    id: usize,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
    run: Job,
}
enum Message {
    Run(QueuedJob),
    Stop,
}

/// Fixed-size worker pool with bounded queue. Failed submissions are rejected
/// instead of creating more threads. In-flight HTTP work has a global deadline.
pub struct BoundedWorkers {
    sender: mpsc::SyncSender<Message>,
    workers: Vec<JoinHandle<()>>,
    cancellations: Arc<
        Mutex<std::collections::HashMap<usize, std::sync::Weak<std::sync::atomic::AtomicBool>>>,
    >,
    next_job_id: AtomicUsize,
}

impl BoundedWorkers {
    pub fn new(count: usize, queue_capacity: usize) -> Self {
        assert!(count > 0 && queue_capacity > 0);
        let (sender, receiver) = mpsc::sync_channel::<Message>(queue_capacity);
        let receiver = Arc::new(Mutex::new(receiver));
        let cancellations = Arc::new(Mutex::new(std::collections::HashMap::new()));
        let workers = (0..count)
            .map(|_| {
                let receiver = Arc::clone(&receiver);
                let cancellations = Arc::clone(&cancellations);
                thread::spawn(move || {
                    loop {
                        let message = receiver.lock().expect("worker queue poisoned").recv();
                        match message {
                            Ok(Message::Run(job)) => {
                                cancellations
                                    .lock()
                                    .expect("cancellation registry poisoned")
                                    .remove(&job.id);
                                if !job.cancelled.load(Ordering::Acquire) {
                                    (job.run)();
                                }
                            }
                            Ok(Message::Stop) | Err(_) => break,
                        }
                    }
                })
            })
            .collect();
        Self {
            sender,
            workers,
            cancellations,
            next_job_id: AtomicUsize::new(1),
        }
    }

    pub fn try_execute(
        &self,
        job: impl FnOnce() + Send + 'static,
    ) -> Result<WorkHandle, FetchError> {
        let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let id = self.next_job_id.fetch_add(1, Ordering::Relaxed);
        self.cancellations
            .lock()
            .expect("cancellation registry poisoned")
            .insert(id, Arc::downgrade(&cancelled));
        if self
            .sender
            .try_send(Message::Run(QueuedJob {
                id,
                cancelled: Arc::clone(&cancelled),
                run: Box::new(job),
            }))
            .is_err()
        {
            self.cancellations
                .lock()
                .expect("cancellation registry poisoned")
                .remove(&id);
            return Err(FetchError::Io("Refresh queue is full.".into()));
        }
        Ok(WorkHandle(cancelled))
    }

    pub fn worker_count(&self) -> usize {
        self.workers.len()
    }
}

pub fn feed_refresh_pool() -> BoundedWorkers {
    BoundedWorkers::new(MAX_CONCURRENT_REFRESHES, REFRESH_QUEUE_CAPACITY)
}

#[derive(Clone)]
pub struct WorkHandle(Arc<std::sync::atomic::AtomicBool>);

impl WorkHandle {
    /// Cancels a job if it has not started. Running OS resolution is not
    /// interrupted by this token; the isolated DNS process owns that boundary.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
}

impl BoundedWorkers {
    /// The production-shaped spike path: every feed fetch and parse is queued
    /// through this fixed pool. Results are sent to a caller-owned channel.
    pub fn try_fetch(
        &self,
        agent: Agent,
        url: String,
        results: mpsc::Sender<Result<(Uri, Feed, Vec<EntryDto>), FetchError>>,
    ) -> Result<WorkHandle, FetchError> {
        self.try_execute(move || {
            let result = fetch_bounded(&agent, &url).and_then(|(uri, bytes)| {
                parse_xml_feed(&bytes, &uri.to_string()).map(|(feed, entries)| (uri, feed, entries))
            });
            let _ = results.send(result);
        })
    }
}

impl Drop for BoundedWorkers {
    fn drop(&mut self) {
        let cancellations = self
            .cancellations
            .lock()
            .expect("cancellation registry poisoned");
        for cancellation in cancellations.values().filter_map(std::sync::Weak::upgrade) {
            cancellation.store(true, Ordering::Release);
        }
        drop(cancellations);
        for _ in 0..self.workers.len() {
            let _ = self.sender.send(Message::Stop);
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::net::Ipv6Addr;
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;
    use ureq::tls::Certificate;
    use ureq::unversioned::transport::ConnectionDetails;

    struct HttpsFixture {
        child: Child,
        directory: PathBuf,
        port: u16,
        root_der: Vec<u8>,
        closed: bool,
    }

    impl HttpsFixture {
        fn start() -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let tag = format!("polydeck-d5-1b-{}-{nonce}", std::process::id());
            let directory = std::env::temp_dir().join(tag);
            fs::create_dir_all(&directory).unwrap();
            let server_source =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/https_server.cs");
            let server_exe = directory.join("https_server.exe");
            let compiler = PathBuf::from(std::env::var_os("WINDIR").expect("WINDIR"))
                .join("Microsoft.NET/Framework64/v4.0.30319/csc.exe");
            let compiled = Command::new(compiler)
                .arg("/nologo")
                .arg(format!("/out:{}", server_exe.display()))
                .arg("https_server.cs")
                .current_dir(server_source.parent().expect("fixture source directory"))
                .output()
                .expect(
                    "compile the isolated local TLS fixture with the installed Windows compiler",
                );
            assert!(
                compiled.status.success(),
                "local TLS fixture compile failed: {}",
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&compiled.stdout),
                    String::from_utf8_lossy(&compiled.stderr)
                )
            );
            let child = Command::new(server_exe)
                .arg(&directory)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("start isolated local TLS fixture executable");
            let start = Instant::now();
            let mut child = child;
            loop {
                let port_path = directory.join("port.txt");
                let cert_path = directory.join("root.der");
                if port_path.exists() && cert_path.exists() {
                    let port = fs::read_to_string(port_path)
                        .unwrap()
                        .trim()
                        .parse()
                        .unwrap();
                    let root_der = fs::read(cert_path).unwrap();
                    return Self {
                        child,
                        directory,
                        port,
                        root_der,
                        closed: false,
                    };
                }
                if let Some(status) = child.try_wait().unwrap() {
                    panic!("local TLS fixture exited before ready: {status}");
                }
                assert!(
                    start.elapsed() < Duration::from_secs(10),
                    "local TLS fixture startup timed out"
                );
                thread::sleep(Duration::from_millis(25));
            }
        }

        fn url(&self, host: &str, path: &str) -> String {
            format!("https://{host}:{}{path}", self.port)
        }

        fn requests(&self) -> String {
            fs::read_to_string(self.directory.join("requests.log")).unwrap_or_default()
        }

        fn stop_gracefully(&mut self) -> (std::process::ExitStatus, String, PathBuf) {
            let _ = fs::write(self.directory.join("stop"), b"stop");
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end {
                if self.child.try_wait().ok().flatten().is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            let status = self.child.try_wait().expect("fixture process wait");
            let cleanup = fs::read_to_string(self.directory.join("key-cleanup.txt"))
                .unwrap_or_else(|_| "missing".into());
            let directory = self.directory.clone();
            if status.is_some() {
                self.closed = true;
                let _ = fs::remove_dir_all(&self.directory);
            }
            (
                status.expect("fixture exits after stop signal"),
                cleanup,
                directory,
            )
        }

        fn diagnostics(&mut self) -> String {
            thread::sleep(Duration::from_millis(150));
            format!(
                "requests={} server={} child_status={:?}",
                self.requests(),
                fs::read_to_string(self.directory.join("server-error.log")).unwrap_or_default(),
                self.child.try_wait().ok().flatten()
            )
        }
    }

    impl Drop for HttpsFixture {
        fn drop(&mut self) {
            if self.closed {
                return;
            }
            let _ = fs::write(self.directory.join("stop"), b"stop");
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end {
                if self.child.try_wait().ok().flatten().is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            if self.child.try_wait().ok().flatten().is_none() {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
            let _ = fs::remove_dir_all(&self.directory);
        }
    }

    #[derive(Debug, Clone)]
    struct FixtureResolver {
        address: SocketAddr,
        calls: Arc<AtomicUsize>,
    }

    impl Resolver for FixtureResolver {
        fn resolve(
            &self,
            uri: &Uri,
            _: &Config,
            _: NextTimeout,
        ) -> Result<ResolvedSocketAddrs, Error> {
            if !matches!(uri.host(), Some("feed.test" | "wrong.test")) {
                return Err(Error::HostNotFound);
            }
            self.calls.fetch_add(1, Ordering::SeqCst);
            let mut answers = DefaultResolver::default().empty();
            answers.push(self.address);
            Ok(answers)
        }
    }

    #[derive(Debug, Clone)]
    struct HelperFixtureResolver {
        helper: PathBuf,
        fixture_port: u16,
        calls: Arc<AtomicUsize>,
    }

    impl Resolver for HelperFixtureResolver {
        fn resolve(
            &self,
            uri: &Uri,
            _: &Config,
            _: NextTimeout,
        ) -> Result<ResolvedSocketAddrs, Error> {
            if uri.host() != Some("feed.test") {
                return Err(Error::HostNotFound);
            }
            self.calls.fetch_add(1, Ordering::SeqCst);
            // Test-only local fixture mapping: the child performs real Windows
            // DNS for localhost, then the harness binds that validated loopback
            // IP to its own ephemeral TLS fixture port. Production policy is
            // unchanged and rejects every loopback answer.
            let resolved = super::dns_process::resolve_with_helper(
                &self.helper,
                "localhost",
                443,
                Duration::from_secs(3),
            )
            .map_err(|_| Error::HostNotFound)?;
            let ip = resolved
                .iter()
                .find(|address| address.ip() == IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
                .map(|address| address.ip())
                .ok_or(Error::HostNotFound)?;
            let mut result = DefaultResolver::default().empty();
            result.push(SocketAddr::new(ip, self.fixture_port));
            Ok(result)
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct PeerRecord {
        host: String,
        addresses: Vec<SocketAddr>,
    }

    #[derive(Debug, Clone)]
    struct PeerRecorder(Arc<Mutex<Vec<PeerRecord>>>);

    impl Connector for PeerRecorder {
        type Out = ();

        fn connect(
            &self,
            details: &ConnectionDetails,
            _: Option<()>,
        ) -> Result<Option<Self::Out>, Error> {
            self.0.lock().unwrap().push(PeerRecord {
                host: details.uri.host().unwrap_or_default().to_owned(),
                addresses: details.addrs.iter().copied().collect(),
            });
            Ok(None)
        }
    }

    fn fixture_agent(
        fixture: &HttpsFixture,
        trusted: bool,
        record: Arc<Mutex<Vec<PeerRecord>>>,
        calls: Arc<AtomicUsize>,
    ) -> Agent {
        fixture_agent_parts(fixture.port, &fixture.root_der, trusted, record, calls)
    }

    fn fixture_agent_parts(
        port: u16,
        root_der: &[u8],
        trusted: bool,
        record: Arc<Mutex<Vec<PeerRecord>>>,
        calls: Arc<AtomicUsize>,
    ) -> Agent {
        let resolver = FixtureResolver {
            address: SocketAddr::from(([127, 0, 0, 1], port)),
            calls,
        };
        fixture_agent_parts_with_resolver(root_der, trusted, record, resolver)
    }

    fn fixture_agent_parts_with_resolver<R: Resolver + Clone + 'static>(
        root_der: &[u8],
        trusted: bool,
        record: Arc<Mutex<Vec<PeerRecord>>>,
        resolver: R,
    ) -> Agent {
        let root_certs = if trusted {
            let der: &'static [u8] = Box::leak(root_der.to_vec().into_boxed_slice());
            RootCerts::new_with_certs(&[Certificate::from_der(der)])
        } else {
            RootCerts::PlatformVerifier
        };
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(root_certs)
            .build();
        let config = Agent::config_builder()
            .https_only(true)
            .proxy(None)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            .timeout_resolve(Some(Duration::from_secs(2)))
            .timeout_connect(Some(Duration::from_secs(2)))
            .timeout_recv_response(Some(Duration::from_secs(2)))
            .timeout_recv_body(Some(Duration::from_secs(2)))
            .tls_config(tls)
            .build();
        let connector =
            ().chain(PeerRecorder(record))
                .chain(TcpConnector::default())
                .chain(NativeTlsConnector::default());
        Agent::with_parts(config, connector, resolver)
    }

    #[test]
    fn exact_dependencies_are_wired_to_https_platform_tls_and_no_proxy() {
        let agent = configured_agent();
        assert!(agent.config().https_only());
        assert!(agent.config().proxy().is_none());
        assert_eq!(agent.config().max_redirects(), 0);
        assert_eq!(
            agent.config().tls_config().provider(),
            TlsProvider::NativeTls
        );
        assert!(matches!(
            agent.config().tls_config().root_certs(),
            RootCerts::PlatformVerifier
        ));
    }

    #[test]
    fn rejects_local_and_special_destinations_for_v4_and_v6() {
        for address in [
            "0.1.2.3".parse::<IpAddr>().unwrap(),
            "10.0.0.1".parse().unwrap(),
            "100.64.1.1".parse().unwrap(),
            "127.0.0.1".parse().unwrap(),
            "169.254.1.1".parse().unwrap(),
            "172.16.0.1".parse().unwrap(),
            "192.0.2.1".parse().unwrap(),
            "192.31.196.1".parse().unwrap(),
            "192.52.193.1".parse().unwrap(),
            "192.168.0.1".parse().unwrap(),
            "192.175.48.1".parse().unwrap(),
            "198.18.0.1".parse().unwrap(),
            "198.51.100.1".parse().unwrap(),
            "203.0.113.1".parse().unwrap(),
            "224.0.0.1".parse().unwrap(),
            "255.255.255.255".parse().unwrap(),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            "fc00::1".parse().unwrap(),
            "fe80::1".parse().unwrap(),
            "2001:db8::1".parse().unwrap(),
            "2001:1::1".parse().unwrap(),
            "2001:2::1".parse().unwrap(),
            "2001:4:112::1".parse().unwrap(),
            "2001:10::1".parse().unwrap(),
            "2001:20::1".parse().unwrap(),
            "2001:30::1".parse().unwrap(),
            "2002::1".parse().unwrap(),
            "2620:4f:8000::1".parse().unwrap(),
            "3fff::1".parse().unwrap(),
            "3fff:fff::1".parse().unwrap(),
            "::ffff:127.0.0.1".parse().unwrap(),
        ] {
            assert!(!is_public_destination(address), "{address} must be denied");
        }
        assert!(is_public_destination("8.8.8.8".parse().unwrap()));
        assert!(is_public_destination(
            "2606:4700:4700::1111".parse().unwrap()
        ));
        assert!(is_public_destination("2001:200::1".parse().unwrap()));
        assert!(is_public_destination("3fff:1000::1".parse().unwrap()));
    }

    #[test]
    fn rejects_mixed_public_private_and_oversized_dns_answer_sets() {
        assert!(
            validate_answer_set(&[
                SocketAddr::from(([8, 8, 8, 8], 443)),
                SocketAddr::from(([127, 0, 0, 1], 443)),
            ])
            .is_err()
        );
        assert!(validate_answer_set(&[]).is_err());
        let too_many = (0..16)
            .map(|n| SocketAddr::from(([8, 8, 8, 8], 443 + n)))
            .collect::<Vec<_>>();
        assert!(validate_answer_set(&too_many).is_err());
    }

    #[test]
    fn url_policy_requires_https_no_userinfo_and_default_port() {
        assert!(parse_https_uri("http://example.com/").is_err());
        assert!(parse_https_uri("https://user@example.com/").is_err());
        assert!(parse_https_uri("https://example.com:8443/").is_err());
        assert!(parse_https_uri("https://127.0.0.1/").is_err());
        assert!(parse_https_uri("https://example.com/feed.xml").is_ok());
    }

    #[test]
    fn bounded_body_rejects_declared_and_actual_oversize() {
        assert_eq!(
            bounded_body(&b"hello"[..], Some(5)).unwrap(),
            b"hello".to_vec()
        );
        assert_eq!(
            bounded_body(&b""[..], Some((MAX_RESPONSE_BYTES + 1) as u64)),
            Err(FetchError::ResponseTooLarge)
        );
        let oversized = vec![b'x'; MAX_RESPONSE_BYTES + 1];
        assert_eq!(
            bounded_body(oversized.as_slice(), None),
            Err(FetchError::ResponseTooLarge)
        );
    }

    #[test]
    fn parser_normalizes_rss_and_atom_without_exposing_html() {
        let rss = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Example</title><item><title>Unicode 東京</title><guid>item-1</guid><pubDate>Mon, 06 Dec 2026 12:00:00 GMT</pubDate><description><![CDATA[plain summary]]></description><link>https://example.com/a</link></item></channel></rss>"#;
        let (_, entries) = parse_xml_feed(rss.as_bytes(), "https://example.com/feed.xml").unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].stable_id.ends_with("|id:item-1"));
        assert_eq!(entries[0].title, "Unicode 東京");
        assert!(entries[0].summary_text.is_none());
        assert!(entries[0].summary_html_omitted);

        let atom = br#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><title>Atom</title><entry><title type="html">&lt;em&gt;unsafe HTML&lt;/em&gt;</title><id>atom-id</id><summary type="html">&lt;script&gt;bad()&lt;/script&gt;</summary><link href="https://example.com/a" rel="alternate"/><updated>2026-12-06T12:00:00Z</updated></entry><entry><title>Plain summary</title><id>atom-id-2</id><summary type="text">short excerpt</summary></entry></feed>"#;
        let (_, entries) = parse_xml_feed(atom, "https://example.com/atom.xml").unwrap();
        assert_eq!(entries[0].title, "<em>unsafe HTML</em>");
        assert!(entries[0].summary_html_omitted);
        assert!(entries[0].summary_text.is_none());
        assert_eq!(
            entries[0].article_url.as_deref(),
            Some("https://example.com/a")
        );
        assert_eq!(entries[1].summary_text.as_deref(), Some("short excerpt"));
    }

    #[test]
    fn parser_rejects_json_malformed_and_oversized_xml() {
        assert!(
            parse_xml_feed(
                br#"{"version":"https://jsonfeed.org/version/1"}"#,
                "https://example.com/feed"
            )
            .is_err()
        );
        assert!(parse_xml_feed(b"<rss><channel>", "https://example.com/feed").is_err());
        let dtd = br#"<!DOCTYPE rss [<!ENTITY x "expanded">]><rss version="2.0"><channel><title>&x;</title></channel></rss>"#;
        let result = parse_xml_feed(dtd, "https://example.com/feed");
        if let Ok((feed, _)) = result {
            assert!(!feed.title.unwrap().content.contains("expanded"));
        }
        let oversized = vec![b' '; MAX_RESPONSE_BYTES + 1];
        assert_eq!(
            parse_xml_feed(&oversized, "https://example.com/feed").unwrap_err(),
            FetchError::ResponseTooLarge
        );
    }

    #[test]
    fn structural_rejection_happens_before_feed_rs_is_called() {
        let invoked = std::cell::Cell::new(false);
        let xml = format!(
            "<rss><channel><title>{}</title></channel></rss>",
            "x".repeat(xml_preflight::MAX_FIELD_TEXT + 1)
        );
        let result = preflight_then(xml.as_bytes(), || {
            invoked.set(true);
            Ok(())
        });
        assert!(result.is_err());
        assert!(!invoked.get());
    }

    #[test]
    fn stable_entry_id_falls_back_to_validated_link_then_content_tuple() {
        let xml = br#"<rss version="2.0"><channel><title>Feed</title><item><title>Link</title><link>https://example.com/link</link></item><item><title>Fallback</title></item></channel></rss>"#;
        let (_, entries) = parse_xml_feed(xml, "https://example.com/feed").unwrap();
        assert!(entries[0].stable_id.contains("|id:"));
        assert!(entries[1].stable_id.contains("|fallback:Fallback|None"));
        let (_, repeated) = parse_xml_feed(xml, "https://example.com/feed").unwrap();
        assert_eq!(entries[0].stable_id, repeated[0].stable_id);
        assert_eq!(entries[1].stable_id, repeated[1].stable_id);
    }

    #[test]
    fn worker_pool_caps_workers_and_bounds_queue() {
        let workers = BoundedWorkers::new(1, 1);
        assert_eq!(workers.worker_count(), 1);
        let active = Arc::new(AtomicUsize::new(0));
        let max_seen = Arc::new(AtomicUsize::new(0));
        let (started_tx, started_rx) = mpsc::channel();
        let release = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        for _ in 0..1 {
            let active = Arc::clone(&active);
            let max_seen = Arc::clone(&max_seen);
            let release = Arc::clone(&release);
            let started_tx = started_tx.clone();
            workers
                .try_execute(move || {
                    let count = active.fetch_add(1, Ordering::SeqCst) + 1;
                    max_seen.fetch_max(count, Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    let (lock, cvar) = &*release;
                    let mut ready = lock.lock().unwrap();
                    while !*ready {
                        ready = cvar.wait(ready).unwrap();
                    }
                    active.fetch_sub(1, Ordering::SeqCst);
                })
                .unwrap();
        }
        drop(started_tx);
        let _ = started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        workers.try_execute(|| {}).unwrap();
        assert!(workers.try_execute(|| {}).is_err());
        {
            let (lock, cvar) = &*release;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
        drop(started_rx);
        assert!(max_seen.load(Ordering::SeqCst) <= 2);
    }

    #[test]
    fn worker_pool_runs_no_more_than_two_jobs_at_once() {
        let workers = BoundedWorkers::new(2, 4);
        let active = Arc::new(AtomicUsize::new(0));
        let max_seen = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let release = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let (started_tx, started_rx) = mpsc::channel();
        for _ in 0..4 {
            let active = Arc::clone(&active);
            let max_seen = Arc::clone(&max_seen);
            let completed = Arc::clone(&completed);
            let release = Arc::clone(&release);
            let started_tx = started_tx.clone();
            workers
                .try_execute(move || {
                    let count = active.fetch_add(1, Ordering::SeqCst) + 1;
                    max_seen.fetch_max(count, Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    let (lock, cvar) = &*release;
                    let mut ready = lock.lock().unwrap();
                    while !*ready {
                        ready = cvar.wait(ready).unwrap();
                    }
                    active.fetch_sub(1, Ordering::SeqCst);
                    completed.fetch_add(1, Ordering::SeqCst);
                })
                .unwrap();
        }
        drop(started_tx);
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(max_seen.load(Ordering::SeqCst), 2);
        let shutdown = thread::spawn(move || drop(workers));
        thread::sleep(Duration::from_millis(50));
        {
            let (lock, cvar) = &*release;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
        shutdown.join().unwrap();
        assert_eq!(completed.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn worker_pool_shutdown_joins_pending_bounded_work() {
        let workers = BoundedWorkers::new(1, 1);
        let release = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let (started_tx, started_rx) = mpsc::channel();
        let job_release = Arc::clone(&release);
        workers
            .try_execute(move || {
                started_tx.send(()).unwrap();
                let (lock, cvar) = &*job_release;
                let mut ready = lock.lock().unwrap();
                while !*ready {
                    ready = cvar.wait(ready).unwrap();
                }
            })
            .unwrap();
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        workers.try_execute(|| {}).unwrap();
        let (dropped_tx, dropped_rx) = mpsc::channel();
        let shutdown = thread::spawn(move || {
            drop(workers);
            dropped_tx.send(()).unwrap();
        });
        assert!(dropped_rx.recv_timeout(Duration::from_millis(100)).is_err());
        {
            let (lock, cvar) = &*release;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
        dropped_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        shutdown.join().unwrap();
    }

    #[test]
    fn queued_work_can_be_cancelled_and_is_skipped() {
        let workers = BoundedWorkers::new(1, 2);
        let release = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let (started_tx, started_rx) = mpsc::channel();
        let first_release = Arc::clone(&release);
        workers
            .try_execute(move || {
                started_tx.send(()).unwrap();
                let (lock, cvar) = &*first_release;
                let mut ready = lock.lock().unwrap();
                while !*ready {
                    ready = cvar.wait(ready).unwrap();
                }
            })
            .unwrap();
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let ran = Arc::new(AtomicUsize::new(0));
        let ran_job = Arc::clone(&ran);
        let queued = workers
            .try_execute(move || {
                ran_job.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();
        queued.cancel();
        {
            let (lock, cvar) = &*release;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
        drop(workers);
        assert_eq!(ran.load(Ordering::SeqCst), 0);
    }

    #[cfg(windows)]
    #[test]
    fn windows_async_resolver_repeats_hosts_resolution_without_helper_threads() {
        for _ in 0..10 {
            let start = Instant::now();
            let answers = super::windows_dns::resolve("localhost", 443, Duration::from_secs(3))
                .expect("Windows asynchronous resolver handles localhost");
            assert!(!answers.is_empty());
            assert!(
                answers.iter().all(|address| address.ip().is_loopback()),
                "localhost results stay local"
            );
            assert!(start.elapsed() < Duration::from_secs(3));
        }
    }

    #[test]
    fn fetch_requires_absolute_redirect_and_rejects_non_https_redirect() {
        let current = parse_https_uri("https://example.com/feed").unwrap();
        assert!(redirect_target(&current, "http://example.com/feed2").is_err());
        assert!(redirect_target(&current, "https://127.0.0.1/private").is_err());
        assert_eq!(
            redirect_target(&current, "/relative").unwrap().to_string(),
            "https://example.com/relative"
        );
        assert_eq!(
            redirect_target(&current, "next").unwrap().to_string(),
            "https://example.com/next"
        );
        assert_eq!(
            redirect_target(&current, "../next").unwrap().to_string(),
            "https://example.com/next"
        );
        assert_eq!(
            redirect_target(&current, "?page=2").unwrap().to_string(),
            "https://example.com/feed?page=2"
        );
        assert!(redirect_target(&current, "https://example.org/feed").is_ok());
    }

    #[test]
    fn controlled_https_connection_uses_validated_socket_and_original_tls_name() {
        let mut fixture = HttpsFixture::start();
        let records = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::new(AtomicUsize::new(0));
        let agent = fixture_agent(&fixture, true, Arc::clone(&records), Arc::clone(&calls));
        let (uri, body) = fetch_bounded_with_policy(
            &agent,
            &fixture.url("feed.test", "/ok"),
            Duration::from_secs(3),
            true,
        )
        .unwrap_or_else(|error| panic!("HTTPS fetch failed: {error:?}; {}", fixture.diagnostics()));
        assert_eq!(body, b"fixture-ok");
        assert_eq!(uri.host(), Some("feed.test"));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "one resolver invocation; no resolver fallback"
        );
        let records = records.lock().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].host, "feed.test");
        assert_eq!(
            records[0].addresses,
            vec![SocketAddr::from(([127, 0, 0, 1], fixture.port))]
        );
        assert!(
            fixture
                .requests()
                .contains(&format!("|feed.test:{}", fixture.port)),
            "HTTP Host header must preserve origin hostname"
        );
    }

    #[test]
    fn controlled_https_rejects_wrong_hostname_and_untrusted_certificate() {
        let fixture = HttpsFixture::start();
        let records = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::new(AtomicUsize::new(0));
        let trusted = fixture_agent(&fixture, true, Arc::clone(&records), Arc::clone(&calls));
        assert!(
            fetch_bounded_with_policy(
                &trusted,
                &fixture.url("wrong.test", "/ok"),
                Duration::from_secs(3),
                true
            )
            .is_err()
        );
        let untrusted = fixture_agent(&fixture, false, Arc::clone(&records), Arc::clone(&calls));
        assert!(
            fetch_bounded_with_policy(
                &untrusted,
                &fixture.url("feed.test", "/ok"),
                Duration::from_secs(3),
                true
            )
            .is_err()
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(records.lock().unwrap().len(), 2);
    }

    #[test]
    fn controlled_https_redirects_revalidate_and_reject_downgrade_and_loops() {
        let fixture = HttpsFixture::start();
        let records = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::new(AtomicUsize::new(0));
        let agent = fixture_agent(&fixture, true, Arc::clone(&records), Arc::clone(&calls));
        for path in [
            "/redirect-relative",
            "/redirect-query",
            "/redirect-absolute",
        ] {
            assert_eq!(
                fetch_bounded_with_policy(
                    &agent,
                    &fixture.url("feed.test", path),
                    Duration::from_secs(3),
                    true
                )
                .unwrap()
                .1,
                b"fixture-ok"
            );
        }
        assert_eq!(
            fetch_bounded_with_redirect_policy(
                &agent,
                &fixture.url("feed.test", "/redirect-absolute"),
                Duration::from_secs(3),
                true,
                true,
                MAX_RESPONSE_BYTES,
            )
            .unwrap()
            .1,
            b"fixture-ok",
            "fixed-origin fetch accepts a same-host redirect"
        );
        assert!(
            fetch_bounded_with_policy(
                &agent,
                &fixture.url("feed.test", "/redirect-downgrade"),
                Duration::from_secs(3),
                true
            )
            .is_err()
        );
        assert!(
            fetch_bounded_with_policy(
                &agent,
                &fixture.url("feed.test", "/loop0"),
                Duration::from_secs(3),
                true
            )
            .is_err()
        );
        assert!(
            fetch_bounded_with_policy(
                &agent,
                &fixture.url("feed.test", "/redirect-private"),
                Duration::from_secs(3),
                true
            )
            .is_err()
        );
        let loop_hops = fixture
            .requests()
            .lines()
            .filter(|line| line.contains("GET /loop"))
            .count();
        assert_eq!(loop_hops, MAX_REDIRECTS + 1);
        assert!(
            calls.load(Ordering::SeqCst) >= 8,
            "each accepted redirect hop must resolve again"
        );
        assert!(records.lock().unwrap().iter().all(
            |record| record.addresses == vec![SocketAddr::from(([127, 0, 0, 1], fixture.port))]
        ));
    }

    #[test]
    fn controlled_https_enforces_deadlines_body_limits_and_encoding_policy() {
        let fixture = HttpsFixture::start();
        let records = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::new(AtomicUsize::new(0));
        let agent = fixture_agent(&fixture, true, records, calls);
        for (path, cap) in [
            ("/slow-header", Duration::from_millis(200)),
            ("/slow-body", Duration::from_millis(300)),
        ] {
            let start = Instant::now();
            assert!(
                fetch_bounded_with_policy(&agent, &fixture.url("feed.test", path), cap, true)
                    .is_err()
            );
            assert!(
                start.elapsed() < Duration::from_secs(1),
                "total deadline is shared across all request phases"
            );
        }
        let start = Instant::now();
        assert!(
            fetch_bounded_with_policy(
                &agent,
                &fixture.url("feed.test", "/slow-redirect-1"),
                Duration::from_millis(250),
                true
            )
            .is_err()
        );
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "redirect hops share one aggregate deadline"
        );
        assert!(
            fetch_bounded_with_policy(
                &agent,
                &fixture.url("feed.test", "/short-body"),
                Duration::from_secs(2),
                true
            )
            .is_err()
        );
        assert_eq!(
            fetch_bounded_with_policy(
                &agent,
                &fixture.url("feed.test", "/long-body"),
                Duration::from_secs(2),
                true
            )
            .unwrap()
            .1,
            b"12345"
        );
        assert_eq!(
            fetch_bounded_with_policy(
                &agent,
                &fixture.url("feed.test", "/compressed"),
                Duration::from_secs(2),
                true
            )
            .unwrap_err(),
            FetchError::CompressedResponse
        );
        assert_eq!(
            fetch_bounded_with_policy(
                &agent,
                &fixture.url("feed.test", "/chunked-large"),
                Duration::from_secs(3),
                true
            )
            .unwrap_err(),
            FetchError::ResponseTooLarge
        );
    }

    #[test]
    fn proxy_environment_child_uses_direct_transport() {
        if std::env::var_os("POLYDECK_PROXY_PROBE").is_none() {
            return;
        }
        let port: u16 = std::env::var("POLYDECK_PROXY_PORT")
            .unwrap()
            .parse()
            .unwrap();
        let root_der = fs::read(std::env::var_os("POLYDECK_PROXY_CERT").unwrap()).unwrap();
        let agent = fixture_agent_parts(
            port,
            &root_der,
            true,
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
        );
        let result = fetch_bounded_with_policy(
            &agent,
            &format!("https://feed.test:{port}/ok"),
            Duration::from_secs(3),
            true,
        );
        assert!(
            result.is_ok(),
            "configured direct connector must ignore proxy variables: {result:?}"
        );
    }

    #[test]
    fn configured_agent_ignores_process_proxy_environment() {
        let fixture = HttpsFixture::start();
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::proxy_environment_child_uses_direct_transport",
                "--nocapture",
            ])
            .env("POLYDECK_PROXY_PROBE", "1")
            .env("POLYDECK_PROXY_PORT", fixture.port.to_string())
            .env("POLYDECK_PROXY_CERT", fixture.directory.join("root.der"))
            .env("HTTPS_PROXY", "http://127.0.0.1:1")
            .env("HTTP_PROXY", "http://127.0.0.1:1")
            .env("ALL_PROXY", "http://127.0.0.1:1")
            .env("https_proxy", "http://127.0.0.1:1")
            .env("http_proxy", "http://127.0.0.1:1")
            .env("all_proxy", "http://127.0.0.1:1")
            .env("NO_PROXY", "")
            .env("no_proxy", "")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "invalid child proxy environment unexpectedly affected direct TLS: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(fixture.requests().contains("GET /ok HTTP/1.1|feed.test:"));
    }

    #[test]
    fn bounded_worker_executes_the_https_fetch_and_parser_path() {
        let mut fixture = HttpsFixture::start();
        let record = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::new(AtomicUsize::new(0));
        let helper = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("d5_dns_helper.exe");
        assert!(
            helper.is_file(),
            "Cargo-built DNS helper exists beside test profile"
        );
        let resolver = HelperFixtureResolver {
            helper,
            fixture_port: fixture.port,
            calls: Arc::clone(&calls),
        };
        let agent = fixture_agent_parts_with_resolver(
            &fixture.root_der,
            true,
            Arc::clone(&record),
            resolver,
        );
        let workers = feed_refresh_pool();
        let (result_tx, result_rx) = mpsc::channel();
        workers
            .try_fetch(agent, "https://feed.test/feed".to_owned(), result_tx)
            .unwrap();
        let (uri, feed, entries) = result_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        assert_eq!(uri.host(), Some("feed.test"));
        assert_eq!(feed.title.unwrap().content, "Fixture feed");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Entry one");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            record.lock().unwrap()[0].addresses[0].ip(),
            IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
        );
        assert_eq!(record.lock().unwrap()[0].host, "feed.test");
        assert_eq!(record.lock().unwrap()[0].addresses[0].port(), fixture.port);
        drop(workers);
        fixture.stop_gracefully();
    }

    #[test]
    fn local_https_fixture_releases_process_key_and_temp_data() {
        let mut fixture = HttpsFixture::start();
        let (status, key_cleanup, directory) = fixture.stop_gracefully();
        assert!(status.success(), "fixture should stop normally: {status}");
        assert_eq!(key_cleanup, "deleted");
        assert!(
            !directory.exists(),
            "fixture directory should be removed after process exit"
        );
    }

    #[test]
    fn resolver_returns_only_the_validated_socket_set_to_connector() {
        let resolver = PinnedPublicResolver;
        let config = Agent::config_builder().proxy(None).build();
        let uri: Uri = "https://8.8.8.8/".parse().unwrap();
        let start = Instant::now();
        let result = resolver.resolve(&uri, &config, NextTimeout::default());
        assert!(
            result.is_ok(),
            "literal public IP resolves without external DNS"
        );
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}
