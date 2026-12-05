# Polydeck+

**Your web. In parallel.**

Polydeck+ is an open-source, reading-first workspace browser that brings your favourite information sources together in a single, customisable multi-column interface.

Instead of recreating social media platforms through proprietary APIs, Polydeck+ displays their original websites using independent native WebViews.

## Vision

One workspace. Multiple sources. Less switching.

Polydeck+ is designed for people who primarily read, explore and consume information rather than publish content.

## Core Features

- Independent, side-by-side web columns
- Persistent authentication sessions
- Shared and isolated browser profiles
- Customisable column layouts
- Independent navigation and scrolling
- Persistent workspaces
- Local-first architecture
- No dedicated backend
- No platform-specific API dependencies
- No web scraping

## Supported Platforms

| Platform | Content | Priority |
|---|---|---|
| Bluesky | Main feed, lists, custom feeds | Primary |
| Reddit | Home feed, communities | Primary |
| RSS / Atom | Individual feeds | Planned |
| LinkedIn | Main feed | Optional |
| Other websites | Generic web columns | Compatibility dependent |

## Design Principles

- **Reading-first** — Focus on information consumption.
- **Local-first** — Keep workspace and session data on the user's device.
- **Privacy-conscious** — No centralised account or data infrastructure.
- **Native-first** — Render original websites using native WebViews.
- **Lightweight by design** — Minimise dependencies and unnecessary complexity.
- **Platform-independent vision** — Build solid foundations before expanding to additional platforms.

## Technology

- Rust
- Tauri 2
- Microsoft Edge WebView2
- HTML, CSS and JavaScript
- Local JSON configuration

## Roadmap

- [x] Phase A — Technical feasibility study
- [x] Phase B — Detailed architecture and design
- [ ] Phase C — Technical validation
- [ ] Phase D — Functional proof of concept
- [ ] Phase E — Post-PoC evaluation
- [ ] Windows desktop release
- [ ] Android smartphone and tablet support
- [ ] Optional Chromium browser extension

## Development Status

Polydeck+ is currently in early development.

The initial technical prototype successfully renders multiple independent native WebViews, including authenticated Bluesky and Reddit feeds.

Security, performance, session persistence and long-term stability are still undergoing validation.

The project is not yet ready for production use.

## License

Apache License 2.0.

## Disclaimer

Polydeck+ is an independent open-source project and is not affiliated with Bluesky, Reddit, LinkedIn or any other third-party platform.

Third-party website compatibility depends on the respective platforms and their policies.

---

**Polydeck+ — Your web. In parallel.**
