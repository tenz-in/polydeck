use std::sync::{OnceLock, RwLock};

use adblock::{
    Engine,
    lists::{FilterSet, ParseOptions, RuleTypes},
    request::Request,
};
use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::jboolean,
};

const EASYLIST: &str = include_str!("../../../resources/filter_lists/easylist.txt");
const EASYPRIVACY: &str = include_str!("../../../resources/filter_lists/easyprivacy.txt");

struct Engines {
    ads: Engine,
    trackers: Engine,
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
    };
    slot()
        .write()
        .map(|mut current| *current = Some(next))
        .is_ok()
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

pub fn initialize_bundled() -> bool {
    initialize(EASYLIST, EASYPRIVACY)
}
