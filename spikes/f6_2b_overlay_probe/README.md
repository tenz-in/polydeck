# F6.2B native overlay probe

Windows-only synthetic prototype. It is separate from Polydeck production and uses four bundled fixture documents. Every WebView gets its own profile directory below the required disposable `--user-data-root`. There are no Tauri invoke commands, remote navigation routes, site scripts or external URLs.

## Run on a normal Windows host

From the repository root, build and launch with one disposable root per run:

```powershell
cargo build --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe
& .\spikes\f6_2b_overlay_probe\run-overlay-probe.ps1
```

The launcher locates the release executable relative to the repository, creates a unique disposable profile root, quotes the path (the repository path contains a space), waits for the application process, and prints its exit code and trace. It does not use a normal Polydeck or Edge profile and does not bypass PowerShell execution policy. The executable itself requires `--user-data-root`; an omitted or invalid argument now produces a visible startup error.

Startup diagnosis and owner reproduction instructions are documented in [F6_2B_STARTUP_FIX.md](../../../docs/evidence/f6/F6_2B_STARTUP_FIX.md).

The application menu offers four synthetic column targets, Soft/Medium/Strong/Extreme bounded fixture runs, Previous/Next horizontal segment, and native Cancel. Each Rewind run now uses a WebView2 isolated JavaScript world and records measured `scrollY` movement; it does not count a successful dispatch as a successful scroll. The first synthetic fixture deliberately replaces `window.scrollBy` in the page's main world so the test also confirms isolation. The native overlay remains visible through the operation and is removed on completion, cancellation, failure or end-of-content. The JSONL trace is written to `$root\f6-2b-overlay-runtime.jsonl`.

To start a real bounded Strong operation on synthetic column 1 as soon as the document is ready, use:

```powershell
& .\spikes\f6_2b_overlay_probe\run-overlay-probe.ps1 -RewindDemoOnStart
```

Without the switch, start an intensity through the native **Run bounded synthetic rewind** menu. The historical `--overlay-demo-on-start` executable flag is retained as an alias, but now starts the actual scroll operation instead of an overlay-only timer.

Expected operation records include `rewind_start`, bounded `rewind_step` records with requested and measured CSS-pixel movement, then `rewind_finish ... outcome=complete|cancelled|shutdown|navigation-generation-changed|target-changed|end-of-content|...`. A successful result has `calls > 0` and `moved_css > 0`; dispatch-only success is not reported as completion. No profile other than the newly created disposable root is used.

The F6.2B functional stabilization run confirmed that native menu selection reaches the owner-window handler, the WebView2 isolated-world operation moves actual synthetic content, and the layered overlay tracks an off-screen selected target after the harness reveals it. A 60-step Extreme run moved 44,400 CSS px; a native overlay Cancel hit stopped another run at 44 steps / 32,560 CSS px. Native-menu cancellation was also observed. The first fixture's main-world `window.scrollBy` patch remained untouched (`main_world_patch_calls=0`). Runtime movement during resize or horizontal navigation, exact focus restoration, mixed-monitor placement, reduced-motion handling, and process-family attribution remain pending. These results do not authorize production integration or external-site testing.

## Build/test

```powershell
cargo test --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe
cargo build --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe
```

