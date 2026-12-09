#![cfg(windows)]

use std::{
    ffi::c_void,
    mem,
    path::Path,
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT, SIZE},
    Graphics::{
        Gdi::{
            AC_SRC_ALPHA, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, ClientToScreen,
            CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
        },
        GdiPlus::{
            FontStyleRegular, FrameDimensionTime, GdipCreateBitmapFromFile, GdipCreateFont,
            GdipCreateFontFamilyFromName, GdipCreateFromHDC, GdipCreateSolidFill, GdipDeleteBrush,
            GdipDeleteFont, GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeleteStringFormat,
            GdipDrawImageRectI, GdipDrawString, GdipFillRectangleI, GdipGraphicsClear,
            GdipImageGetFrameCount, GdipImageSelectActiveFrame, GdipSetSmoothingMode,
            GdipSetStringFormatAlign, GdipStringFormatGetGenericDefault, GdiplusShutdown,
            GdiplusStartup, GdiplusStartupInput, GpBitmap, GpBrush, GpFont, GpFontFamily,
            GpGraphics, GpImage, GpSolidFill, GpStringFormat, RectF, SmoothingModeAntiAlias,
            StringAlignmentCenter, UnitPixel,
        },
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
    UI::WindowsAndMessaging::{
        CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
        GWLP_WNDPROC, GetClientRect, GetWindowLongPtrW, HWND_TOP, KillTimer, MA_NOACTIVATE,
        PostMessageW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetTimer, SetWindowLongPtrW,
        SetWindowPos, ShowWindow, UpdateLayeredWindow, WM_APP, WM_CAPTURECHANGED, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_NCDESTROY, WM_TIMER, WNDPROC, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    },
};

const WM_OVERLAY_SHOW: u32 = WM_APP + 21;
const WM_OVERLAY_HIDE: u32 = WM_APP + 22;
const WM_OVERLAY_SCALE: u32 = WM_APP + 23;
const WM_OVERLAY_POSITION: u32 = WM_APP + 24;
const TIMER: usize = 7;
// The bundled 91-frame GIF uses 30 ms per frame. The operation limit is 35 s;
// this watchdog leaves margin for one bounded 1.2 s native callback and UI scheduling.
const TIMER_MS: u32 = 30;
const OPERATION_MS: u128 = 40_000;
const TRANSITION_MS: u128 = 150;
const SCRIM_ALPHA: u32 = 166;

#[derive(Clone, Copy, Debug)]
struct OverlayLayout {
    ui_scale: f32,
    icon_x: i32,
    icon_y: i32,
    icon_size: i32,
    label_y: f32,
    label_height: f32,
    intensity_y: f32,
    intensity_height: f32,
    button: (i32, i32, i32, i32),
    #[cfg(test)]
    group_top: i32,
    #[cfg(test)]
    group_bottom: i32,
}

fn overlay_layout(width: i32, height: i32, dpi_scale: f32) -> OverlayLayout {
    const ICON: f32 = 64.0;
    const BUTTON_WIDTH: f32 = 160.0;
    const GROUP_HEIGHT: f32 = 197.0;
    const HORIZONTAL_MARGIN: f32 = 16.0;
    const VERTICAL_MARGIN: f32 = 16.0;

    let width = width.max(1);
    let height = height.max(1);
    let dpi_scale = dpi_scale.clamp(0.5, 4.0);
    let logical_width = width as f32 / dpi_scale;
    let logical_height = height as f32 / dpi_scale;
    let width_fit = ((logical_width - HORIZONTAL_MARGIN).max(1.0) / BUTTON_WIDTH).min(1.0);
    let height_fit = ((logical_height - VERTICAL_MARGIN).max(1.0) / GROUP_HEIGHT).min(1.0);
    let ui_scale = dpi_scale * width_fit.min(height_fit).max(0.01);
    let group_height = GROUP_HEIGHT * ui_scale;
    let group_top = ((height as f32 - group_height) / 2.0).max(0.0);
    let icon_size = (ICON * ui_scale).round().max(1.0) as i32;
    let icon_y = group_top.round() as i32;
    let label_y = group_top + (ICON + 16.0) * ui_scale;
    let intensity_y = group_top + (ICON + 16.0 + 34.0) * ui_scale;
    let button_y = group_top + 155.0 * ui_scale;
    let button_width = (BUTTON_WIDTH * ui_scale).round().max(1.0) as i32;
    let button_height = (42.0 * ui_scale).round().max(1.0) as i32;
    let button_x = ((width - button_width) / 2).max(0);
    let button_top = button_y.round().max(0.0) as i32;

    OverlayLayout {
        ui_scale,
        icon_x: ((width - icon_size) / 2).max(0),
        icon_y,
        icon_size,
        label_y,
        label_height: 28.0 * ui_scale,
        intensity_y,
        intensity_height: 25.0 * ui_scale,
        button: (
            button_x,
            button_top,
            button_x + button_width,
            button_top + button_height,
        ),
        #[cfg(test)]
        group_top: icon_y,
        #[cfg(test)]
        group_bottom: (group_top + group_height).round() as i32,
    }
}

fn should_begin_fade(active: bool, cancelled: bool, elapsed_ms: u128, fading_out: bool) -> bool {
    active && (cancelled || elapsed_ms >= OPERATION_MS) && !fading_out
}

pub struct OverlayHandle {
    hwnd: isize,
    state_ptr: isize,
    cancel: Arc<AtomicBool>,
    cancel_button_clicked: Arc<AtomicBool>,
    pending_bounds: Arc<Mutex<(i32, i32, i32, i32)>>,
    destroyed: AtomicBool,
}

impl OverlayHandle {
    pub unsafe fn create(
        parent: HWND,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        scale: f32,
        gif_path: &Path,
    ) -> Result<Self, String> {
        let mut token = 0usize;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let status = unsafe { GdiplusStartup(&mut token, &input, ptr::null_mut()) };
        if status != 0 {
            return Err(format!("GDI+ startup status {status}"));
        }

        let path: Vec<u16> = gif_path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut image: *mut GpBitmap = ptr::null_mut();
        let status = unsafe { GdipCreateBitmapFromFile(path.as_ptr(), &mut image) };
        if status != 0 || image.is_null() {
            unsafe {
                GdiplusShutdown(token);
            }
            return Err(format!("GIF load status {status}"));
        }
        let mut frame_count = 1u32;
        let _ = unsafe {
            GdipImageGetFrameCount(
                image.cast::<GpImage>(),
                &FrameDimensionTime,
                &mut frame_count,
            )
        };
        let frame_count = frame_count.clamp(1, 128);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_button_clicked = Arc::new(AtomicBool::new(false));
        let pending_bounds = Arc::new(Mutex::new((x, y, width, height)));
        let state = Box::new(OverlayState {
            width: width.max(1),
            height: height.max(1),
            scale: scale.max(0.5),
            image,
            frame_count,
            frame: 0,
            gdiplus_token: token,
            cancel: cancel.clone(),
            cancel_button_clicked: cancel_button_clicked.clone(),
            pending_bounds: pending_bounds.clone(),
            cancel_pressed: false,
            active: false,
            fading_out: false,
            shown_at: None,
            fade_at: None,
            intensity: 0,
            dc: ptr::null_mut(),
            bitmap: ptr::null_mut(),
            old_bitmap: ptr::null_mut(),
            bits: ptr::null_mut(),
            previous_proc: None,
            parent: parent as isize,
        });
        let state_ptr = Box::into_raw(state);
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        let static_class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
        let mut screen = POINT { x, y };
        unsafe { ClientToScreen(parent, &mut screen) };
        // The custom layered-child path failed to create reliably in this
        // Tauri host, and UpdateLayeredWindow is intended for top-level
        // layered windows. Use a non-activating owned popup and clip it to the
        // owner client area so it covers only the selected native column.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                static_class.as_ptr(),
                ptr::null(),
                WS_POPUP,
                screen.x,
                screen.y,
                width.max(1),
                height.max(1),
                parent,
                ptr::null_mut(),
                instance,
                ptr::null_mut(),
            )
        };
        if hwnd.is_null() {
            unsafe {
                let mut state = Box::from_raw(state_ptr);
                cleanup(&mut state);
            }
            return Err("CreateWindowExW failed for owned layered popup overlay".into());
        }
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
            let previous_proc =
                SetWindowLongPtrW(hwnd, GWLP_WNDPROC, window_proc as *const () as isize);
            (*(state_ptr as *mut OverlayState)).previous_proc = mem::transmute(previous_proc);
        }
        let overlay = Self {
            hwnd: hwnd as isize,
            state_ptr: state_ptr as isize,
            cancel,
            cancel_button_clicked,
            pending_bounds,
            destroyed: AtomicBool::new(false),
        };
        overlay.reposition(x, y, width, height);
        Ok(overlay)
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn cancel_button_clicked(&self) -> bool {
        self.cancel_button_clicked.load(Ordering::SeqCst)
    }

    pub fn show(&self, intensity: u32) {
        if self.destroyed.load(Ordering::Acquire) {
            return;
        }
        self.cancel.store(false, Ordering::SeqCst);
        self.cancel_button_clicked.store(false, Ordering::SeqCst);
        unsafe {
            PostMessageW(
                self.hwnd as HWND,
                WM_OVERLAY_SHOW,
                intensity.min(3) as usize,
                0,
            );
        }
    }

    pub fn hide(&self) {
        if self.destroyed.load(Ordering::Acquire) {
            return;
        }
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_OVERLAY_HIDE, 0, 0);
        }
    }

    pub fn reposition(&self, x: i32, y: i32, width: i32, height: i32) {
        if self.destroyed.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut pending) = self.pending_bounds.lock() {
            *pending = (x, y, width.max(1), height.max(1));
        }
        unsafe {
            let _ = PostMessageW(self.hwnd as HWND, WM_OVERLAY_POSITION, 0, 0);
        }
    }

    pub fn update_scale(&self, scale: f32) {
        if self.destroyed.load(Ordering::Acquire) {
            return;
        }
        unsafe {
            let _ = PostMessageW(
                self.hwnd as HWND,
                WM_OVERLAY_SCALE,
                scale.to_bits() as usize,
                0,
            );
        }
    }
}

impl Drop for OverlayHandle {
    fn drop(&mut self) {}
}

impl OverlayHandle {
    pub fn destroy(&self) {
        if self.destroyed.swap(true, Ordering::AcqRel) {
            return;
        }
        unsafe {
            if DestroyWindow(self.hwnd as HWND) == 0 {
                // Keep the window state allocated if Win32 refuses destruction;
                // a live window procedure may still reference it.
                self.destroyed.store(false, Ordering::Release);
                return;
            }
            let state_ptr = self.state_ptr as *mut OverlayState;
            if !state_ptr.is_null() {
                cleanup(&mut *state_ptr);
                drop(Box::from_raw(state_ptr));
            }
        }
    }
}

struct OverlayState {
    width: i32,
    height: i32,
    scale: f32,
    image: *mut GpBitmap,
    frame_count: u32,
    frame: u32,
    gdiplus_token: usize,
    cancel: Arc<AtomicBool>,
    cancel_button_clicked: Arc<AtomicBool>,
    pending_bounds: Arc<Mutex<(i32, i32, i32, i32)>>,
    cancel_pressed: bool,
    active: bool,
    fading_out: bool,
    shown_at: Option<Instant>,
    fade_at: Option<Instant>,
    intensity: u32,
    dc: windows_sys::Win32::Graphics::Gdi::HDC,
    bitmap: windows_sys::Win32::Graphics::Gdi::HBITMAP,
    old_bitmap: windows_sys::Win32::Graphics::Gdi::HGDIOBJ,
    bits: *mut c_void,
    previous_proc: WNDPROC,
    parent: isize,
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    unsafe {
        let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayState;
        if state_ptr.is_null() {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        let state = &mut *state_ptr;
        match message {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
            WM_OVERLAY_SHOW => {
                state.intensity = wparam.min(3) as u32;
                state.active = true;
                state.fading_out = false;
                state.shown_at = Some(Instant::now());
                state.fade_at = Some(Instant::now());
                let _ = SetTimer(hwnd, TIMER, TIMER_MS, None);
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = render(hwnd, state, 0.0);
                return 0;
            }
            WM_OVERLAY_HIDE => {
                state.fading_out = true;
                state.fade_at = Some(Instant::now());
                return 0;
            }
            WM_OVERLAY_SCALE => {
                state.scale = f32::from_bits(wparam as u32).clamp(0.5, 4.0);
                if state.active {
                    let _ = render(hwnd, state, 1.0);
                }
                return 0;
            }
            WM_OVERLAY_POSITION => {
                apply_pending_bounds(hwnd, state);
                return 0;
            }
            WM_LBUTTONDOWN => {
                let x = (lparam as u16 as i16) as i32;
                let y = ((lparam >> 16) as u16 as i16) as i32;
                let (left, top, right, bottom) = button_rect(state);
                if x >= left && x <= right && y >= top && y <= bottom {
                    state.cancel_pressed = true;
                    let _ = SetCapture(hwnd);
                    return 0;
                }
                return 0;
            }
            WM_LBUTTONUP => {
                let x = (lparam as u16 as i16) as i32;
                let y = ((lparam >> 16) as u16 as i16) as i32;
                let (left, top, right, bottom) = button_rect(state);
                let was_pressed = state.cancel_pressed;
                state.cancel_pressed = false;
                if was_pressed {
                    let _ = ReleaseCapture();
                    if x >= left && x <= right && y >= top && y <= bottom {
                        state.cancel_button_clicked.store(true, Ordering::SeqCst);
                        state.cancel.store(true, Ordering::SeqCst);
                    }
                }
                return 0;
            }
            WM_CAPTURECHANGED => {
                state.cancel_pressed = false;
                return 0;
            }
            windows_sys::Win32::UI::WindowsAndMessaging::WM_SIZE => {
                let width = (lparam as u32 & 0xFFFF) as i32;
                let height = ((lparam as u32 >> 16) & 0xFFFF) as i32;
                if width > 0 && height > 0 && (width != state.width || height != state.height) {
                    release_dib(state);
                    state.width = width;
                    state.height = height;
                    if state.active {
                        let _ = render(hwnd, state, 1.0);
                    }
                }
                return 0;
            }
            WM_TIMER if wparam == TIMER => {
                let now = Instant::now();
                if should_begin_fade(
                    state.active,
                    state.cancel.load(Ordering::SeqCst),
                    state.shown_at.map(|t| t.elapsed().as_millis()).unwrap_or(0),
                    state.fading_out,
                ) {
                    state.fading_out = true;
                    state.fade_at = Some(now);
                }
                if state.fading_out
                    && state
                        .fade_at
                        .is_some_and(|t| t.elapsed().as_millis() >= TRANSITION_MS)
                {
                    state.active = false;
                    state.fading_out = false;
                    let _ = KillTimer(hwnd, TIMER);
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    return 0;
                }
                if !state.active {
                    return 0;
                }
                let mut animated = 1i32;
                let animations_enabled = SystemParametersInfoW(
                    SPI_GETCLIENTAREAANIMATION,
                    0,
                    &mut animated as *mut _ as *mut c_void,
                    0,
                ) != 0
                    && animated != 0;
                if animations_enabled {
                    state.frame = if state.frame_count > 1 {
                        (state.frame + 1) % state.frame_count
                    } else {
                        0
                    };
                    let alpha = if state.fading_out {
                        1.0 - state
                            .fade_at
                            .map(|t| t.elapsed().as_secs_f32() * 1000.0 / TRANSITION_MS as f32)
                            .unwrap_or(1.0)
                    } else {
                        state
                            .fade_at
                            .map(|t| {
                                (t.elapsed().as_secs_f32() * 1000.0 / TRANSITION_MS as f32).min(1.0)
                            })
                            .unwrap_or(1.0)
                    };
                    let _ = render(hwnd, state, alpha.clamp(0.0, 1.0));
                } else if state.fading_out {
                    state.active = false;
                    let _ = KillTimer(hwnd, TIMER);
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    return 0;
                } else {
                    let _ = render(hwnd, state, 1.0);
                }
                return 0;
            }
            WM_NCDESTROY => {
                let previous_proc = state.previous_proc;
                cleanup(state);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                return previous_proc.map_or_else(
                    || DefWindowProcW(hwnd, message, wparam, lparam),
                    |proc| CallWindowProcW(Some(proc), hwnd, message, wparam, lparam),
                );
            }
            _ => {}
        }
        DefWindowProcW(hwnd, message, wparam, lparam)
    }
}

unsafe fn apply_pending_bounds(hwnd: HWND, state: &mut OverlayState) {
    let Ok((x, y, width, height)) = state.pending_bounds.lock().map(|bounds| *bounds) else {
        return;
    };
    let parent = state.parent as HWND;
    let mut client = RECT::default();
    if unsafe { GetClientRect(parent, &mut client) } == 0 {
        return;
    }
    let left = x.max(client.left);
    let top = y.max(client.top);
    let right = x.saturating_add(width).min(client.right);
    let bottom = y.saturating_add(height).min(client.bottom);
    if right <= left || bottom <= top {
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        return;
    }
    state.width = right - left;
    state.height = bottom - top;
    let mut screen = POINT { x: left, y: top };
    let _ = unsafe { ClientToScreen(parent, &mut screen) };
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOP,
            screen.x,
            screen.y,
            state.width.max(1),
            state.height.max(1),
            SWP_NOACTIVATE,
        )
    };
    if state.active {
        let _ = unsafe { render(hwnd, state, 1.0) };
    }
}

unsafe fn ensure_dib(state: &mut OverlayState) -> Result<(), String> {
    if !state.dc.is_null() && !state.bitmap.is_null() {
        return Ok(());
    }
    let mut info: BITMAPINFO = unsafe { mem::zeroed() };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: state.width,
        biHeight: -state.height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..Default::default()
    };
    state.dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
    state.bitmap =
        unsafe { CreateDIBSection(state.dc, &info, 0, &mut state.bits, ptr::null_mut(), 0) };
    if state.dc.is_null() || state.bitmap.is_null() || state.bits.is_null() {
        return Err("CreateDIBSection failed".into());
    }
    state.old_bitmap = unsafe { SelectObject(state.dc, state.bitmap) };
    Ok(())
}

unsafe fn release_dib(state: &mut OverlayState) {
    unsafe {
        if !state.dc.is_null() && !state.old_bitmap.is_null() {
            let _ = SelectObject(state.dc, state.old_bitmap);
        }
        if !state.bitmap.is_null() {
            let _ = DeleteObject(state.bitmap);
        }
        if !state.dc.is_null() {
            let _ = DeleteDC(state.dc);
        }
    }
    state.dc = ptr::null_mut();
    state.bitmap = ptr::null_mut();
    state.old_bitmap = ptr::null_mut();
    state.bits = ptr::null_mut();
}

unsafe fn render(hwnd: HWND, state: &mut OverlayState, fade: f32) -> Result<(), String> {
    unsafe {
        ensure_dib(state)?;
    }
    let mut graphics: *mut GpGraphics = ptr::null_mut();
    if unsafe { GdipCreateFromHDC(state.dc, &mut graphics) } != 0 || graphics.is_null() {
        return Err("GdipCreateFromHDC failed".into());
    }
    let _ = unsafe { GdipGraphicsClear(graphics, 0) };
    let _ = unsafe { GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias) };
    let mut scrim: *mut GpSolidFill = ptr::null_mut();
    let _ = unsafe { GdipCreateSolidFill((SCRIM_ALPHA << 24) | 0x000000, &mut scrim) };
    let _ = unsafe {
        GdipFillRectangleI(
            graphics,
            scrim.cast::<GpBrush>(),
            0,
            0,
            state.width,
            state.height,
        )
    };

    if state.frame_count > 1 {
        let _ = unsafe {
            GdipImageSelectActiveFrame(
                state.image.cast::<GpImage>(),
                &FrameDimensionTime,
                state.frame,
            )
        };
    }
    let layout = overlay_layout(state.width, state.height, state.scale);
    let _ = unsafe {
        GdipDrawImageRectI(
            graphics,
            state.image.cast::<GpImage>(),
            layout.icon_x,
            layout.icon_y,
            layout.icon_size,
            layout.icon_size,
        )
    };

    let mut family: *mut GpFontFamily = ptr::null_mut();
    let name = [83u16, 101, 103, 111, 101, 32, 85, 73, 0];
    let mut font: *mut GpFont = ptr::null_mut();
    let _ = unsafe { GdipCreateFontFamilyFromName(name.as_ptr(), ptr::null_mut(), &mut family) };
    let _ = unsafe {
        GdipCreateFont(
            family,
            17.0 * layout.ui_scale,
            FontStyleRegular,
            UnitPixel,
            &mut font,
        )
    };
    let mut text: *mut GpSolidFill = ptr::null_mut();
    let _ = unsafe { GdipCreateSolidFill(0xFFFFFFFF, &mut text) };
    let mut format: *mut GpStringFormat = ptr::null_mut();
    let _ = unsafe { GdipStringFormatGetGenericDefault(&mut format) };
    if !format.is_null() {
        let _ = unsafe { GdipSetStringFormatAlign(format, StringAlignmentCenter) };
    }
    let label = [82u16, 101, 119, 105, 110, 100, 105, 110, 103, 46, 46, 46];
    let intensity: [&[u16]; 4] = [
        &[83, 111, 102, 116],
        &[77, 101, 100, 105, 117, 109],
        &[83, 116, 114, 111, 110, 103],
        &[69, 120, 116, 114, 101, 109, 101],
    ];
    let intensity_name = intensity[state.intensity as usize];
    let label_rect = RectF {
        X: (4.0 * layout.ui_scale) as f32,
        Y: layout.label_y,
        Width: (state.width as f32 - 8.0 * layout.ui_scale).max(1.0),
        Height: layout.label_height,
    };
    let _ = unsafe {
        GdipDrawString(
            graphics,
            label.as_ptr(),
            label.len() as i32,
            font,
            &label_rect,
            format,
            text.cast::<GpBrush>(),
        )
    };
    let intensity_rect = RectF {
        X: (4.0 * layout.ui_scale) as f32,
        Y: layout.intensity_y,
        Width: (state.width as f32 - 8.0 * layout.ui_scale).max(1.0),
        Height: layout.intensity_height,
    };
    let _ = unsafe {
        GdipDrawString(
            graphics,
            intensity_name.as_ptr(),
            intensity_name.len() as i32,
            font,
            &intensity_rect,
            format,
            text.cast::<GpBrush>(),
        )
    };
    let (left, button_top, right, bottom) = layout.button;
    let mut button: *mut GpSolidFill = ptr::null_mut();
    let _ = unsafe { GdipCreateSolidFill(0xFF25313F, &mut button) };
    let _ = unsafe {
        GdipFillRectangleI(
            graphics,
            button.cast::<GpBrush>(),
            left,
            button_top,
            right - left,
            bottom - button_top,
        )
    };
    let cancel_text = [
        67u16, 97, 110, 99, 101, 108, 32, 82, 101, 119, 105, 110, 100,
    ];
    let cancel_rect = RectF {
        X: left as f32,
        Y: (button_top as f32) + (7.0 * layout.ui_scale),
        Width: (right - left) as f32,
        Height: ((bottom - button_top) as f32 - 8.0 * layout.ui_scale).max(1.0),
    };
    let _ = unsafe {
        GdipDrawString(
            graphics,
            cancel_text.as_ptr(),
            cancel_text.len() as i32,
            font,
            &cancel_rect,
            format,
            text.cast::<GpBrush>(),
        )
    };

    let _ = unsafe { GdipDeleteBrush(button.cast::<GpBrush>()) };
    let _ = unsafe { GdipDeleteBrush(text.cast::<GpBrush>()) };
    let _ = unsafe { GdipDeleteFont(font) };
    let _ = unsafe { GdipDeleteFontFamily(family) };
    if !format.is_null() {
        let _ = unsafe { GdipDeleteStringFormat(format) };
    }
    let _ = unsafe { GdipDeleteBrush(scrim.cast::<GpBrush>()) };
    let _ = unsafe { GdipDeleteGraphics(graphics) };

    let blend = BLENDFUNCTION {
        BlendOp: 0,
        BlendFlags: 0,
        SourceConstantAlpha: (fade.clamp(0.0, 1.0) * 255.0) as u8,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let source = POINT { x: 0, y: 0 };
    let size = SIZE {
        cx: state.width,
        cy: state.height,
    };
    let ok = unsafe {
        UpdateLayeredWindow(
            hwnd,
            ptr::null_mut(),
            ptr::null(),
            &size,
            state.dc,
            &source,
            0,
            &blend,
            2,
        )
    };
    if ok == 0 {
        return Err("UpdateLayeredWindow failed".into());
    }
    Ok(())
}

fn button_rect(state: &OverlayState) -> (i32, i32, i32, i32) {
    overlay_layout(state.width, state.height, state.scale).button
}

unsafe fn cleanup(state: &mut OverlayState) {
    unsafe {
        release_dib(state);
        if !state.image.is_null() {
            let _ = windows_sys::Win32::Graphics::GdiPlus::GdipDisposeImage(
                state.image.cast::<GpImage>(),
            );
            state.image = ptr::null_mut();
        }
        if state.gdiplus_token != 0 {
            GdiplusShutdown(state.gdiplus_token);
            state.gdiplus_token = 0;
        }
    }
}

use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

#[cfg(test)]
mod tests {
    use super::{SCRIM_ALPHA, overlay_layout, should_begin_fade};

    #[test]
    fn expired_operation_starts_one_fade_and_does_not_restart_it() {
        assert!(!should_begin_fade(true, false, 35_000, false));
        assert!(should_begin_fade(true, false, 40_000, false));
        assert!(!should_begin_fade(true, false, 40_030, true));
    }

    #[test]
    fn cancellation_starts_fade_once_and_inactive_overlay_does_not() {
        assert!(should_begin_fade(true, true, 10, false));
        assert!(!should_begin_fade(true, true, 26, true));
        assert!(!should_begin_fade(false, true, 40_000, false));
        assert!(!should_begin_fade(true, false, 39_999, false));
    }

    #[test]
    fn overlay_content_group_is_vertically_centered_at_normal_and_high_dpi() {
        for (width, height, dpi) in [(520, 700, 1.0), (1040, 1400, 2.0)] {
            let layout = overlay_layout(width, height, dpi);
            let center = (layout.group_top + layout.group_bottom) as f32 / 2.0;
            assert!((center - height as f32 / 2.0).abs() <= 1.0);
            assert!(layout.button.0 >= 0 && layout.button.2 <= width);
            assert!(layout.button.1 >= 0 && layout.button.3 <= height);
            assert_eq!(layout.icon_size, (64.0 * dpi) as i32);
        }
    }

    #[test]
    fn overlay_content_scales_to_fit_small_column_bounds_and_uses_darker_scrim() {
        let layout = overlay_layout(260, 150, 1.0);
        assert!(layout.ui_scale < 1.0);
        assert!(layout.icon_y >= 0);
        assert!(layout.group_bottom <= 150);
        assert!(layout.button.0 >= 0 && layout.button.2 <= 260);
        assert!(layout.button.1 >= 0 && layout.button.3 <= 150);
        assert_eq!(SCRIM_ALPHA, 166);
    }
}
