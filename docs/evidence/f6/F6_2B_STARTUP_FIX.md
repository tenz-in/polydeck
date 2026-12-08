# F6.2B — Overlay Prototype Startup Fix

**Baseline requested:** `3d30b79`
**Working source:** `1f336b9` plus the startup diagnostics in this change
**Scope:** isolated Windows synthetic prototype only. Production code, permissions, profiles, and dependencies are unchanged.

## Finding

The owner's reported immediate exit could not be reproduced as a repeatable application failure on the available Windows runtime. A monitored release launch with a new explicit disposable root remained alive for at least 12 seconds, exposed the expected `F6.2B — Synthetic Native Overlay Prototype` main-window handle, and recorded all four fixture WebViews, overlay initialization, the GIF frame count, initial layout, and menu setup. The app uses no normal Polydeck or Edge profile in this run.

An earlier agent-run launch stopped with an incomplete trace while a GUI child was launched from an execution command that then returned. The execution harness does not preserve detached GUI children reliably after its parent command ends. That incomplete record is therefore **INCONCLUSIVE** and is not evidence of an application crash. No process exit code was available from the owner's failed run, so the original failure cause is not conclusively established.

The actionable source defect was that release builds use the Windows GUI subsystem and failures were sent only to `eprintln!`. Errors such as a missing `--user-data-root`, an unwritable disposable root, a Tauri setup error, or a GIF load failure could therefore look like a silent instant exit. Startup also logged only a broad `fixture-create` marker, making it difficult to tell whether failure occurred while preparing a profile, constructing a Wry builder, or calling `add_child`.

## Comparison with F6.2A

Both prototypes create a Tauri owner window first, then four native Tauri/Wry WebViews using the application scheme and separate per-view data directories beneath an explicitly supplied root. F6.2A then installs its test menu. F6.2B additionally initializes the Win32 owned layered popup and decodes the clock GIF after all four WebViews have been added, then creates its menu. A successful monitored F6.2B run reached `overlay-created` with 91 GIF frames and completed the menu setup. This rules out the layered window and GIF as the cause of that successful startup; it does not prove those stages cannot fail on another run.

## Correction

- Release startup failures now show a native error dialog instead of disappearing into an unavailable console.
- The JSONL trace records the process ID, each WebView profile/builder/`add_child` stage, Tauri setup failure stage and error, GIF asset presence, and the decoded GIF frame count. Panic detection is recorded without dumping panic payloads or page content.
- The error dialog points to the trace when the disposable root was accepted. Argument or root validation errors occur before a run trace can be opened, and are now shown directly in the dialog.
- Added `spikes/f6_2b_overlay_probe/run-overlay-probe.ps1`. It creates a fresh root below the ignored `target` directory, quotes it correctly, launches the exact release executable, and reports the direct process exit code and trace. It does not change execution policy, touch real profiles, or clean up diagnostic data automatically.
- No WebView, Win32 overlay, profile, or security architecture was changed. The actual overlay/GIF path remains the previously verified implementation.

## Verification

| Check | Result |
|---|---|
| Release unit tests | **PASS — 3/3** |
| Release build | **PASS** — executable at `target/f6_2b_overlay_probe/release/polydeck-f6-2b-native-overlay-probe.exe` |
| Monitored launch from a different working directory with fresh root | **PASS — agent runtime**; process remained alive for 12 seconds and logged all setup stages through menu attachment |
| Exact PowerShell launcher | **PASS — agent runtime**; it created a unique root, passed the quoted argument, displayed the window, and printed exit code 0 plus the trace |
| Visible synthetic content | **PASS — agent visual inspection**; the window showed the independent fixture columns and native menu, with no external content |
| GIF decoder and overlay construction | **PASS — agent runtime**; 91 frames loaded and `overlay-created` logged |
| Normal close of the corrected release | **PASS — agent runtime**; Alt+F4 closed the window, the app exited with code 0, and the trace ended `exit=normal` |
| Missing-root error path | **PASS — agent visual inspection**; an argument-free launch displayed a clear message that no default profile is used. The dialog now correctly explains that no trace exists before a valid root is accepted |
| Reproduction of owner's exact failure | **INCONCLUSIVE** — owner command and exit status were not available; no repeatable code failure established |
| Owner review of corrected launch | **PENDING** |
| WebView2 process-family cleanup | **PENDING** — this follow-up verified the app process's normal close only, not every WebView2 child process |

No WebView2 process was force-terminated. Test roots remain disposable evidence under ignored `target`; existing user profiles were not accessed.

## Owner launch

After building, from the repository root in PowerShell:

```powershell
& .\spikes\f6_2b_overlay_probe\run-overlay-probe.ps1
```

The script prints the fresh root and trace path. Expected startup trace ends with `setup stage=menu-attach` after `ready ... asset_frames=91`. If startup fails, a native dialog names the failed stage and trace. Keep the run root and send only the trace lines if it fails; do not share profile contents.

Direct executable path:

`target\f6_2b_overlay_probe\release\polydeck-f6-2b-native-overlay-probe.exe`

## Decision

The release executable now has an unambiguous disposable launcher and visible, stage-specific failure reporting. The monitored runtime reaches a usable-window initialization path and closes normally. The owner-reported failure still needs one launch using the supplied script to confirm that this resolves their case. This remains an isolated feasibility prototype; production Feed Rewind is not authorized.
