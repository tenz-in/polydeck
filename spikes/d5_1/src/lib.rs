//! Disposable D5.1-only feed/network harness. This crate is deliberately not
//! referenced from the production application or its Cargo workspace.

use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use feed_rs::model::{Entry, Feed};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{Connector, NativeTlsConnector, NextTimeout, TcpConnector};
use ureq::{Agent, Error};

pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 200;
pub const MAX_SUMMARY_BYTES: usize = 4 * 1024;
pub const MAX_REDIRECTS: usize = 5;
pub const MAX_DNS_ANSWERS: usize = 15;
pub const GLOBAL_TIMEOUT: Duration = Duration::from_secs(15);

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
    let uri: Uri = value.parse().map_err(|_| FetchError::InvalidUrl)?;
    if uri.scheme_str() != Some("https") {
        return Err(FetchError::InvalidUrl);
    }
    let authority = uri.authority().ok_or(FetchError::InvalidUrl)?;
    if authority.as_str().contains('@')
        || authority.host().is_empty()
        || authority.port_u16().is_some_and(|port| port != 443)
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
                || (a == 192 && b == 88 && c == 99)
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
            let documentation = s[0] == 0x2001 && s[1] == 0x0db8;
            let transition_6to4 = s[0] == 0x2002;
            global_unicast && !documentation && !transition_6to4 && !ip.is_multicast()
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
        let mut addresses = DefaultResolver::default().resolve(uri, config, timeout)?;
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

fn redirect_target(current: &Uri, location: &str) -> Result<Uri, FetchError> {
    // Only absolute HTTPS Location values are accepted in this spike. Relative
    // redirect support is a known compatibility limitation pending URL-parser
    // dependency review. Every accepted target is independently revalidated.
    let next = parse_https_uri(location).map_err(|_| FetchError::InvalidRedirect)?;
    if current.host() == next.host() && current.port_u16() == next.port_u16() {
        return Ok(next);
    }
    Ok(next)
}

pub fn bounded_body<R: Read>(reader: R, declared: Option<u64>) -> Result<Vec<u8>, FetchError> {
    if declared.is_some_and(|length| length > MAX_RESPONSE_BYTES as u64) {
        return Err(FetchError::ResponseTooLarge);
    }
    let mut bytes = Vec::new();
    reader
        .take((MAX_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| FetchError::Io(error.to_string()))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(FetchError::ResponseTooLarge);
    }
    Ok(bytes)
}

pub fn fetch_bounded(agent: &Agent, input: &str) -> Result<(Uri, Vec<u8>), FetchError> {
    let mut current = parse_https_uri(input)?;
    let deadline = std::time::Instant::now() + GLOBAL_TIMEOUT;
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
            current = redirect_target(&current, location)?;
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
        let bytes = bounded_body(response.body_mut().as_reader(), declared)?;
        return Ok((current, bytes));
    }
    Err(FetchError::TooManyRedirects)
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
    let first = bytes
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace());
    if first != Some(b'<') {
        return Err(FetchError::Parse("Only RSS/Atom XML is accepted.".into()));
    }
    let feed =
        feed_rs::parser::parse(bytes).map_err(|error| FetchError::Parse(error.to_string()))?;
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
enum Message {
    Run(Job),
    Stop,
}

/// Fixed-size worker pool with bounded queue. Failed submissions are rejected
/// instead of creating more threads. In-flight HTTP work has a global deadline.
pub struct BoundedWorkers {
    sender: mpsc::SyncSender<Message>,
    workers: Vec<JoinHandle<()>>,
}

impl BoundedWorkers {
    pub fn new(count: usize, queue_capacity: usize) -> Self {
        assert!(count > 0 && queue_capacity > 0);
        let (sender, receiver) = mpsc::sync_channel::<Message>(queue_capacity);
        let receiver = Arc::new(Mutex::new(receiver));
        let workers = (0..count)
            .map(|_| {
                let receiver = Arc::clone(&receiver);
                thread::spawn(move || {
                    loop {
                        let message = receiver.lock().expect("worker queue poisoned").recv();
                        match message {
                            Ok(Message::Run(job)) => job(),
                            Ok(Message::Stop) | Err(_) => break,
                        }
                    }
                })
            })
            .collect();
        Self { sender, workers }
    }

    pub fn try_execute(&self, job: impl FnOnce() + Send + 'static) -> Result<(), FetchError> {
        self.sender
            .try_send(Message::Run(Box::new(job)))
            .map_err(|_| FetchError::Io("Refresh queue is full.".into()))
    }

    pub fn worker_count(&self) -> usize {
        self.workers.len()
    }
}

impl Drop for BoundedWorkers {
    fn drop(&mut self) {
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
    use std::net::Ipv6Addr;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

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
            "192.168.0.1".parse().unwrap(),
            "198.18.0.1".parse().unwrap(),
            "198.51.100.1".parse().unwrap(),
            "203.0.113.1".parse().unwrap(),
            "224.0.0.1".parse().unwrap(),
            "255.255.255.255".parse().unwrap(),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            "fc00::1".parse().unwrap(),
            "fe80::1".parse().unwrap(),
            "2001:db8::1".parse().unwrap(),
            "::ffff:127.0.0.1".parse().unwrap(),
        ] {
            assert!(!is_public_destination(address), "{address} must be denied");
        }
        assert!(is_public_destination("8.8.8.8".parse().unwrap()));
        assert!(is_public_destination(
            "2606:4700:4700::1111".parse().unwrap()
        ));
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
        {
            let (lock, cvar) = &*release;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
        drop(workers);
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(completed.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn fetch_requires_absolute_redirect_and_rejects_non_https_redirect() {
        let current = parse_https_uri("https://example.com/feed").unwrap();
        assert!(redirect_target(&current, "http://example.com/feed2").is_err());
        assert!(redirect_target(&current, "https://127.0.0.1/private").is_err());
        assert!(redirect_target(&current, "/relative").is_err());
        assert!(redirect_target(&current, "https://example.org/feed").is_ok());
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
