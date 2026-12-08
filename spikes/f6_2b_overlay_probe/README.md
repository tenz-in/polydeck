# F6.2B native overlay probe

Windows-only synthetic prototype. It is separate from Polydeck production and uses four bundled fixture documents. Every WebView gets its own profile directory below the required disposable `--user-data-root`. There are no Tauri invoke commands, remote navigation routes, site scripts or external URLs.

## Run on a normal Windows host

From the repository root, create a fresh profile root and launch:

```powershell
$root = Join-Path (Resolve-Path '.').Path ("target\f6_2b_overlay_probe\owner-run-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $root | Out-Null
cargo run --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe -- --user-data-root $root
```

The application menu offers four synthetic column targets, Soft/Medium/Strong/Extreme bounded fixture runs, Previous/Next horizontal segment, and native Cancel. Click a target, start an intensity, then test the native Cancel button while the overlay is visible. Resize/move the window and switch horizontal segments during a run. Close the app normally. The JSONL trace is written to `$root\f6-2b-overlay-runtime.jsonl`.

Expected startup evidence includes `ready ... overlay_first_in_z_order=true` and `layout ... overlay_aligned=true`. For an operation, expect `overlay_show`, then `overlay_hide ... outcome=complete|cancelled`. These records establish harness events only; the owner must visually verify the overlay is actually above the synthetic WebViews, clipped to one column, translucent, and clickable. No profile other than the newly created disposable root is used.

## Build/test

```powershell
cargo test --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe
cargo build --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe
```

