# F6.1 native Feed Rewind probe

Windows-only isolated Tauri/WebView2 prototype. It uses four bundled synthetic
fixture documents, no external navigation, no commands or capabilities, and a
mandatory `--user-data-root` directory. Each fixture has its own disposable
WebView2 profile directory. It never reads any Polydeck product profile.

Build from the repository root:

```powershell
cargo build --offline --release --manifest-path spikes/f6_1_feed_rewind/Cargo.toml --target-dir target/f6_1_feed_rewind
```

Run from the repository root with a new disposable root:

```powershell
target/f6_1_feed_rewind/release/polydeck-f6-1-feed-rewind-probe.exe --user-data-root target/f6_1_feed_rewind/run-01
```

Use the native window menu to select a fixture column, then choose Feed Rewind
→ Soft/Medium/Strong/Extreme. The target document visibly reports only
synthetic scroll pixels, event count, and item count. The Cancel Rewind menu
item stops the next bounded batch. Close the window normally. Numeric timing
and dispatch results are written to `f6-1-runtime.jsonl` below the explicit
disposable root.

Fixtures: column 1 is a long static page, column 2 appends synthetic entries
near its end, column 3 has a nested scroll container, and column 4 is an
independent static feed. Intensity distances are provisional calibration
targets. Close the probe normally before removing its disposable root.
