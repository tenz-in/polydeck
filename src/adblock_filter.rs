//! Local network filtering and bounded cosmetic CSS selection. This module
//! never logs request URLs, headers, cookies, page bodies or rule-match details.

use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    sync::{
        Arc, Mutex, OnceLock, RwLock, Weak,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use adblock::{
    Engine,
    lists::{FilterSet, ParseOptions, RuleTypes},
    request::Request,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::workspace::FilterPreferences;

const EASYLIST: &[u8] = include_bytes!("../resources/filter_lists/easylist.txt");
const EASYPRIVACY: &[u8] = include_bytes!("../resources/filter_lists/easyprivacy.txt");
const EASYLIST_SHA256: &str = "00978917cf730f4a3051ff919df06d1b159e3732df7c31480811e79d17f12dc1";
const EASYPRIVACY_SHA256: &str = "0e7de6c69640549a1740c7185351f69ff12e24a0fdbf4a6a992585297beedb3b";
const SNAPSHOT_MAX_BYTES: usize = 4 * 1024 * 1024;
const EASYLIST_URL: &str = "https://easylist.to/easylist/easylist.txt";
const EASYPRIVACY_URL: &str = "https://easylist.to/easylist/easyprivacy.txt";
const LIST_CACHE_DIR: &str = "filter-lists";
const MANIFEST_NAME: &str = "current.json";
const LATENCY_BUCKETS: usize = 16;
// Bounds for CSS generated from filter-list selectors. Candidate-count or
// aggregate-output overflow fails open for the document. Unsupported
// individual selectors are omitted as whole rules, never truncated.
const COSMETIC_MAX_SELECTORS: usize = 512;
const COSMETIC_MAX_SELECTOR_BYTES: usize = 2 * 1024;
const COSMETIC_MAX_STYLESHEET_BYTES: usize = 64 * 1024;
const REDDIT_APP_PROMO_CSS: &str = include_str!("../resources/reddit_app_promo.css");
const COSMETIC_STYLE_ID: &str = "polydeck-filtered-elements";
const AUTO_UPDATE_INTERVAL_SECONDS: u64 = 24 * 60 * 60;

pub(crate) fn cosmetic_style_id() -> &'static str {
    COSMETIC_STYLE_ID
}
static UPDATE_LOCK: Mutex<()> = Mutex::new(());
static ENGINE_INSTALL_LOCK: Mutex<()> = Mutex::new(());
static AUTO_UPDATE_NOTIFIER: OnceLock<Mutex<Option<Sender<()>>>> = OnceLock::new();

static GLOBAL: OnceLock<Arc<FilterRuntime>> = OnceLock::new();

pub struct FilterRuntime {
    preferences: RwLock<FilterPreferences>,
    engines: RwLock<Option<Arc<CompiledEngines>>>,
    policies: Mutex<HashMap<String, Weak<AtomicU8>>>,
    metrics: FilterMetrics,
}

pub struct CallbackTimer {
    runtime: Arc<FilterRuntime>,
    started: Instant,
}

impl Drop for CallbackTimer {
    fn drop(&mut self) {
        self.runtime
            .record_callback_duration(self.started.elapsed());
    }
}

pub(crate) struct CompiledEngines {
    ads: Engine,
    trackers: Engine,
    ads_cosmetic: Engine,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ListGeneration {
    generation: String,
    version: String,
    upstream_commit: String,
    updated_unix_seconds: u64,
    easylist_sha256: String,
    easyprivacy_sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ListManifest {
    schema_version: u8,
    updated_unix_seconds: u64,
    current: ListGeneration,
    #[serde(default)]
    previous: Option<ListGeneration>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterListStatus {
    source: &'static str,
    version: String,
    upstream_commit: String,
    updated_unix_seconds: Option<u64>,
    is_bundled_fallback: bool,
}

#[derive(Default)]
struct FilterMetrics {
    checked: AtomicU64,
    blocked_ads: AtomicU64,
    blocked_trackers: AtomicU64,
    exceptions: AtomicU64,
    matcher_ns: AtomicU64,
    matcher_max_ns: AtomicU64,
    matcher_buckets: [AtomicU64; LATENCY_BUCKETS],
    callback_count: AtomicU64,
    callback_ns: AtomicU64,
    callback_max_ns: AtomicU64,
    callback_buckets: [AtomicU64; LATENCY_BUCKETS],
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
    callback_count: u64,
    callback_ns: u64,
    callback_max_ns: u64,
    matcher_latency_buckets: [u64; LATENCY_BUCKETS],
    callback_latency_buckets: [u64; LATENCY_BUCKETS],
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
        self.metrics.matcher_buckets[latency_bucket(elapsed)].fetch_add(1, Ordering::Relaxed);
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

    /// Build a bounded stylesheet from EasyList's hide selectors only.
    /// Procedural rules, scriptlets, page-derived selectors, and CSS
    /// declarations from filter-list data are deliberately never used.
    pub fn cosmetic_stylesheet_for(&self, column_id: &str, document_url: &str) -> Option<String> {
        let document = validated_cosmetic_document_url(document_url)?;
        let preferences = self.preferences();
        let policy = self
            .policies
            .lock()
            .ok()
            .and_then(|policies| policies.get(column_id).and_then(Weak::upgrade))
            .map(|policy| policy.load(Ordering::Acquire))
            .unwrap_or(0);
        if policy == 2 || (policy != 1 && !preferences.block_ads) {
            return None;
        }
        let origin = document.origin().ascii_serialization();
        if preferences
            .site_exceptions
            .iter()
            .any(|item| item == &origin)
        {
            return None;
        }
        let engines = self.engines.read().ok()?;
        let engines = engines.as_ref()?;
        let resources = engines.ads_cosmetic.url_cosmetic_resources(document_url);
        let is_reddit = document
            .host_str()
            .is_some_and(|host| host == "reddit.com" || host.ends_with(".reddit.com"));
        let mut stylesheet =
            build_cosmetic_stylesheet(resources.hide_selectors).unwrap_or_default();
        if is_reddit {
            stylesheet.push_str(REDDIT_APP_PROMO_CSS);
            if stylesheet.len() > COSMETIC_MAX_STYLESHEET_BYTES {
                return None;
            }
        }
        (!stylesheet.is_empty()).then_some(stylesheet)
    }

    pub fn metrics(&self) -> FilterMetricsSnapshot {
        FilterMetricsSnapshot {
            checked: self.metrics.checked.load(Ordering::Relaxed),
            blocked_ads: self.metrics.blocked_ads.load(Ordering::Relaxed),
            blocked_trackers: self.metrics.blocked_trackers.load(Ordering::Relaxed),
            exceptions: self.metrics.exceptions.load(Ordering::Relaxed),
            matcher_ns: self.metrics.matcher_ns.load(Ordering::Relaxed),
            matcher_max_ns: self.metrics.matcher_max_ns.load(Ordering::Relaxed),
            callback_count: self.metrics.callback_count.load(Ordering::Relaxed),
            callback_ns: self.metrics.callback_ns.load(Ordering::Relaxed),
            callback_max_ns: self.metrics.callback_max_ns.load(Ordering::Relaxed),
            matcher_latency_buckets: std::array::from_fn(|index| {
                self.metrics.matcher_buckets[index].load(Ordering::Relaxed)
            }),
            callback_latency_buckets: std::array::from_fn(|index| {
                self.metrics.callback_buckets[index].load(Ordering::Relaxed)
            }),
        }
    }

    pub fn record_callback_duration(&self, elapsed: std::time::Duration) {
        let nanos = elapsed.as_nanos().min(u64::MAX as u128) as u64;
        self.metrics.callback_count.fetch_add(1, Ordering::Relaxed);
        self.metrics.callback_ns.fetch_add(nanos, Ordering::Relaxed);
        self.metrics
            .callback_max_ns
            .fetch_max(nanos, Ordering::Relaxed);
        self.metrics.callback_buckets[latency_bucket(nanos)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn callback_timer(self: &Arc<Self>) -> CallbackTimer {
        CallbackTimer {
            runtime: self.clone(),
            started: Instant::now(),
        }
    }
}

fn latency_bucket(nanos: u64) -> usize {
    if nanos <= 1_000 {
        return 0;
    }
    (64 - (nanos / 1_000).leading_zeros() as usize)
        .saturating_sub(1)
        .min(LATENCY_BUCKETS - 1)
}

pub fn global() -> Arc<FilterRuntime> {
    GLOBAL
        .get_or_init(|| Arc::new(FilterRuntime::new()))
        .clone()
}

#[cfg(test)]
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
    Ok(engines_from_text(easylist, easyprivacy))
}

fn engines_from_text(easylist: &str, easyprivacy: &str) -> CompiledEngines {
    CompiledEngines {
        ads: engine_for_list(easylist),
        trackers: engine_for_list(easyprivacy),
        ads_cosmetic: cosmetic_engine_for_list(easylist),
    }
}

fn validate_remote_list<'a>(
    name: &str,
    bytes: &'a [u8],
) -> Result<(String, String, &'a str), String> {
    if bytes.is_empty() || bytes.len() > SNAPSHOT_MAX_BYTES {
        return Err(format!("The downloaded {name} list has an invalid size."));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| format!("The downloaded {name} list is not valid UTF-8."))?;
    if !text.starts_with("[Adblock Plus ") {
        return Err(format!("The downloaded {name} list has an unknown format."));
    }
    let metadata = |field: &str| -> Option<&str> {
        text.lines()
            .take(32)
            .find_map(|line| line.strip_prefix(field))
            .map(str::trim)
    };
    if metadata("! Title: ") != Some(name) {
        return Err(format!("The downloaded {name} list title is invalid."));
    }
    let version = metadata("! Version: ")
        .filter(|value| {
            !value.is_empty() && value.len() <= 32 && value.bytes().all(|b| b.is_ascii_digit())
        })
        .ok_or_else(|| format!("The downloaded {name} list version is invalid."))?;
    let commit = metadata("! Commit: ")
        .filter(|value| value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| format!("The downloaded {name} list commit is invalid."))?;
    Ok((version.to_owned(), commit.to_ascii_lowercase(), text))
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn compile_configured_engines(
    config_path: &Path,
) -> Result<(CompiledEngines, FilterListStatus), String> {
    if let Some(root) = config_path.parent() {
        if let Some(manifest) = read_manifest(&root.join(LIST_CACHE_DIR).join(MANIFEST_NAME)) {
            for generation in [Some(&manifest.current), manifest.previous.as_ref()]
                .into_iter()
                .flatten()
            {
                if let Some((easylist, easyprivacy)) = read_generation(root, generation) {
                    if let (
                        Ok((version_a, commit_a, easylist)),
                        Ok((version_p, commit_p, easyprivacy)),
                    ) = (
                        validate_remote_list("EasyList", &easylist),
                        validate_remote_list("EasyPrivacy", &easyprivacy),
                    ) {
                        if version_a == version_p
                            && commit_a == commit_p
                            && version_a == generation.version
                            && commit_a == generation.upstream_commit
                            && sha256_hex(easylist.as_bytes()) == generation.easylist_sha256
                            && sha256_hex(easyprivacy.as_bytes()) == generation.easyprivacy_sha256
                            && sha256_hex(
                                format!(
                                    "{}:{}",
                                    generation.easylist_sha256, generation.easyprivacy_sha256
                                )
                                .as_bytes(),
                            ) == generation.generation
                        {
                            let status = FilterListStatus {
                                source: "official EasyList HTTPS service",
                                version: version_a,
                                upstream_commit: commit_a,
                                updated_unix_seconds: Some(generation.updated_unix_seconds),
                                is_bundled_fallback: false,
                            };
                            return Ok((engines_from_text(easylist, easyprivacy), status));
                        }
                    }
                }
            }
        }
    }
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
    Ok((
        engines_from_text(easylist, easyprivacy),
        FilterListStatus {
            source: "bundled fallback",
            version: "202612080935".into(),
            upstream_commit: "52f28469625ce6378005af595cd8afbecfbd0b56".into(),
            updated_unix_seconds: None,
            is_bundled_fallback: true,
        },
    ))
}

pub fn filter_list_status(config_path: &Path) -> FilterListStatus {
    compile_status(config_path).unwrap_or_else(|| FilterListStatus {
        source: "bundled fallback",
        version: "202612080935".into(),
        upstream_commit: "52f28469625ce6378005af595cd8afbecfbd0b56".into(),
        updated_unix_seconds: None,
        is_bundled_fallback: true,
    })
}

fn compile_status(config_path: &Path) -> Option<FilterListStatus> {
    let root = config_path.parent()?;
    let manifest = read_manifest(&root.join(LIST_CACHE_DIR).join(MANIFEST_NAME))?;
    for generation in [Some(&manifest.current), manifest.previous.as_ref()]
        .into_iter()
        .flatten()
    {
        let Some((easylist, easyprivacy)) = read_generation(root, generation) else {
            continue;
        };
        let (Ok((version_a, commit_a, _)), Ok((version_p, commit_p, _))) = (
            validate_remote_list("EasyList", &easylist),
            validate_remote_list("EasyPrivacy", &easyprivacy),
        ) else {
            continue;
        };
        let expected_generation = sha256_hex(
            format!(
                "{}:{}",
                generation.easylist_sha256, generation.easyprivacy_sha256
            )
            .as_bytes(),
        );
        if version_a != version_p
            || commit_a != commit_p
            || version_a != generation.version
            || commit_a != generation.upstream_commit
            || sha256_hex(&easylist) != generation.easylist_sha256
            || sha256_hex(&easyprivacy) != generation.easyprivacy_sha256
            || expected_generation != generation.generation
        {
            continue;
        }
        return Some(FilterListStatus {
            source: "official EasyList HTTPS service",
            version: version_a,
            upstream_commit: commit_a,
            updated_unix_seconds: Some(generation.updated_unix_seconds),
            is_bundled_fallback: false,
        });
    }
    None
}

fn read_manifest(path: &Path) -> Option<ListManifest> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() > 16 * 1024 {
        return None;
    }
    let manifest: ListManifest = serde_json::from_slice(&bytes).ok()?;
    (manifest.schema_version == 1 && valid_hash(&manifest.current.generation)).then_some(manifest)
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn read_generation(root: &Path, metadata: &ListGeneration) -> Option<(Vec<u8>, Vec<u8>)> {
    if !valid_hash(&metadata.generation)
        || !valid_hash(&metadata.easylist_sha256)
        || !valid_hash(&metadata.easyprivacy_sha256)
    {
        return None;
    }
    let directory = root
        .join(LIST_CACHE_DIR)
        .join("versions")
        .join(&metadata.generation);
    let read = |name: &str| -> Option<Vec<u8>> {
        let bytes = fs::read(directory.join(name)).ok()?;
        (bytes.len() <= SNAPSHOT_MAX_BYTES).then_some(bytes)
    };
    Some((read("easylist.txt")?, read("easyprivacy.txt")?))
}

pub fn update_filter_lists(config_path: &Path) -> Result<FilterListStatus, String> {
    let _guard = update_guard()?;
    let agent = d5_rss::configured_agent();
    let (_, easylist) =
        d5_rss::fetch_bounded_same_origin_with_limit(&agent, EASYLIST_URL, SNAPSHOT_MAX_BYTES)
            .map_err(|error| format!("EasyList update failed: {error:?}"))?;
    let (_, easyprivacy) =
        d5_rss::fetch_bounded_same_origin_with_limit(&agent, EASYPRIVACY_URL, SNAPSHOT_MAX_BYTES)
            .map_err(|error| format!("EasyPrivacy update failed: {error:?}"))?;
    let (version_a, commit_a, text_a) = validate_remote_list("EasyList", &easylist)?;
    let (version_p, commit_p, text_p) = validate_remote_list("EasyPrivacy", &easyprivacy)?;
    if version_a != version_p || commit_a != commit_p {
        return Err("The two downloaded lists do not identify the same upstream release.".into());
    }
    let engines = engines_from_text(text_a, text_p);
    let root = config_path
        .parent()
        .ok_or("Configuration directory is unavailable.")?;
    let list_root = root.join(LIST_CACHE_DIR);
    let versions = list_root.join("versions");
    fs::create_dir_all(&versions).map_err(|error| error.to_string())?;
    let easylist_sha256 = sha256_hex(&easylist);
    let easyprivacy_sha256 = sha256_hex(&easyprivacy);
    let generation = sha256_hex(format!("{easylist_sha256}:{easyprivacy_sha256}").as_bytes());
    let current_path = list_root.join(MANIFEST_NAME);
    let previous_manifest_bytes = fs::read(&current_path).ok();
    let previous = read_manifest(&current_path).map(|manifest| manifest.current);
    let updated_unix_seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let generation_meta = ListGeneration {
        generation: generation.clone(),
        version: version_a.clone(),
        upstream_commit: commit_a.clone(),
        updated_unix_seconds,
        easylist_sha256,
        easyprivacy_sha256,
    };
    write_generation(&versions, &generation, &easylist, &easyprivacy)?;
    let manifest = ListManifest {
        schema_version: 1,
        updated_unix_seconds,
        current: generation_meta.clone(),
        previous,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?;
    atomic_write_json(&current_path, &manifest_bytes)?;
    if let Err(error) = install_engines_serialized(engines) {
        if let Some(previous) = previous_manifest_bytes {
            let _ = atomic_write_json(&current_path, &previous);
        } else {
            let _ = fs::remove_file(&current_path);
        }
        return Err(format!(
            "Validated lists were saved but could not be activated: {error}"
        ));
    }
    cleanup_old_generations(&versions, &manifest);
    Ok(FilterListStatus {
        source: "official EasyList HTTPS service",
        version: version_a,
        upstream_commit: commit_a,
        updated_unix_seconds: Some(manifest.updated_unix_seconds),
        is_bundled_fallback: false,
    })
}

fn update_guard() -> Result<std::sync::MutexGuard<'static, ()>, String> {
    UPDATE_LOCK.try_lock().map_err(|error| match error {
        std::sync::TryLockError::WouldBlock => {
            "A filter-list update is already in progress.".into()
        }
        std::sync::TryLockError::Poisoned(_) => "Filter-list updater is unavailable.".into(),
    })
}

/// Start one process-local updater worker. It has no Windows service or tray
/// lifetime; it runs only while the Polydeck process is alive and only when
/// the persisted preference is enabled.
pub fn start_auto_update_worker(config_path: &Path) {
    let notifier = AUTO_UPDATE_NOTIFIER.get_or_init(|| Mutex::new(None));
    let Ok(mut sender_slot) = notifier.lock() else {
        eprintln!("Filter-list automatic update worker could not start.");
        return;
    };
    if let Some(sender) = sender_slot.as_ref() {
        let _ = sender.send(());
        return;
    }

    let (sender, receiver) = mpsc::channel();
    let config_path = config_path.to_path_buf();
    match thread::Builder::new()
        .name("polydeck-filter-updater".into())
        .spawn(move || auto_update_loop(config_path, receiver))
    {
        Ok(_) => *sender_slot = Some(sender),
        Err(_) => eprintln!("Filter-list automatic update worker could not start."),
    }
}

pub fn notify_auto_update_worker() {
    if let Some(notifier) = AUTO_UPDATE_NOTIFIER.get()
        && let Ok(sender_slot) = notifier.lock()
        && let Some(sender) = sender_slot.as_ref()
    {
        let _ = sender.send(());
    }
}

fn auto_update_loop(config_path: PathBuf, receiver: Receiver<()>) {
    let mut retry_after_failure: Option<Instant> = None;
    loop {
        if !global().preferences().auto_update_filter_lists {
            retry_after_failure = None;
            let _ = receiver.recv_timeout(Duration::from_secs(AUTO_UPDATE_INTERVAL_SECONDS));
            continue;
        }

        if let Some(deadline) = retry_after_failure {
            let wait = deadline.saturating_duration_since(Instant::now());
            if !wait.is_zero() {
                if receiver.recv_timeout(wait).is_ok() {
                    retry_after_failure = None;
                }
                continue;
            }
            retry_after_failure = None;
        }

        let last_success = filter_list_status(&config_path).updated_unix_seconds;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let delay = auto_update_delay(last_success, now);
        if delay.is_zero() {
            if update_filter_lists(&config_path).is_err() {
                retry_after_failure =
                    Some(Instant::now() + Duration::from_secs(AUTO_UPDATE_INTERVAL_SECONDS));
            }
            continue;
        }
        if receiver.recv_timeout(delay).is_ok() {
            retry_after_failure = None;
        }
    }
}

fn auto_update_delay(last_success: Option<u64>, now: u64) -> Duration {
    let Some(last_success) = last_success else {
        return Duration::ZERO;
    };
    Duration::from_secs(
        AUTO_UPDATE_INTERVAL_SECONDS.saturating_sub(now.saturating_sub(last_success)),
    )
}

fn write_generation(
    versions: &Path,
    generation: &str,
    easylist: &[u8],
    easyprivacy: &[u8],
) -> Result<(), String> {
    let target = versions.join(generation);
    if target.is_dir() {
        let cached_a = fs::read(target.join("easylist.txt")).map_err(|error| error.to_string())?;
        let cached_p =
            fs::read(target.join("easyprivacy.txt")).map_err(|error| error.to_string())?;
        return if cached_a == easylist && cached_p == easyprivacy {
            Ok(())
        } else {
            Err("A cached filter-list generation failed its identity check.".into())
        };
    }
    let stage = versions.join(format!(".stage-{}-{}", std::process::id(), generation));
    if stage.exists() {
        fs::remove_dir_all(&stage).map_err(|error| error.to_string())?;
    }
    fs::create_dir_all(&stage).map_err(|error| error.to_string())?;
    let result = (|| {
        for (name, bytes) in [("easylist.txt", easylist), ("easyprivacy.txt", easyprivacy)] {
            let mut file = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(stage.join(name))
                .map_err(|error| error.to_string())?;
            file.write_all(bytes).map_err(|error| error.to_string())?;
            file.sync_all().map_err(|error| error.to_string())?;
        }
        fs::rename(&stage, &target).map_err(|error| error.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}

pub fn install_engines_serialized(engines: CompiledEngines) -> Result<(), String> {
    let _guard = ENGINE_INSTALL_LOCK
        .lock()
        .map_err(|_| "Filter engine activation is unavailable.")?;
    global().install_engines(engines)
}

pub fn ensure_configured_engines(config_path: &Path) -> Result<(), String> {
    let _guard = ENGINE_INSTALL_LOCK
        .lock()
        .map_err(|_| "Filter engine activation is unavailable.")?;
    if global().has_engines() {
        return Ok(());
    }
    let (engines, _) = compile_configured_engines(config_path)?;
    global().install_engines(engines)
}

fn atomic_write_json(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp = path.with_file_name(format!("current.{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temp)
        .map_err(|error| error.to_string())?;
    file.write_all(bytes).map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    crate::workspace::atomic_replace(&temp, path)
}

fn cleanup_old_generations(versions: &Path, manifest: &ListManifest) {
    let keep = [
        Some(manifest.current.generation.as_str()),
        manifest
            .previous
            .as_ref()
            .map(|item| item.generation.as_str()),
    ];
    if let Ok(entries) = fs::read_dir(versions) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() && !keep.into_iter().flatten().any(|value| value == name) {
                let _ = fs::remove_dir_all(path);
            } else if name.starts_with(".stage-") {
                let _ = fs::remove_dir_all(path);
            }
        }
    }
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

fn cosmetic_engine_for_list(text: &str) -> Engine {
    let mut set = FilterSet::new(false);
    set.add_filter_list(
        text.to_owned(),
        ParseOptions {
            rule_types: RuleTypes::CosmeticOnly,
            ..ParseOptions::default()
        },
    );
    Engine::new_with_filter_set(set)
}

fn validated_cosmetic_document_url(value: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return None;
    }
    let url::Host::Domain(host) = url.host()? else {
        return None;
    };
    let host = host.to_ascii_lowercase();
    if !host.contains('.')
        || [".localhost", ".local", ".test", ".invalid", ".example"]
            .iter()
            .any(|suffix| host == suffix.trim_start_matches('.') || host.ends_with(suffix))
        || matches!(host.as_str(), "localhost" | "tauri.localhost")
    {
        return None;
    }
    Some(url)
}

fn build_cosmetic_stylesheet(selectors: impl IntoIterator<Item = String>) -> Option<String> {
    let mut selectors = selectors.into_iter().collect::<Vec<_>>();
    selectors.sort_unstable();
    selectors.dedup();
    if selectors.is_empty() || selectors.len() > COSMETIC_MAX_SELECTORS {
        return None;
    }

    let mut css = String::new();
    for selector in selectors {
        // Fixed declaration is the only action. Reject delimiters and control
        // characters that could escape the selector position or create extra
        // rules. An unsupported selector is omitted; aggregate overflow
        // below fails open for the complete document.
        if selector.is_empty()
            || selector.len() > COSMETIC_MAX_SELECTOR_BYTES
            || selector.trim() != selector
            || selector.starts_with('@')
            || selector.contains("/*")
            || selector.contains("*/")
            || selector
                .chars()
                .any(|ch| ch.is_control() || matches!(ch, '{' | '}' | ';' | '\\'))
        {
            continue;
        }
        let rule = format!("{selector} {{ display: none !important; }}\n");
        if css.len().saturating_add(rule.len()) > COSMETIC_MAX_STYLESHEET_BYTES {
            return None;
        }
        css.push_str(&rule);
    }
    (!css.is_empty()).then_some(css)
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

    fn temp_config_path(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir()
            .join(format!(
                "polydeck-filter-{label}-{}-{nonce}",
                std::process::id()
            ))
            .join("workspaces.json")
    }

    fn test_list(title: &str, rule: &str) -> Vec<u8> {
        format!(
            "[Adblock Plus 2.0]\n! Version: 209901010000\n! Title: {title}\n! Commit: 0123456789abcdef0123456789abcdef01234567\n{rule}\n"
        )
        .into_bytes()
    }

    #[test]
    fn remote_list_validation_checks_identity_bounds_and_release_pair() {
        let easylist = test_list("EasyList", "||ads.example^");
        let (version, commit, _) = validate_remote_list("EasyList", &easylist).unwrap();
        assert_eq!(version, "209901010000");
        assert_eq!(commit, "0123456789abcdef0123456789abcdef01234567");
        assert!(validate_remote_list("EasyPrivacy", &easylist).is_err());
        assert!(validate_remote_list("EasyList", b"<html>not a list</html>").is_err());
        assert!(validate_remote_list("EasyList", &vec![b'x'; SNAPSHOT_MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn automatic_update_is_due_only_after_twenty_four_hours_or_missing_success() {
        let interval = AUTO_UPDATE_INTERVAL_SECONDS;
        assert_eq!(auto_update_delay(None, 1_000), Duration::ZERO);
        assert_eq!(
            auto_update_delay(Some(1_000), 1_000),
            Duration::from_secs(interval)
        );
        assert_eq!(
            auto_update_delay(Some(1_000), 1_000 + interval - 1),
            Duration::from_secs(1)
        );
        assert_eq!(
            auto_update_delay(Some(1_000), 1_000 + interval),
            Duration::ZERO
        );
        // Clock rollback never creates a negative wait or an early update.
        assert_eq!(
            auto_update_delay(Some(2_000), 1_000),
            Duration::from_secs(interval)
        );
    }

    #[test]
    fn manual_and_automatic_update_lock_never_allows_concurrent_updates() {
        let held = UPDATE_LOCK.lock().unwrap();
        assert!(update_guard().is_err());
        drop(held);
        assert!(update_guard().is_ok());
    }

    #[test]
    fn cosmetic_filtering_follows_block_ads_policy_and_origin_exceptions() {
        let runtime = FilterRuntime::new();
        let list = test_list("EasyList", "reddit.com##.promoted-card");
        let text = std::str::from_utf8(&list).unwrap();
        runtime
            .install_engines(engines_from_text(text, "[Adblock Plus 2.0]\n"))
            .unwrap();
        let _policy = runtime.register_view("reddit-column", "inherit").unwrap();
        let url = "https://www.reddit.com/r/popular/";

        // Disabled baseline: neither network preference implies CSS insertion.
        assert!(
            runtime
                .cosmetic_stylesheet_for("reddit-column", url)
                .is_none()
        );
        runtime
            .set_preferences(FilterPreferences {
                block_ads: false,
                block_trackers: true,
                auto_update_filter_lists: false,
                site_exceptions: Vec::new(),
            })
            .unwrap();
        assert!(
            runtime
                .cosmetic_stylesheet_for("reddit-column", url)
                .is_none()
        );

        runtime
            .set_preferences(FilterPreferences {
                block_ads: true,
                block_trackers: false,
                auto_update_filter_lists: false,
                site_exceptions: Vec::new(),
            })
            .unwrap();
        let stylesheet = runtime
            .cosmetic_stylesheet_for("reddit-column", url)
            .unwrap();
        assert!(stylesheet.contains(".promoted-card { display: none !important; }"));
        assert!(stylesheet.contains("#app-upsell-blocking-bottom-sheet-direct"));
        assert!(stylesheet.contains("#app-upsell-blocking-bottom-sheet-seo"));
        assert!(stylesheet.contains("[role=\"dialog\"][aria-label^=\"See Reddit in\"]"));
        assert!(stylesheet.contains("display: none !important"));
        assert!(stylesheet.contains("body:has(#app-upsell-blocking-bottom-sheet-direct)"));
        assert!(!stylesheet.contains(".dialog-overlay"));
        assert!(!stylesheet.contains("[role=\"dialog\"] {"));
        assert!(!stylesheet.contains("<script"));
        assert!(!stylesheet.contains("url("));
        assert!(
            runtime
                .cosmetic_stylesheet_for("reddit-column", "https://example.com/")
                .is_none()
        );

        runtime
            .set_view_policy("reddit-column", "disabled")
            .unwrap();
        assert!(
            runtime
                .cosmetic_stylesheet_for("reddit-column", url)
                .is_none()
        );
        runtime.set_view_policy("reddit-column", "enabled").unwrap();
        runtime
            .set_preferences(FilterPreferences {
                block_ads: true,
                block_trackers: true,
                auto_update_filter_lists: false,
                site_exceptions: vec!["https://www.reddit.com".into()],
            })
            .unwrap();
        assert!(
            runtime
                .cosmetic_stylesheet_for("reddit-column", url)
                .is_none()
        );
        runtime
            .set_preferences(FilterPreferences {
                block_ads: false,
                block_trackers: false,
                auto_update_filter_lists: false,
                site_exceptions: vec!["https://www.reddit.com".into()],
            })
            .unwrap();
        assert!(
            runtime
                .cosmetic_stylesheet_for("reddit-column", url)
                .is_none()
        );
    }

    #[test]
    fn cosmetic_filtering_only_targets_safe_external_https_documents() {
        for url in [
            "http://news.example/",
            "https://localhost/",
            "https://test/",
            "https://127.0.0.1/",
            "https://tauri.localhost/",
            "https://user@news.example/",
            "https://news.example:444/",
        ] {
            assert!(validated_cosmetic_document_url(url).is_none(), "{url}");
        }
        assert!(validated_cosmetic_document_url("https://www.reddit.com/").is_some());
    }

    #[test]
    fn cosmetic_stylesheet_has_fixed_action_and_fails_open_at_bounds() {
        let stylesheet = build_cosmetic_stylesheet([".ad-card".to_owned()]).unwrap();
        assert_eq!(stylesheet, ".ad-card { display: none !important; }\n");
        assert!(build_cosmetic_stylesheet([".x { color:red }".to_owned()]).is_none());
        assert!(
            build_cosmetic_stylesheet(["@import url(https://bad.example/x)".to_owned()]).is_none()
        );
        assert!(build_cosmetic_stylesheet([".x;body".to_owned()]).is_none());
        assert!(build_cosmetic_stylesheet([".x/*".to_owned()]).is_none());
        assert!(build_cosmetic_stylesheet(["x".repeat(COSMETIC_MAX_SELECTOR_BYTES + 1)]).is_none());
        assert_eq!(
            build_cosmetic_stylesheet([".valid".to_owned(), "\\unsafe".to_owned()]).unwrap(),
            ".valid { display: none !important; }\n"
        );
        assert!(
            build_cosmetic_stylesheet(
                (0..=COSMETIC_MAX_SELECTORS).map(|index| format!(".ad-{index}"))
            )
            .is_none()
        );
        assert!(
            build_cosmetic_stylesheet(
                (0..40).map(|index| { format!(".ad-{index}{}", "x".repeat(1_800)) })
            )
            .is_none()
        );
    }

    #[test]
    fn bundled_easylist_produces_bounded_reddit_stylesheet() {
        let runtime = FilterRuntime::new();
        runtime.install_engines(compile_engines().unwrap()).unwrap();
        runtime
            .set_preferences(FilterPreferences {
                block_ads: true,
                block_trackers: false,
                auto_update_filter_lists: false,
                site_exceptions: Vec::new(),
            })
            .unwrap();
        let _policy = runtime
            .register_view("reddit-live-test", "inherit")
            .unwrap();
        let css = runtime
            .cosmetic_stylesheet_for("reddit-live-test", "https://www.reddit.com/r/popular/")
            .expect("bundled EasyList should provide bounded Reddit selectors");
        assert!(!css.is_empty());
        assert!(css.len() <= COSMETIC_MAX_STYLESHEET_BYTES);
        assert!(css.contains("display: none !important"));
        assert!(css.contains("promoted") || css.contains("shreddit-ad-post"));
    }

    #[test]
    fn active_generation_loads_validated_lists_and_corruption_falls_back_to_bundle() {
        let config_path = temp_config_path("generation");
        let root = config_path.parent().unwrap();
        let versions = root.join(LIST_CACHE_DIR).join("versions");
        fs::create_dir_all(&versions).unwrap();
        let easylist = test_list("EasyList", "||ads.example^");
        let easyprivacy = test_list("EasyPrivacy", "||tracker.example^");
        let easylist_sha256 = sha256_hex(&easylist);
        let easyprivacy_sha256 = sha256_hex(&easyprivacy);
        let generation = sha256_hex(format!("{easylist_sha256}:{easyprivacy_sha256}").as_bytes());
        write_generation(&versions, &generation, &easylist, &easyprivacy).unwrap();
        let manifest = ListManifest {
            schema_version: 1,
            updated_unix_seconds: 123,
            current: ListGeneration {
                generation,
                version: "209901010000".into(),
                upstream_commit: "0123456789abcdef0123456789abcdef01234567".into(),
                updated_unix_seconds: 123,
                easylist_sha256,
                easyprivacy_sha256,
            },
            previous: None,
        };
        fs::create_dir_all(root.join(LIST_CACHE_DIR)).unwrap();
        fs::write(
            root.join(LIST_CACHE_DIR).join(MANIFEST_NAME),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        let (engines, status) = compile_configured_engines(&config_path).unwrap();
        assert_eq!(status.version, "209901010000");
        assert!(!status.is_bundled_fallback);
        let request = Request::new(
            "https://ads.example/a.js",
            "https://news.example/",
            "script",
            "GET",
        )
        .unwrap();
        assert!(engines.ads.check_network_request(&request).should_block());

        fs::write(
            root.join(LIST_CACHE_DIR)
                .join("versions")
                .join(&manifest.current.generation)
                .join("easylist.txt"),
            b"corrupt",
        )
        .unwrap();
        let (_, fallback) = compile_configured_engines(&config_path).unwrap();
        assert!(fallback.is_bundled_fallback);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn invalid_current_generation_uses_the_last_known_good_pair() {
        let config_path = temp_config_path("last-good");
        let root = config_path.parent().unwrap();
        let list_root = root.join(LIST_CACHE_DIR);
        let versions = list_root.join("versions");
        fs::create_dir_all(&versions).unwrap();
        let easylist = test_list("EasyList", "||ads.example^");
        let easyprivacy = test_list("EasyPrivacy", "||tracker.example^");
        let easylist_sha256 = sha256_hex(&easylist);
        let easyprivacy_sha256 = sha256_hex(&easyprivacy);
        let generation = sha256_hex(format!("{easylist_sha256}:{easyprivacy_sha256}").as_bytes());
        write_generation(&versions, &generation, &easylist, &easyprivacy).unwrap();
        let last_good = ListGeneration {
            generation: generation.clone(),
            version: "209901010000".into(),
            upstream_commit: "0123456789abcdef0123456789abcdef01234567".into(),
            updated_unix_seconds: 111,
            easylist_sha256,
            easyprivacy_sha256,
        };
        let current = ListGeneration {
            generation: "a".repeat(64),
            version: "209901020000".into(),
            upstream_commit: "abcdef0123456789abcdef0123456789abcdef01".into(),
            updated_unix_seconds: 222,
            easylist_sha256: "b".repeat(64),
            easyprivacy_sha256: "c".repeat(64),
        };
        fs::create_dir_all(&list_root).unwrap();
        fs::write(
            list_root.join(MANIFEST_NAME),
            serde_json::to_vec(&ListManifest {
                schema_version: 1,
                updated_unix_seconds: 222,
                current,
                previous: Some(last_good),
            })
            .unwrap(),
        )
        .unwrap();
        let (_, status) = compile_configured_engines(&config_path).unwrap();
        assert_eq!(status.version, "209901010000");
        assert_eq!(status.updated_unix_seconds, Some(111));
        assert!(!status.is_bundled_fallback);
        let _ = fs::remove_dir_all(root);
    }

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
            auto_update_filter_lists: false,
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
                auto_update_filter_lists: false,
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
                auto_update_filter_lists: false,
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
                auto_update_filter_lists: false,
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
        if cfg!(debug_assertions) {
            println!(
                "F5_2A_ENGINE_GUARD debug build: 10 ms performance guard not applied; debug timing is diagnostic only"
            );
        } else {
            assert!(p95 < 10_000_000, "matcher sample p95 exceeded 10 ms");
        }
    }

    #[test]
    fn report_explicit_cold_first_and_warmed_matcher_timings() {
        let runtime = FilterRuntime::new();
        let build_started = Instant::now();
        runtime
            .install_engines(compile_engines().expect("pinned snapshots compile"))
            .unwrap();
        let build_ns = build_started.elapsed().as_nanos() as u64;
        runtime
            .set_preferences(FilterPreferences {
                block_ads: true,
                block_trackers: true,
                auto_update_filter_lists: false,
                site_exceptions: Vec::new(),
            })
            .unwrap();
        runtime.register_view("warm-bench-view", "inherit").unwrap();
        let requests = [
            ("https://ads.example.invalid/common/ad.js", "script"),
            (
                "https://metrics.example.invalid/analytics/analytics.js",
                "script",
            ),
        ];

        let (first_url, first_context) = requests[0];
        let first_started = Instant::now();
        let first_blocked = runtime.should_block(
            "warm-bench-view",
            first_url,
            "https://example.invalid/",
            first_context,
            "GET",
        );
        let first_match_ns = first_started.elapsed().as_nanos() as u64;

        const WARMUP_REQUESTS: usize = 256;
        for index in 0..WARMUP_REQUESTS {
            let (url, context) = requests[index % requests.len()];
            assert!(runtime.should_block(
                "warm-bench-view",
                url,
                "https://example.invalid/",
                context,
                "GET",
            ));
        }

        let mut samples = Vec::with_capacity(2048);
        let mut blocked = 0usize;
        for index in 0..2048 {
            let (url, context) = requests[index % requests.len()];
            let started = Instant::now();
            blocked += usize::from(runtime.should_block(
                "warm-bench-view",
                url,
                "https://example.invalid/",
                context,
                "GET",
            ));
            samples.push(started.elapsed().as_nanos() as u64);
        }
        samples.sort_unstable();
        let p50 = samples[samples.len() / 2];
        let p95 = samples[(samples.len() * 95 / 100).min(samples.len() - 1)];
        let max = *samples.last().unwrap_or(&0);
        println!(
            "F5_2B_WARM_ENGINE_BASELINE engine_build_ms={} cold_first_match_us={} warmup_requests={} request_count={} blocked={} warmed_matcher_p50_us={} warmed_matcher_p95_us={} warmed_matcher_max_us={}",
            build_ns / 1_000_000,
            first_match_ns / 1_000,
            WARMUP_REQUESTS,
            samples.len(),
            blocked,
            p50 / 1_000,
            p95 / 1_000,
            max / 1_000,
        );
        assert!(first_blocked);
        assert_eq!(blocked, 2048);
    }
}
