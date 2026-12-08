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

The application menu offers four synthetic column targets, Soft/Medium/Strong/Extreme bounded fixture runs, Previous/Next horizontal segment, and native Cancel. Click a target, start an intensity, then test the native Cancel button while the overlay is visible. Resize/move the window and switch horizontal segments during a run. Close the app normally. The JSONL trace is written to `$root\f6-2b-overlay-runtime.jsonl`.

Expected startup evidence includes `ready ... overlay_surface=owned-nonactivating-layered-popup overlay_native_z_order=not-enumerated` and `layout ... overlay_aligned=true`. The trace does not enumerate an owned top-level popup among the owner's child HWNDs; verify its stacking, target clipping, translucency, and click behavior visually. For an operation, expect `overlay_show`, then `overlay_hide ... outcome=complete|cancelled`. No profile other than the newly created disposable root is used.

The current synthetic review run confirmed the popup visually above one WebView, a working native Cancel action, and independent scrolling in an adjacent view. Runtime movement across a resize or horizontal workspace change, exact focus restoration, mixed-monitor placement, reduced-motion handling, and process-family cleanup remain pending. These results do not authorize production integration or external-site testing.

## Build/test

```powershell
cargo test --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe
cargo build --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe
```

