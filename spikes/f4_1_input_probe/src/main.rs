#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("This runtime probe is Windows-only.");
}

#[cfg(windows)]
mod windows_probe {
    use std::{
        env,
        fs::{self, OpenOptions},
        io::Write,
        path::PathBuf,
        sync::{Arc, Mutex},
    };

    use tauri::{LogicalPosition, LogicalSize, WebviewBuilder, WebviewUrl, Window};
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{GetKeyState, VK_MENU},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SUBCLASSPROC, SetWindowSubclass},
            WindowsAndMessaging::{WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_NCDESTROY},
        },
    };

    const SUBCLASS_ID: usize = 0x5044_4634;

    #[derive(Default)]
    struct WheelCounts {
        vertical: u32,
        vertical_alt: u32,
        horizontal: u32,
        horizontal_alt: u32,
    }

    struct ProbeState {
        report_path: PathBuf,
        counts: Mutex<WheelCounts>,
    }

    fn user_data_root() -> Result<PathBuf, String> {
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--user-data-root" {
                return args
                    .next()
                    .map(PathBuf::from)
                    .ok_or_else(|| "--user-data-root requires a path".to_owned());
            }
        }
        Err("Pass --user-data-root <disposable-directory>; no default profile path is used.".into())
    }

    unsafe extern "system" fn parent_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        subclass_id: usize,
        ref_data: usize,
    ) -> LRESULT {
        let state = unsafe { &*(ref_data as *const Arc<ProbeState>) };
        if msg == WM_MOUSEWHEEL || msg == WM_MOUSEHWHEEL {
            let alt = unsafe { GetKeyState(VK_MENU as i32) < 0 };
            if let Ok(mut counts) = state.counts.lock() {
                match (msg, alt) {
                    (WM_MOUSEWHEEL, true) => counts.vertical_alt += 1,
                    (WM_MOUSEWHEEL, false) => counts.vertical += 1,
                    (WM_MOUSEHWHEEL, true) => counts.horizontal_alt += 1,
                    (WM_MOUSEHWHEEL, false) => counts.horizontal += 1,
                    _ => {}
                }
                let caption = format!(
                    "F4.1 input probe | wheel {} | Alt+wheel {} | horizontal {} | Alt+horizontal {}",
                    counts.vertical, counts.vertical_alt, counts.horizontal, counts.horizontal_alt
                );
                let wide: Vec<u16> = caption.encode_utf16().chain(std::iter::once(0)).collect();
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowTextW(hwnd, wide.as_ptr())
                };
            }
            if msg == WM_MOUSEWHEEL && alt {
                // Prototype behavior only: consume Alt+vertical wheel at the native owner.
                // The production gesture implementation is not part of this spike.
                return 0;
            }
        }

        if msg == WM_NCDESTROY {
            unsafe { RemoveWindowSubclass(hwnd, Some(parent_proc), subclass_id) };
            let boxed = ref_data as *mut Arc<ProbeState>;
            let state = unsafe { Box::from_raw(boxed) };
            let counts = state.counts.lock().ok();
            let serialized = counts
                .as_deref()
                .map(|value| format!(
                    "{{\"vertical\":{},\"vertical_alt\":{},\"horizontal\":{},\"horizontal_alt\":{}}}\n",
                    value.vertical, value.vertical_alt, value.horizontal, value.horizontal_alt
                ))
                .unwrap_or_else(|| "{}\n".to_owned());
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&state.report_path)
            {
                let _ = file.write_all(serialized.as_bytes());
                let _ = file.flush();
            }
        }

        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    fn install_probe(window: &Window, state: Arc<ProbeState>) -> Result<(), String> {
        let hwnd = window.hwnd().map_err(|error| error.to_string())?.0;
        let owned = Box::new(state);
        let ref_data = Box::into_raw(owned) as usize;
        let callback: SUBCLASSPROC = Some(parent_proc);
        let installed = unsafe { SetWindowSubclass(hwnd, callback, SUBCLASS_ID, ref_data) };
        if installed == 0 {
            unsafe { drop(Box::from_raw(ref_data as *mut Arc<ProbeState>)) };
            return Err("SetWindowSubclass failed".into());
        }
        Ok(())
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let root = user_data_root().map_err(std::io::Error::other)?;
        fs::create_dir_all(&root)?;
        let profile_root = root.join("webview2-profile");
        fs::create_dir_all(&profile_root)?;
        let report_path = root.join("wheel-events.json");
        let probe = Arc::new(ProbeState {
            report_path,
            counts: Mutex::new(WheelCounts::default()),
        });

        tauri::Builder::default()
            .setup(move |app| {
                let window = tauri::WindowBuilder::new(app, "f4-input-probe")
                    .title("F4.1 input probe")
                    .inner_size(1080.0, 760.0)
                    .build()?;

                // Three non-overlapping 520-DIP native views deliberately extend 32 DIP
                // beyond the left and right client edges. Windows should clip those edges.
                let placements = [-32.0, 488.0, 1008.0];
                for (index, x) in placements.into_iter().enumerate() {
                    let builder = WebviewBuilder::new(
                        format!("fixture-{}", index + 1),
                        WebviewUrl::App("wheel_fixture.html".into()),
                    )
                    .use_https_scheme(true)
                    .data_directory(profile_root.clone())
                    .devtools(false);
                    window.add_child(
                        builder,
                        LogicalPosition::new(x, 0.0),
                        LogicalSize::new(520.0, 710.0),
                    )?;
                }
                install_probe(&window, probe.clone()).map_err(std::io::Error::other)?;
                Ok(())
            })
            .build(tauri::generate_context!())?
            .run(|_, _| {});
        Ok(())
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = windows_probe::run() {
        eprintln!("F4.1 input probe failed: {error}");
        std::process::exit(1);
    }
}
