#[cfg(not(windows))]
fn main() {
    eprintln!("This WebView2 cosmetic-filter prototype is Windows-only.");
}

#[cfg(windows)]
mod probe {
    use std::{path::PathBuf, time::Instant};

    use adblock::{Engine, FilterSet, lists::{ParseOptions, RuleTypes}};
    use tauri::{LogicalPosition, LogicalSize, WebviewUrl, webview::WebviewBuilder, window::WindowBuilder};

    const EASYLIST: &str = include_str!("../../../resources/filter_lists/easylist.txt");
    const SYNTHETIC_RULES: &str = "fixture.polydeck.test##.synthetic-promoted\nfixture.polydeck.test##[data-sponsored=\"true\"]\n";
    const MAX_SELECTORS: usize = 200;
    const MAX_CSS_BYTES: usize = 32 * 1024;
    const MAX_SELECTOR_BYTES: usize = 2048;

    struct CosmeticReport {
        reddit_engine: Engine,
        reddit_selector_count: usize,
        reddit_rule_matches: [bool; 4],
        synthetic_css: String,
        parse_micros: u128,
        reddit_query_micros: u128,
        fixture_query_micros: u128,
    }

    fn build_report() -> Result<CosmeticReport, String> {
        let started = Instant::now();
        let mut set = FilterSet::new(false);
        let options = ParseOptions { rule_types: RuleTypes::CosmeticOnly, ..ParseOptions::default() };
        set.add_filter_list(EASYLIST.to_owned(), options);
        let reddit_engine = Engine::new_with_filter_set(set);
        let parse_micros = started.elapsed().as_micros();

        let started = Instant::now();
        let reddit = reddit_engine.url_cosmetic_resources("https://www.reddit.com/");
        let reddit_query_micros = started.elapsed().as_micros();
        let reddit_selector_count = reddit.hide_selectors.len();
        let reddit_rule_matches = [
            reddit.hide_selectors.iter().any(|s| s.contains("promotedlink")),
            reddit.hide_selectors.iter().any(|s| s.contains("data-faceplate-tracking-context")),
            reddit.hide_selectors.iter().any(|s| s.contains("data-before-content")),
            reddit.hide_selectors.iter().any(|s| s.contains("shreddit-ad-post")),
        ];

        let started = Instant::now();
        let mut fixture_set = FilterSet::new(false);
        fixture_set.add_filter_list(SYNTHETIC_RULES.to_owned(), options);
        let fixture_engine = Engine::new_with_filter_set(fixture_set);
        let fixture = fixture_engine.url_cosmetic_resources("https://fixture.polydeck.test/");
        let fixture_query_micros = started.elapsed().as_micros();
        if !fixture.procedural_actions.is_empty() || !fixture.injected_script.is_empty() {
            return Err("prototype rejects procedural rules and scriptlets".into());
        }
        if fixture.hide_selectors.is_empty() || fixture.hide_selectors.len() > MAX_SELECTORS {
            return Err(format!("fixture selector count out of bound: {}", fixture.hide_selectors.len()));
        }
        let mut selectors = fixture.hide_selectors.into_iter().collect::<Vec<_>>();
        selectors.sort();
        if selectors.iter().any(|selector| selector.len() > MAX_SELECTOR_BYTES || selector.contains('{') || selector.contains('}') || selector.contains(';')) {
            return Err("unsafe or oversized selector rejected".into());
        }
        let css = selectors.into_iter().map(|selector| format!("{selector} {{ display: none !important; }}")).collect::<Vec<_>>().join("\n");
        if css.len() > MAX_CSS_BYTES { return Err("generated CSS exceeded byte budget".into()); }
        Ok(CosmeticReport { reddit_engine, reddit_selector_count, reddit_rule_matches, synthetic_css: css, parse_micros, reddit_query_micros, fixture_query_micros })
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let report = build_report().map_err(std::io::Error::other)?;
        let start = Instant::now();
        let mut selected = 0usize;
        for _ in 0..1000 {
            selected += report.reddit_engine.url_cosmetic_resources("https://www.reddit.com/").hide_selectors.len();
        }
        let repeated_query_micros = start.elapsed().as_micros();

        println!("cosmetic_engine_parse_ms={:.3}; reddit_selector_count={}; reddit_easylist_relevant_rule_matches=promotedlink:{},faceplate_promoted:{},advertisement_container:{},shreddit_ad_post:{}; reddit_one_query_us={}; fixture_one_query_us={}; css_bytes={}; repeated_reddit_queries=1000; repeated_reddit_total_ms={:.3}; repeated_selector_total={}; selector_limit={MAX_SELECTORS}; css_limit_bytes={MAX_CSS_BYTES}; scripts_returned=ignored; procedural_rules=ignored",
            report.parse_micros as f64 / 1000.0,
            report.reddit_selector_count,
            report.reddit_rule_matches[0],
            report.reddit_rule_matches[1],
            report.reddit_rule_matches[2],
            report.reddit_rule_matches[3],
            report.reddit_query_micros,
            report.fixture_query_micros,
            report.synthetic_css.len(),
            repeated_query_micros as f64 / 1000.0,
            selected);

        if std::env::args().any(|arg| arg == "--report-only") {
            return Ok(());
        }

        let init_script = if std::env::args().any(|arg| arg == "--disable-css" || arg == "--site-exception") {
            String::new()
        } else {
            let css_json = serde_json::to_string(&report.synthetic_css)?;
            format!("(()=>{{const css={css_json};const install=()=>{{if(document.getElementById('polydeck-cosmetic-probe-style'))return;const s=document.createElement('style');s.id='polydeck-cosmetic-probe-style';s.textContent=css;(document.head||document.documentElement).appendChild(s)}};if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',install,{{once:true}});else install();}})();")
        };

        let data_dir = PathBuf::from("target/f5_2c_cosmetic_probe/disposable_profile");
        std::fs::create_dir_all(&data_dir)?;
        tauri::Builder::default()
            .setup(move |app| {
                let window = WindowBuilder::new(app, "f5-2c-cosmetic-probe")
                    .title("F5.2C — Synthetic cosmetic-filter probe")
                    .inner_size(1000.0, 760.0)
                    .center()
                    .build()?;
                let page = WebviewBuilder::new("f5-2c-fixture", WebviewUrl::App("index.html".into()))
                    .use_https_scheme(true)
                    .profile_identifier(*b"F5_2C_COSMETIC!!")
                    .data_directory(data_dir)
                    .initialization_script(init_script)
                    .devtools(false)
                    .on_navigation(|url| url.scheme() == "https" && url.host_str() == Some("tauri.localhost"));
                window.add_child(page, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1000.0, 760.0))?;
                Ok(())
            })
            .run(tauri::generate_context!())?;
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn bundled_easylist_contains_reddit_cosmetic_selectors() {
            let report = build_report().expect("cosmetic engine should compile");
            assert!(report.reddit_selector_count > 0);
            assert!(report.reddit_rule_matches[0] || report.reddit_rule_matches[1] || report.reddit_rule_matches[2] || report.reddit_rule_matches[3]);
            let resources = report.reddit_engine.url_cosmetic_resources("https://www.reddit.com/");
            assert!(resources.hide_selectors.iter().any(|s| s.contains("promotedlink") || s.contains("shreddit-ad-post") || s.contains("promoted")));
        }

        #[test]
        fn synthetic_rules_are_css_only_and_bounded() {
            let report = build_report().expect("fixture rules should compile");
            assert!(report.synthetic_css.contains(".synthetic-promoted"));
            assert!(report.synthetic_css.contains("display: none !important"));
            assert!(!report.synthetic_css.contains("<script"));
            assert!(report.synthetic_css.len() <= MAX_CSS_BYTES);
        }

        #[test]
        fn generated_rule_action_is_fixed_and_cannot_supply_declarations() {
            let selector = "article[data-sponsored=\"true\"]";
            let generated = format!("{selector} {{ display: none !important; }}");
            assert_eq!(generated, "article[data-sponsored=\"true\"] { display: none !important; }");
        }
    }
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> { probe::run() }
