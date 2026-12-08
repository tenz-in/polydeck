//! Local, network-only request filtering. This module never logs request URLs,
//! headers, cookies, page bodies or rule-match details.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, OnceLock, RwLock, Weak,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
    time::Instant,
};

use adblock::{
    Engine,
    lists::{FilterSet, ParseOptions, RuleTypes},
    request::Request,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use url::Url;

use crate::workspace::FilterPreferences;

const EASYLIST: &[u8] = include_bytes!("../resources/filter_lists/easylist.txt");
const EASYPRIVACY: &[u8] = include_bytes!("../resources/filter_lists/easyprivacy.txt");
const EASYLIST_SHA256: &str = "00978917cf730f4a3051ff919df06d1b159e3732df7c31480811e79d17f12dc1";
const EASYPRIVACY_SHA256: &str = "0e7de6c69640549a1740c7185351f69ff12e24a0fdbf4a6a992585297beedb3b";
const SNAPSHOT_MAX_BYTES: usize = 4 * 1024 * 1024;

static GLOBAL: OnceLock<Arc<FilterRuntime>> = OnceLock::new();

pub struct FilterRuntime {
    preferences: RwLock<FilterPreferences>,
    engines: RwLock<Option<Arc<CompiledEngines>>>,
    policies: Mutex<HashMap<String, Weak<AtomicU8>>>,
    metrics: FilterMetrics,
}

pub(crate) struct CompiledEngines {
    ads: Engine,
    trackers: Engine,
}

#[derive(Default)]
struct FilterMetrics {
    checked: AtomicU64,
    blocked_ads: AtomicU64,
    blocked_trackers: AtomicU64,
    exceptions: AtomicU64,
    matcher_ns: AtomicU64,
    matcher_max_ns: AtomicU64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterMetricsSnapshot {
    checked: u64,
    blocked_ads: u64,
    blocked_trackers: u64,
    exceptions: u64,
    matcher_ns: u64,
    matcher_max_ns: u64,
}

impl FilterRuntime {
    fn new() -> Self {
        Self {
            preferences: RwLock::new(FilterPreferences::default()),
            engines: RwLock::new(None),
            policies: Mutex::new(HashMap::new()),
            metrics: FilterMetrics::default(),
        }
    }

    pub fn set_preferences(&self, preferences: FilterPreferences) -> Result<(), String> {
        validate_preferences(&preferences)?;
        *self
            .preferences
            .write()
            .map_err(|_| "Filtering settings are unavailable.")? = preferences;
        Ok(())
    }

    pub fn preferences(&self) -> FilterPreferences {
        self.preferences
            .read()
            .map(|preferences| preferences.clone())
            .unwrap_or_default()
    }

    pub fn install_engines(&self, engines: CompiledEngines) -> Result<(), String> {
        *self
            .engines
            .write()
            .map_err(|_| "Filter engine is unavailable.")? = Some(Arc::new(engines));
        Ok(())
    }

    pub fn has_engines(&self) -> bool {
        self.engines.read().is_ok_and(|engines| engines.is_some())
    }

    pub fn register_view(&self, view_label: &str, policy: &str) -> Result<Arc<AtomicU8>, String> {
        let value = policy_code(policy).ok_or("Unknown column filtering policy.")?;
        let policy = Arc::new(AtomicU8::new(value));
        self.policies
            .lock()
            .map_err(|_| "Filter policy registry is unavailable.")?
            .insert(view_label.to_owned(), Arc::downgrade(&policy));
        Ok(policy)
    }

    pub fn set_view_policy(&self, view_label: &str, policy: &str) -> Result<(), String> {
        let value = policy_code(policy).ok_or("Unknown column filtering policy.")?;
        let policies = self
            .policies
            .lock()
            .map_err(|_| "Filter policy registry is unavailable.")?;
        let Some(policy) = policies.get(view_label).and_then(Weak::upgrade) else {
            return Err("The column view is not active.".into());
        };
        policy.store(value, Ordering::Release);
        Ok(())
    }

    pub fn unregister_view(&self, view_label: &str) {
        if let Ok(mut policies) = self.policies.lock() {
            policies.remove(view_label);
        }
    }

    /// Evaluate only validated HTTP(S) request/source URLs and a known WebView2
    /// resource type. Any uncertain context fails open.
    pub fn should_block(
        &self,
        column_id: &str,
        request_url: &str,
        source_url: &str,
        resource_type: &str,
        method: &str,
    ) -> bool {
        let Some(request_origin) = validated_http_url(request_url) else {
            return false;
        };
        let Some(source) = validated_http_url(source_url) else {
            return false;
        };
        if source.host_str() == Some("tauri.localhost")
            || request_origin.host_str() == Some("tauri.localhost")
        {
            return false;
        }
        if !matches!(
            resource_type,
            "document"
                | "image"
                | "stylesheet"
                | "script"
                | "font"
                | "media"
                | "xmlhttprequest"
                | "subdocument"
                | "object"
                | "ping"
                | "websocket"
        ) {
            return false;
        }
        let preferences = self.preferences();
        let policy = self
            .policies
            .lock()
            .ok()
            .and_then(|policies| policies.get(column_id).and_then(Weak::upgrade))
            .map(|policy| policy.load(Ordering::Acquire))
            .unwrap_or(0);
        if policy == 2 {
            return false;
        }
        let force_enabled = policy == 1;
        let ads_enabled = force_enabled || preferences.block_ads;
        let trackers_enabled = force_enabled || preferences.block_trackers;
        if !ads_enabled && !trackers_enabled {
            return false;
        }
        if preferences
            .site_exceptions
            .iter()
            .any(|origin| source.origin().ascii_serialization() == *origin)
        {
            self.metrics.exceptions.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let Ok(engines) = self.engines.read() else {
            return false;
        };
        let Some(engines) = engines.as_ref() else {
            return false;
        };
        let started = Instant::now();
        let blocked_ads = ads_enabled
            && Request::new(request_url, source_url, resource_type, method)
                .is_ok_and(|request| engines.ads.check_network_request(&request).should_block());
        let blocked_trackers = trackers_enabled
            && Request::new(request_url, source_url, resource_type, method).is_ok_and(|request| {
                engines
                    .trackers
                    .check_network_request(&request)
                    .should_block()
            });
        let elapsed = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        self.metrics.checked.fetch_add(1, Ordering::Relaxed);
        self.metrics
            .matcher_ns
            .fetch_add(elapsed, Ordering::Relaxed);
        self.metrics
            .matcher_max_ns
            .fetch_max(elapsed, Ordering::Relaxed);
        if blocked_ads {
            self.metrics.blocked_ads.fetch_add(1, Ordering::Relaxed);
        }
        if blocked_trackers {
            self.metrics
                .blocked_trackers
                .fetch_add(1, Ordering::Relaxed);
        }
        blocked_ads || blocked_trackers
    }

    pub fn metrics(&self) -> FilterMetricsSnapshot {
        FilterMetricsSnapshot {
            checked: self.metrics.checked.load(Ordering::Relaxed),
            blocked_ads: self.metrics.blocked_ads.load(Ordering::Relaxed),
            blocked_trackers: self.metrics.blocked_trackers.load(Ordering::Relaxed),
            exceptions: self.metrics.exceptions.load(Ordering::Relaxed),
            matcher_ns: self.metrics.matcher_ns.load(Ordering::Relaxed),
            matcher_max_ns: self.metrics.matcher_max_ns.load(Ordering::Relaxed),
        }
    }
}

pub fn global() -> Arc<FilterRuntime> {
    GLOBAL
        .get_or_init(|| Arc::new(FilterRuntime::new()))
        .clone()
}

pub fn compile_engines() -> Result<CompiledEngines, String> {
    let easylist = verified_list(
        "EasyList",
        EASYLIST,
        EASYLIST_SHA256,
        "202612080935",
        "52f28469625ce6378005af595cd8afbecfbd0b56",
    )?;
    let easyprivacy = verified_list(
        "EasyPrivacy",
        EASYPRIVACY,
        EASYPRIVACY_SHA256,
        "202612080935",
        "52f28469625ce6378005af595cd8afbecfbd0b56",
    )?;
    Ok(CompiledEngines {
        ads: engine_for_list(easylist),
        trackers: engine_for_list(easyprivacy),
    })
}

fn engine_for_list(text: &str) -> Engine {
    let mut set = FilterSet::new(false);
    set.add_filter_list(
        text.to_owned(),
        ParseOptions {
            rule_types: RuleTypes::NetworkOnly,
            ..ParseOptions::default()
        },
    );
    Engine::new_with_filter_set(set)
}

fn verified_list<'a>(
    name: &str,
    bytes: &'a [u8],
    expected_hash: &str,
    version: &str,
    commit: &str,
) -> Result<&'a str, String> {
    if bytes.len() > SNAPSHOT_MAX_BYTES {
        return Err(format!(
            "The pinned {name} snapshot exceeds its size limit."
        ));
    }
    let actual_hash = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if actual_hash != expected_hash {
        return Err(format!("The pinned {name} snapshot hash does not match."));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| format!("The pinned {name} snapshot is not valid UTF-8."))?;
    if !text.starts_with("[Adblock Plus ")
        || !text.contains(&format!("! Version: {version}"))
        || !text.contains(&format!("! Commit: {commit}"))
        || !text.contains(&format!("! Title: {name}"))
    {
        return Err(format!("The pinned {name} snapshot metadata is invalid."));
    }
    Ok(text)
}

pub fn validate_preferences(preferences: &FilterPreferences) -> Result<(), String> {
    if preferences.site_exceptions.len() > 256 {
        return Err("At most 256 exact-origin exceptions are supported.".into());
    }
    let mut unique = std::collections::HashSet::new();
    for value in &preferences.site_exceptions {
        let Some(origin) = canonical_origin(value) else {
            return Err("Site exceptions must be exact HTTP(S) origins without paths.".into());
        };
        if origin != *value || !unique.insert(origin) {
            return Err("Site exceptions must be canonical and unique.".into());
        }
    }
    Ok(())
}

pub fn canonical_origin(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || url.host_str() == Some("tauri.localhost")
        || !url.username().is_empty()
        || url.password().is_some()
        || (url.path() != "/" && !url.path().is_empty())
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let origin = url.origin().ascii_serialization();
    (origin != "null").then_some(origin)
}

fn validated_http_url(value: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

fn policy_code(value: &str) -> Option<u8> {
    match value {
        "inherit" => Some(0),
        "enabled" => Some(1),
        "disabled" => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_snapshot_hashes_and_provenance_are_pinned() {
        assert!(
            verified_list(
                "EasyList",
                EASYLIST,
                EASYLIST_SHA256,
                "202612080935",
                "52f28469625ce6378005af595cd8afbecfbd0b56"
            )
            .is_ok()
        );
        assert!(
            verified_list(
                "EasyPrivacy",
                EASYPRIVACY,
                EASYPRIVACY_SHA256,
                "202612080935",
                "52f28469625ce6378005af595cd8afbecfbd0b56"
            )
            .is_ok()
        );
        let mut corrupt = EASYLIST.to_vec();
        corrupt[0] = b'X';
        assert!(
            verified_list(
                "EasyList",
                &corrupt,
                EASYLIST_SHA256,
                "202612080935",
                "52f28469625ce6378005af595cd8afbecfbd0b56"
            )
            .is_err()
        );
    }

    #[test]
    fn exact_origin_exceptions_reject_paths_credentials_and_duplicates() {
        assert_eq!(
            canonical_origin("https://example.com/"),
            Some("https://example.com".into())
        );
        assert!(canonical_origin("https://user@example.com").is_none());
        assert!(canonical_origin("https://example.com/path").is_none());
        let preferences = FilterPreferences {
            block_ads: true,
            block_trackers: false,
            site_exceptions: vec!["https://example.com".into()],
        };
        assert!(validate_preferences(&preferences).is_ok());
        let mut invalid = preferences;
        invalid.site_exceptions.push("https://example.com".into());
        assert!(validate_preferences(&invalid).is_err());
    }

    #[test]
    fn rules_load_network_only_and_decisions_fail_open_when_disabled() {
        let runtime = FilterRuntime::new();
        let policy = runtime.register_view("view-a", "inherit").unwrap();
        runtime
            .set_preferences(FilterPreferences::default())
            .unwrap();
        assert!(!runtime.should_block(
            "view-a",
            "https://ads.example.invalid/common/ad.js",
            "https://example.invalid/",
            "script",
            "GET"
        ));
        policy.store(1, Ordering::Release);
        assert!(!runtime.should_block(
            "view-a",
            "https://ads.example.invalid/common/ad.js",
            "https://example.invalid/",
            "unknown",
            "GET"
        ));
    }

    #[test]
    fn shipped_list_engine_matches_synthetic_known_rules_and_separates_lists() {
        let engines = compile_engines().expect("verified filter lists compile");
        let ad = Request::new(
            "https://ads.example.invalid/common/ad.js",
            "https://example.invalid/",
            "script",
            "GET",
        )
        .unwrap();
        assert!(engines.ads.check_network_request(&ad).should_block());
        let tracker = Request::new(
            "https://metrics.example.invalid/analytics/analytics.js",
            "https://example.invalid/",
            "script",
            "GET",
        )
        .unwrap();
        assert!(
            engines
                .trackers
                .check_network_request(&tracker)
                .should_block()
        );
    }

    #[test]
    fn runtime_applies_global_policy_column_override_and_exact_origin_exception() {
        let runtime = FilterRuntime::new();
        runtime
            .install_engines(compile_engines().expect("pinned snapshots compile"))
            .unwrap();
        let _policy = runtime.register_view("view-a", "inherit").unwrap();
        let request = "https://ads.example.invalid/common/ad.js";
        let source = "https://example.invalid/";
        runtime
            .set_preferences(FilterPreferences {
                block_ads: true,
                block_trackers: false,
                site_exceptions: Vec::new(),
            })
            .unwrap();
        assert!(runtime.should_block("view-a", request, source, "script", "GET"));
        assert!(!runtime.should_block("view-a", request, source, "unknown", "GET"));
        assert!(!runtime.should_block("view-a", request, "about:blank", "script", "GET"));
        runtime
            .set_preferences(FilterPreferences {
                block_ads: true,
                block_trackers: false,
                site_exceptions: vec!["https://example.invalid".into()],
            })
            .unwrap();
        assert!(!runtime.should_block("view-a", request, source, "script", "GET"));
        runtime
            .set_preferences(FilterPreferences::default())
            .unwrap();
        runtime.set_view_policy("view-a", "enabled").unwrap();
        assert!(runtime.should_block("view-a", request, source, "script", "GET"));
        runtime.set_view_policy("view-a", "disabled").unwrap();
        assert!(!runtime.should_block("view-a", request, source, "script", "GET"));
    }

    #[test]
    fn report_bounded_engine_build_and_match_baseline() {
        #[cfg(windows)]
        fn memory() -> Option<(usize, usize)> {
            use windows_sys::Win32::System::{
                ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
                Threading::GetCurrentProcess,
            };
            let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
            counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let ok = unsafe {
                GetProcessMemoryInfo(
                    GetCurrentProcess(),
                    &mut counters as *mut _ as *mut _,
                    counters.cb,
                )
            };
            (ok != 0).then_some((counters.WorkingSetSize, counters.PrivateUsage))
        }

        let before = memory();
        let build_started = Instant::now();
        let runtime = FilterRuntime::new();
        runtime
            .install_engines(compile_engines().expect("pinned snapshots compile"))
            .unwrap();
        let build_ns = build_started.elapsed().as_nanos() as u64;
        let after = memory();
        runtime
            .set_preferences(FilterPreferences {
                block_ads: true,
                block_trackers: true,
                site_exceptions: Vec::new(),
            })
            .unwrap();
        runtime.register_view("bench-view", "inherit").unwrap();
        let requests = [
            ("https://ads.example.invalid/common/ad.js", "script"),
            (
                "https://metrics.example.invalid/analytics/analytics.js",
                "script",
            ),
        ];
        let mut samples = Vec::with_capacity(2048);
        let run_started = Instant::now();
        let mut blocked = 0u64;
        for index in 0..2048 {
            let (url, context) = requests[index % requests.len()];
            let started = Instant::now();
            blocked += u64::from(runtime.should_block(
                "bench-view",
                url,
                "https://example.invalid/",
                context,
                "GET",
            ));
            samples.push(started.elapsed().as_nanos() as u64);
        }
        let total_ns = run_started.elapsed().as_nanos() as u64;
        samples.sort_unstable();
        let p50 = samples[samples.len() / 2];
        let p95 = samples[(samples.len() * 95 / 100).min(samples.len() - 1)];
        let max = *samples.last().unwrap_or(&0);
        let memory_delta = before.zip(after).map(|(before, after)| {
            (
                after.0.saturating_sub(before.0),
                after.1.saturating_sub(before.1),
            )
        });
        println!(
            "F5_2A_ENGINE_BASELINE build_ms={} request_count={} blocked={} matcher_p50_us={} matcher_p95_us={} matcher_max_us={} throughput_req_s={} working_set_delta_bytes={} private_commit_delta_bytes={}",
            build_ns / 1_000_000,
            samples.len(),
            blocked,
            p50 / 1_000,
            p95 / 1_000,
            max / 1_000,
            (samples.len() as u128 * 1_000_000_000 / total_ns.max(1) as u128),
            memory_delta.map(|value| value.0).unwrap_or(0),
            memory_delta.map(|value| value.1).unwrap_or(0),
        );
        assert_eq!(blocked, 2048);
        assert!(p95 < 10_000_000, "matcher sample p95 exceeded 10 ms");
    }
}
