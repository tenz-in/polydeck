# F6.1B document-scroll Feed Rewind probe

Windows-only isolated Tauri/WebView2 prototype. It uses four bundled synthetic
fixture documents, no external navigation, no commands or capabilities, and a
mandatory `--user-data-root` directory. Each fixture has its own disposable
WebView2 profile directory. It never reads any Polydeck product profile. The
scroll operation is one bounded host-generated call to the standard
`window.scrollBy(0, numericDelta)` API at a time; it does not accept script text
or inject a persistent script.

Build from the repository root:

```powershell
cargo build --offline --release --manifest-path spikes/f6_1_feed_rewind/Cargo.toml --target-dir target/f6_1_feed_rewind
```

Run from the repository root with a new disposable root (the root directory must
exist before launch):

```powershell
$root = Join-Path (Resolve-Path 'target/f6_1_feed_rewind').Path 'run-01'
New-Item -ItemType Directory -Force -Path $root | Out-Null
& 'target/f6_1_feed_rewind/release/polydeck-f6-1-feed-rewind-probe.exe' --user-data-root $root
```

Use the native window menu to select a fixture column, then choose Feed Rewind
→ Soft/Medium/Strong/Extreme. The target document visibly reports only
synthetic scroll pixels, event count, and item count. Rewind is limited to 60
viewport steps, 4,096 CSS pixels per step, a 35-second deadline, and a bounded
180 ms loading pause between steps. Cancel Rewind stops at the next call
boundary. Navigation and same-URL reload increment the host-owned document
generation and cancel the selected operation. The Reload same fixture button
and Close selected fixture view menu action support race/lifecycle tests. Close
the window normally. Numeric timing and scroll results are written to
`f6-1-runtime.jsonl` below the explicit disposable root.

Fixtures: column 1 is a long static page, column 2 appends synthetic entries
near its end, column 3 is a nested scroll container with outer-page scrolling
disabled, and column 4 is an independent static feed. The root-only API cannot
scroll the nested container; this is intentionally exposed as a limitation.
Intensity distances are provisional calibration targets. Close the probe
normally before removing its disposable root.
