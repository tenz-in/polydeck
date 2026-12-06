//! Minimal bounded RSS/Atom runtime. Feed bodies and caches stay outside the
//! workspace JSON; only feed URL/title/refresh preference are persisted there.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

const MAX_CACHE_BYTES: u64 = 25 * 1024 * 1024;
const MAX_FEED_CACHE_BYTES: usize = 5 * 1024 * 1024;
const MAX_CACHED_ENTRIES: usize = 200;
const REFRESH_DEADLINE: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderEntry {
    pub stable_id: String,
    pub title: String,
    pub published: Option<String>,
    pub source: String,
    pub summary_text: Option<String>,
    pub summary_html_omitted: bool,
    pub article_url: Option<String>,
}

impl From<d5_rss::EntryDto> for ReaderEntry {
    fn from(value: d5_rss::EntryDto) -> Self {
        Self {
            stable_id: value.stable_id,
            title: value.title,
            published: value.published,
            source: value.source,
            summary_text: value.summary_text,
            summary_html_omitted: value.summary_html_omitted,
            article_url: value.article_url,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FeedCache {
    version: u32,
    feed_url: String,
    source: String,
    fetched_at: u64,
    entries: Vec<ReaderEntry>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPayload {
    pub generation: u64,
    pub source: String,
    pub fetched_at: Option<u64>,
    pub entries: Vec<ReaderEntry>,
    pub stale: bool,
    pub status: Option<String>,
    pub theme: String,
}

#[derive(Clone, Debug, Default)]
struct FeedState {
    feed_url: String,
    source: String,
    fetched_at: Option<u64>,
    last_attempt: Option<u64>,
    entries: Vec<ReaderEntry>,
    status: Option<String>,
}

pub struct RssRuntime {
    workers: OnceLock<d5_rss::BoundedWorkers>,
    states: Mutex<HashMap<String, FeedState>>,
    cache_lock: Mutex<()>,
    cache_root: PathBuf,
    next_generation: Mutex<u64>,
    inflight: Mutex<HashSet<String>>,
}

impl RssRuntime {
    pub fn new(cache_root: PathBuf) -> Self {
        let _ = fs::create_dir_all(&cache_root);
        Self {
            workers: OnceLock::new(),
            states: Mutex::new(HashMap::new()),
            cache_lock: Mutex::new(()),
            cache_root,
            next_generation: Mutex::new(1),
            inflight: Mutex::new(HashSet::new()),
        }
    }

    pub fn register(&self, id: &str, url: &str) -> Result<u64, String> {
        let mut states = self.states.lock().map_err(|_| "RSS state unavailable.")?;
        if states.get(id).is_none_or(|state| state.feed_url != url) {
            let mut state = FeedState::default();
            if let Ok(cache) = self.read_cache(id, url) {
                state.feed_url = url.to_owned();
                state.source = cache.source;
                state.fetched_at = Some(cache.fetched_at);
                state.entries = cache.entries;
            }
            if state.feed_url.is_empty() {
                state.feed_url = url.to_owned();
            }
            states.insert(id.to_owned(), state);
        }
        drop(states);
        let mut generation = self
            .next_generation
            .lock()
            .map_err(|_| "RSS generation unavailable.")?;
        let value = *generation;
        *generation = generation.wrapping_add(1).max(1);
        Ok(value)
    }

    pub fn forget(&self, id: &str) {
        if let Ok(mut states) = self.states.lock() {
            states.remove(id);
        }
        // Cache is intentionally retained for workspace restore/duplication.
        // Aggregate cleanup removes old cache files only when new data arrives.
    }

    pub fn copy_cache(&self, from: &str, to: &str, url: &str) -> Result<(), String> {
        if let Ok(cache) = self.read_cache(from, url) {
            self.write_cache(to, &cache)?;
        }
        let generation = self.register(to, url)?;
        let _ = generation;
        Ok(())
    }

    pub fn reset_feed(&self, id: &str, url: &str) -> Result<(), String> {
        if let Ok(path) = self.cache_path(id) {
            let _ = fs::remove_file(path);
        }
        self.states
            .lock()
            .map_err(|_| "RSS state unavailable.")?
            .insert(
                id.to_owned(),
                FeedState {
                    feed_url: url.to_owned(),
                    ..FeedState::default()
                },
            );
        Ok(())
    }

    pub fn payload(
        &self,
        id: &str,
        generation: u64,
        stale: bool,
        theme: &str,
    ) -> Result<ReaderPayload, String> {
        let states = self.states.lock().map_err(|_| "RSS state unavailable.")?;
        let state = states.get(id).cloned().unwrap_or_default();
        Ok(ReaderPayload {
            generation,
            source: state.source,
            fetched_at: state.fetched_at,
            entries: state.entries,
            stale,
            status: state.status,
            theme: theme.to_owned(),
        })
    }

    pub fn article_url(&self, id: &str, stable_id: &str) -> Result<String, String> {
        let states = self.states.lock().map_err(|_| "RSS state unavailable.")?;
        states
            .get(id)
            .and_then(|state| {
                state
                    .entries
                    .iter()
                    .find(|entry| entry.stable_id == stable_id)
            })
            .and_then(|entry| entry.article_url.clone())
            .ok_or_else(|| "This feed entry has no safe article URL.".to_owned())
    }

    pub fn refresh(&self, id: &str, url: &str) -> Result<ReaderPayload, String> {
        {
            let mut inflight = self
                .inflight
                .lock()
                .map_err(|_| "RSS refresh state unavailable.")?;
            if !inflight.insert(id.to_owned()) {
                return Err("This feed is already refreshing.".into());
            }
        }
        let _guard = RefreshGuard {
            id: id.to_owned(),
            inflight: &self.inflight,
        };
        let (tx, rx) = mpsc::channel();
        let agent = d5_rss::configured_agent();
        self.workers
            .get_or_init(d5_rss::feed_refresh_pool)
            .try_fetch(agent, url.to_owned(), tx)
            .map_err(|_| "RSS refresh queue is full. Try again shortly.".to_owned())?;
        if let Ok(mut states) = self.states.lock() {
            states.entry(id.to_owned()).or_default().last_attempt = Some(now_seconds());
        }
        let result = match rx.recv_timeout(REFRESH_DEADLINE) {
            Ok(result) => result,
            Err(_) => {
                let mut states = self.states.lock().map_err(|_| "RSS state unavailable.")?;
                let state = states.entry(id.to_owned()).or_default();
                state.status = Some("Refresh timed out; showing saved entries.".into());
                return Ok(ReaderPayload {
                    generation: 0,
                    source: state.source.clone(),
                    fetched_at: state.fetched_at,
                    entries: state.entries.clone(),
                    stale: true,
                    status: state.status.clone(),
                    theme: "system".into(),
                });
            }
        };
        match result {
            Ok((uri, feed, entries)) => {
                let entries: Vec<ReaderEntry> = entries
                    .into_iter()
                    .take(MAX_CACHED_ENTRIES)
                    .map(Into::into)
                    .collect();
                let source = feed
                    .title
                    .as_ref()
                    .map(|title| title.content.clone())
                    .filter(|title| !title.trim().is_empty())
                    .unwrap_or_else(|| uri.host().unwrap_or_default().to_owned());
                let cache = FeedCache {
                    version: 1,
                    feed_url: url.to_owned(),
                    source: source.clone(),
                    fetched_at: now_seconds(),
                    entries: entries.clone(),
                };
                self.write_cache(id, &cache)?;
                let mut states = self.states.lock().map_err(|_| "RSS state unavailable.")?;
                states.insert(
                    id.to_owned(),
                    FeedState {
                        feed_url: url.to_owned(),
                        source,
                        fetched_at: Some(cache.fetched_at),
                        last_attempt: Some(cache.fetched_at),
                        entries,
                        status: None,
                    },
                );
            }
            Err(error) => {
                let mut states = self.states.lock().map_err(|_| "RSS state unavailable.")?;
                let state = states.entry(id.to_owned()).or_default();
                let _ = error;
                state.status = Some(
                    "Refresh failed; showing saved entries. Check the HTTPS feed URL or network."
                        .into(),
                );
                return Ok(ReaderPayload {
                    generation: 0,
                    source: state.source.clone(),
                    fetched_at: state.fetched_at,
                    entries: state.entries.clone(),
                    stale: true,
                    status: state.status.clone(),
                    theme: "system".into(),
                });
            }
        }
        self.payload(id, 0, false, "system")
    }

    pub fn due(&self, id: &str, interval_minutes: u16) -> Result<bool, String> {
        let states = self.states.lock().map_err(|_| "RSS state unavailable.")?;
        Ok(states
            .get(id)
            .and_then(|state| state.last_attempt.or(state.fetched_at))
            .is_none_or(|fetched| {
                now_seconds().saturating_sub(fetched) >= u64::from(interval_minutes) * 60
            }))
    }

    fn cache_path(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty()
            || id.len() > 64
            || !id
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            return Err("Invalid RSS column identifier.".into());
        }
        Ok(self.cache_root.join(format!("{id}.json")))
    }

    fn read_cache(&self, id: &str, expected_url: &str) -> Result<FeedCache, String> {
        let bytes = fs::read(self.cache_path(id)?).map_err(|error| error.to_string())?;
        if bytes.len() > MAX_FEED_CACHE_BYTES {
            return Err("RSS cache file exceeds its bound.".into());
        }
        let cache: FeedCache = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        if cache.version != 1
            || cache.feed_url != expected_url
            || cache.entries.len() > MAX_CACHED_ENTRIES
        {
            return Err("RSS cache schema or feed URL is invalid.".into());
        }
        for entry in &cache.entries {
            if entry.stable_id.len() > 8192
                || entry.title.len() > 4096
                || entry.source.len() > 4096
                || entry
                    .summary_text
                    .as_ref()
                    .is_some_and(|summary| summary.len() > 4096)
                || entry
                    .article_url
                    .as_ref()
                    .is_some_and(|url| d5_rss::parse_https_uri(url).is_err())
            {
                return Err("RSS cache entry exceeds its bounds.".into());
            }
        }
        Ok(cache)
    }

    fn write_cache(&self, id: &str, cache: &FeedCache) -> Result<(), String> {
        let target = self.cache_path(id)?;
        let bytes = serde_json::to_vec(cache).map_err(|error| error.to_string())?;
        if bytes.len() > MAX_FEED_CACHE_BYTES {
            return Err("RSS cache feed exceeds its bound.".into());
        }
        let _guard = self
            .cache_lock
            .lock()
            .map_err(|_| "RSS cache lock unavailable.")?;
        fs::create_dir_all(&self.cache_root).map_err(|error| error.to_string())?;
        self.make_room(&target, bytes.len() as u64)?;
        let temp = target.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, &bytes).map_err(|error| error.to_string())?;
        let result = replace_file(&temp, &target);
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }

    fn make_room(&self, target: &Path, incoming: u64) -> Result<(), String> {
        let mut files = Vec::new();
        let mut total = 0u64;
        for entry in fs::read_dir(&self.cache_root).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            if !entry
                .file_type()
                .map_err(|error| error.to_string())?
                .is_file()
            {
                continue;
            }
            let metadata = entry.metadata().map_err(|error| error.to_string())?;
            let size = metadata.len();
            total = total.saturating_add(size);
            files.push((
                entry.path(),
                metadata.modified().unwrap_or(UNIX_EPOCH),
                size,
            ));
        }
        if let Ok(metadata) = fs::metadata(target) {
            total = total.saturating_sub(metadata.len());
        }
        files.retain(|(path, _, _)| path != target);
        files.sort_by_key(|(_, modified, _)| *modified);
        while total.saturating_add(incoming) > MAX_CACHE_BYTES {
            let Some((path, _, size)) = files.first().cloned() else {
                return Err("RSS cache budget is full.".into());
            };
            fs::remove_file(path).map_err(|error| error.to_string())?;
            total = total.saturating_sub(size);
            files.remove(0);
        }
        Ok(())
    }
}

struct RefreshGuard<'a> {
    id: String,
    inflight: &'a Mutex<HashSet<String>>,
}
impl Drop for RefreshGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut inflight) = self.inflight.lock() {
            inflight.remove(&self.id);
        }
    }
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(windows)]
fn replace_file(from: &Path, to: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn replace_file(from: &Path, to: &Path) -> Result<(), String> {
    fs::rename(from, to).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!("polydeck-rss-{label}-{}", std::process::id()))
    }

    fn sample_cache(url: &str) -> FeedCache {
        FeedCache {
            version: 1,
            feed_url: url.into(),
            source: "Fixture source".into(),
            fetched_at: 1_700_000_000,
            entries: vec![ReaderEntry {
                stable_id: "https://feed.test/rss|id:item-1".into(),
                title: "A safe title".into(),
                published: Some("2023-11-14T22:13:20Z".into()),
                source: "Fixture source".into(),
                summary_text: Some("Plain text only".into()),
                summary_html_omitted: false,
                article_url: Some("https://news.test/article".into()),
            }],
        }
    }

    #[test]
    fn cache_round_trip_restores_stale_reader_data_without_auth_fields() {
        let root = temp_root("round-trip");
        let _ = fs::remove_dir_all(&root);
        let runtime = RssRuntime::new(root.clone());
        let url = "https://feed.test/rss";
        runtime
            .write_cache("column-test-1", &sample_cache(url))
            .unwrap();
        let generation = runtime.register("column-test-1", url).unwrap();
        let payload = runtime
            .payload("column-test-1", generation, true, "dark")
            .unwrap();
        assert_eq!(payload.source, "Fixture source");
        assert_eq!(
            payload.entries[0].summary_text.as_deref(),
            Some("Plain text only")
        );
        assert_eq!(payload.theme, "dark");
        let bytes = fs::read(root.join("column-test-1.json")).unwrap();
        let text = String::from_utf8(bytes).unwrap().to_lowercase();
        assert!(
            !text.contains("cookie") && !text.contains("token") && !text.contains("authorization")
        );
        drop(runtime);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn cache_reader_rejects_unsafe_article_urls_and_oversized_fields() {
        let root = temp_root("validation");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let runtime = RssRuntime::new(root.clone());
        let mut cache = sample_cache("https://feed.test/rss");
        cache.entries[0].article_url = Some("file:///C:/Windows/win.ini".into());
        fs::write(
            root.join("column-test-2.json"),
            serde_json::to_vec(&cache).unwrap(),
        )
        .unwrap();
        assert!(
            runtime
                .read_cache("column-test-2", "https://feed.test/rss")
                .is_err()
        );
        cache.entries[0].article_url = Some("https://news.test/article".into());
        cache.entries[0].title = "x".repeat(4097);
        fs::write(
            root.join("column-test-2.json"),
            serde_json::to_vec(&cache).unwrap(),
        )
        .unwrap();
        assert!(
            runtime
                .read_cache("column-test-2", "https://feed.test/rss")
                .is_err()
        );
        drop(runtime);
        let _ = fs::remove_dir_all(root);
    }
}
