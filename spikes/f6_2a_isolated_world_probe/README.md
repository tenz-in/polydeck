# F6.2A isolated-world probe

This is a Windows-only, synthetic-only experiment. It is not linked into the Polydeck application and uses a required disposable WebView2 data root. It has no remote debugging port, Tauri invoke commands, host objects, or external navigation permission.

The F6.2B callback gate is intentionally fail-closed: a one-second Rust wait timeout does not release the single outstanding-request lease. It is released only by the actual WebView2 completion callback. If that callback never arrives, further Rewind requests stay disabled until the process exits; there is no retry or guessed cancellation.

## Reproduce on a normal Windows host

From the repository root, run:

```powershell
$root = Join-Path (Resolve-Path '.').Path 'target\f6_2a_isolated_world_probe\owner-run'
New-Item -ItemType Directory -Force -Path $root | Out-Null
cargo run --release --manifest-path spikes/f6_2a_isolated_world_probe/Cargo.toml --target-dir target/f6_2a_isolated_world_probe -- --user-data-root $root
```

The app creates four local synthetic views. Select **Target synthetic column 1** from the native window menu, then **Feed Rewind → Soft**. The fixture replaces the page world's `window.scrollBy` with a harmless no-op and exposes a synthetic DOM marker. A successful isolated-world run must append a line to:

`target\f6_2a_isolated_world_probe\owner-run\f6-2a-runtime.jsonl`

```text
isolated_probe page_global_absent=true dom_shared=true page_patch_calls=0
```

The following `step` records must show positive `moved_css` values and the final `finish` record must report a positive `total_moved_css`. This proves only that the isolated synthetic WebView2 probe can see the shared DOM while not seeing the page global or invoking the page's patched scroll function. It does not validate production lifecycle, hostile live sites, cancellation races, or the security of any production integration.

Close the probe normally after collecting the log. The selected profile root is disposable; do not point it at a Polydeck or browser profile.
