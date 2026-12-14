use std::sync::{OnceLock, RwLock};

use adblock::{
    Engine,
    lists::{FilterSet, ParseOptions, RuleTypes},
    request::Request,
};
use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::{jboolean, jstring},
};
use url::Url;

const EASYLIST: &str = include_str!("../../../resources/filter_lists/easylist.txt");
const EASYPRIVACY: &str = include_str!("../../../resources/filter_lists/easyprivacy.txt");
const REDDIT_APP_PROMO_CSS: &str = include_str!("../../../resources/reddit_app_promo.css");

struct Engines {
    ads: Engine,
    trackers: Engine,
    ads_cosmetic: Engine,
}

static ENGINES: OnceLock<RwLock<Option<Engines>>> = OnceLock::new();

fn slot() -> &'static RwLock<Option<Engines>> {
    ENGINES.get_or_init(|| RwLock::new(None))
}

fn engine(text: &str) -> Engine {
    let mut filters = FilterSet::new(false);
    filters.add_filter_list(
        text.to_owned(),
        ParseOptions {
            rule_types: RuleTypes::NetworkOnly,
            ..ParseOptions::default()
        },
    );
    Engine::new_with_filter_set(filters)
}

fn cosmetic_engine(text: &str) -> Engine {
    let mut filters = FilterSet::new(false);
    filters.add_filter_list(
        text.to_owned(),
        ParseOptions { rule_types: RuleTypes::CosmeticOnly, ..ParseOptions::default() },
    );
    Engine::new_with_filter_set(filters)
}

fn initialize(ads: &str, trackers: &str) -> bool {
    if ads.is_empty()
        || trackers.is_empty()
        || ads.len() > 8 * 1024 * 1024
        || trackers.len() > 8 * 1024 * 1024
    {
        return false;
    }
    let next = Engines {
        ads: engine(ads),
        trackers: engine(trackers),
        ads_cosmetic: cosmetic_engine(ads),
    };
    slot()
        .write()
        .map(|mut current| *current = Some(next))
        .is_ok()
}

fn cosmetic_stylesheet(engine: &Engine, value: &str) -> String {
    let Ok(url) = Url::parse(value) else { return String::new() };
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() ||
        url.port_or_known_default() != Some(443) {
        return String::new();
    }
    let Some(host) = url.host_str() else { return String::new() };
    let host = host.to_ascii_lowercase();
    if !host.contains('.') || [".localhost", ".local", ".test", ".invalid", ".example"].iter()
        .any(|suffix| host == suffix.trim_start_matches('.') || host.ends_with(suffix)) {
        return String::new();
    }

    let is_reddit = host == "reddit.com" || host.ends_with(".reddit.com");
    let mut selectors = engine.url_cosmetic_resources(value).hide_selectors.into_iter().collect::<Vec<_>>();
    selectors.sort_unstable();
    selectors.dedup();
    if selectors.len() > 512 || (selectors.is_empty() && !is_reddit) { return String::new(); }
    let mut css = String::new();
    for selector in selectors {
        if selector.is_empty() || selector.len() > 2048 || selector.trim() != selector ||
            selector.starts_with('@') || selector.contains("/*") || selector.contains("*/") ||
            selector.chars().any(|ch| ch.is_control() || matches!(ch, '{' | '}' | ';' | '\\')) {
            continue;
        }
        let rule = format!("{selector} {{ display: none !important; }}\n");
        if css.len().saturating_add(rule.len()) > 64 * 1024 { return String::new(); }
        css.push_str(&rule);
    }
    if is_reddit {
        css.push_str(REDDIT_APP_PROMO_CSS);
    }
    if css.len() > 64 * 1024 { return String::new(); }
    css
}

fn text(env: &mut JNIEnv<'_>, value: &JString<'_>) -> Option<String> {
    env.get_string(value).ok().map(|value| value.into())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_polydeck_plus_AndroidFilter_nativeInitialize(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    ads: JString<'_>,
    trackers: JString<'_>,
) -> jboolean {
    match (text(&mut env, &ads), text(&mut env, &trackers)) {
        (Some(ads), Some(trackers)) if initialize(&ads, &trackers) => 1,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_polydeck_plus_AndroidFilter_nativeInitializeBundled(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jboolean {
    u8::from(initialize_bundled())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_polydeck_plus_AndroidFilter_nativeInitializeDebugFixture(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jboolean {
    let ads = format!("{EASYLIST}\n||ads.test^");
    let trackers = format!("{EASYPRIVACY}\n||tracker.test^");
    u8::from(initialize(&ads, &trackers))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_polydeck_plus_AndroidFilter_nativeShouldBlock(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    request_url: JString<'_>,
    source_url: JString<'_>,
    resource_type: JString<'_>,
    method: JString<'_>,
    ads_enabled: jboolean,
    trackers_enabled: jboolean,
) -> jboolean {
    let (Some(request_url), Some(source_url), Some(resource_type), Some(method)) = (
        text(&mut env, &request_url),
        text(&mut env, &source_url),
        text(&mut env, &resource_type),
        text(&mut env, &method),
    ) else {
        return 0;
    };
    let Ok(engines) = slot().read() else {
        return 0;
    };
    let Some(engines) = engines.as_ref() else {
        return 0;
    };
    let request = match Request::new(&request_url, &source_url, &resource_type, &method) {
        Ok(request) => request,
        Err(_) => return 0,
    };
    let blocked = (ads_enabled != 0 && engines.ads.check_network_request(&request).should_block())
        || (trackers_enabled != 0
            && engines
                .trackers
                .check_network_request(&request)
                .should_block());
    u8::from(blocked)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_polydeck_plus_AndroidFilter_nativeCosmeticStylesheet(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    document_url: JString<'_>,
) -> jstring {
    let Some(document_url) = text(&mut env, &document_url) else { return std::ptr::null_mut() };
    let stylesheet = slot().read().ok().and_then(|engines| {
        engines.as_ref().map(|engines| cosmetic_stylesheet(&engines.ads_cosmetic, &document_url))
    }).unwrap_or_default();
    env.new_string(stylesheet).map(|value| value.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosmetic_output_is_bounded_and_only_emits_selector_hide_rules() {
        let engine = cosmetic_engine("||ads.example^\nexample.com##.ad-card\nexample.com##.promo > .banner");
        let css = cosmetic_stylesheet(&engine, "https://example.com/");
        assert!(css.contains(".ad-card { display: none !important; }"));
        assert!(css.contains(".promo > .banner { display: none !important; }"));
        assert!(!css.contains("<script"));
        assert!(cosmetic_stylesheet(&engine, "http://example.com/").is_empty());
        assert!(cosmetic_stylesheet(&engine, "https://localhost/").is_empty());
    }

    #[test]
    fn bundled_easylist_supplies_reddit_cosmetic_rules() {
        let engine = cosmetic_engine(EASYLIST);
        let css = cosmetic_stylesheet(&engine, "https://www.reddit.com/r/popular/");
        assert!(!css.is_empty());
        assert!(css.len() <= 64 * 1024);
        assert!(css.contains("#app-upsell-blocking-bottom-sheet-direct"));
        assert!(css.contains("#app-upsell-blocking-bottom-sheet-seo"));
        assert!(css.contains("[role=\"dialog\"][aria-label^=\"See Reddit in\"]"));
        assert!(css.contains("body:has(#app-upsell-blocking-bottom-sheet-direct)"));
        assert!(!css.contains(".dialog-overlay"));
        assert!(!css.contains("<script"));
        assert!(!css.contains("role=\"dialog\"] {"));
        for url in ["https://reddit.com.example/", "https://example.com/"] {
            let unrelated = cosmetic_stylesheet(&engine, url);
            assert!(!unrelated.contains("#app-upsell-blocking-bottom-sheet-direct"));
            assert!(!unrelated.contains(":has(#app-upsell-blocking-bottom-sheet-direct)"));
        }
    }
}

pub fn initialize_bundled() -> bool {
    initialize(EASYLIST, EASYPRIVACY)
}
