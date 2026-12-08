//! Cross-platform capture traits + Windows Win32 / GDI implementations (M5).

use std::collections::VecDeque;
use std::path::PathBuf;

use anyhow::Result;
use image::{DynamicImage, RgbaImage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    None,
    /// Mouse left button released, scroll, or UI key (`C`, `B`, `Esc`) pressed.
    TriggerActivity,
    /// `Alt + ~` or HUD interaction toggle hotkey pressed.
    ToggleHudLock,
    /// `Alt + M` dashboard summon hotkey pressed.
    ToggleDashboard,
}

pub trait WindowMonitor: Send {
    fn is_game_foreground(&self) -> bool;
    fn foreground_title(&self) -> Option<String>;
    fn client_rect(&self) -> Option<ClientRect>;
}

pub trait FrameSource: Send {
    fn capture_frame(&mut self) -> Result<Option<DynamicImage>>;
}

pub trait InputTriggerSource: Send {
    fn poll_trigger(&mut self) -> InputEvent;
}

/// Deterministic file-sequence frame source for replay & unit testing.
pub struct FileSequenceFrameSource {
    paths: VecDeque<PathBuf>,
}

impl FileSequenceFrameSource {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        Self {
            paths: paths.into_iter().collect(),
        }
    }
}

impl FrameSource for FileSequenceFrameSource {
    fn capture_frame(&mut self) -> Result<Option<DynamicImage>> {
        let Some(p) = self.paths.pop_front() else {
            return Ok(None);
        };
        let img = image::open(&p)?;
        Ok(Some(img))
    }
}

/// Checks if a window title belongs strictly to Wuthering Waves.
pub fn is_wuwa_window_title(title: &str) -> bool {
    let trimmed = title.trim();
    if trimmed.is_empty() || trimmed.contains("声骸助手") || trimmed.contains("声骸管家") {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    trimmed == "鸣潮" || lower == "wuthering waves" || lower.contains("client-win64-shipping")
}

// ============================================================
// Windows Win32 Implementation
// ============================================================

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, RGBQUAD, SRCCOPY,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_MENU, VK_OEM_3,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowLongPtrW,
        GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
        SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, GWL_STYLE,
        HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, WS_BORDER, WS_CAPTION,
        WS_DLGFRAME, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT, WS_THICKFRAME,
    };

    #[derive(Debug, Default, Clone)]
    pub struct Win32WindowMonitor;

    impl Win32WindowMonitor {
        fn foreground_hwnd() -> HWND {
            unsafe { GetForegroundWindow() }
        }

        fn window_title(hwnd: HWND) -> Option<String> {
            if hwnd.is_null() {
                return None;
            }
            let mut buf = [0u16; 256];
            let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
            if len <= 0 {
                return None;
            }
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    impl WindowMonitor for Win32WindowMonitor {
        fn is_game_foreground(&self) -> bool {
            let hwnd = Self::foreground_hwnd();
            if hwnd.is_null() {
                return false;
            }
            let mut pid: u32 = 0;
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut pid);
            }
            if pid == std::process::id() {
                return false;
            }
            Self::window_title(hwnd)
                .map(|t| is_wuwa_window_title(&t))
                .unwrap_or(false)
        }

        fn foreground_title(&self) -> Option<String> {
            Self::window_title(Self::foreground_hwnd())
        }

        fn client_rect(&self) -> Option<ClientRect> {
            let hwnd = Self::foreground_hwnd();
            if hwnd.is_null() {
                return None;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let ok = unsafe { GetClientRect(hwnd, &mut rect) };
            if ok == 0 {
                return None;
            }
            let mut pt = POINT { x: 0, y: 0 };
            unsafe { ClientToScreen(hwnd, &mut pt) };
            let width = (rect.right - rect.left).max(0) as u32;
            let height = (rect.bottom - rect.top).max(0) as u32;
            if width == 0 || height == 0 {
                return None;
            }
            Some(ClientRect {
                x: pt.x,
                y: pt.y,
                width,
                height,
            })
        }
    }

    #[derive(Debug, Default)]
    pub struct Win32FrameSource {
        monitor: Win32WindowMonitor,
    }

    impl FrameSource for Win32FrameSource {
        fn capture_frame(&mut self) -> Result<Option<DynamicImage>> {
            let hwnd = Win32WindowMonitor::foreground_hwnd();
            if hwnd.is_null() || !self.monitor.is_game_foreground() {
                return Ok(None);
            }
            let Some(cr) = self.monitor.client_rect() else {
                return Ok(None);
            };
            let w = cr.width as i32;
            let h = cr.height as i32;
            if w <= 0 || h <= 0 {
                return Ok(None);
            }

            unsafe {
                let hdc_screen = GetDC(std::ptr::null_mut());
                if hdc_screen.is_null() {
                    return Ok(None);
                }
                let hdc_mem = CreateCompatibleDC(hdc_screen);
                let hbm = CreateCompatibleBitmap(hdc_screen, w, h);
                if hdc_mem.is_null() || hbm.is_null() {
                    if !hbm.is_null() {
                        DeleteObject(hbm as _);
                    }
                    if !hdc_mem.is_null() {
                        DeleteDC(hdc_mem);
                    }
                    ReleaseDC(std::ptr::null_mut(), hdc_screen);
                    return Ok(None);
                }

                let old = SelectObject(hdc_mem, hbm as _);
                let blt_ok = BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, cr.x, cr.y, SRCCOPY);
                SelectObject(hdc_mem, old);

                if blt_ok == 0 {
                    DeleteObject(hbm as _);
                    DeleteDC(hdc_mem);
                    ReleaseDC(std::ptr::null_mut(), hdc_screen);
                    return Ok(None);
                }

                let mut bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h, // top-down DIB
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [RGBQUAD {
                        rgbBlue: 0,
                        rgbGreen: 0,
                        rgbRed: 0,
                        rgbReserved: 0,
                    }; 1],
                };

                let mut pixels = vec![0u8; (w * h * 4) as usize];
                let rows = GetDIBits(
                    hdc_mem,
                    hbm,
                    0,
                    h as u32,
                    pixels.as_mut_ptr() as *mut _,
                    &mut bmi,
                    DIB_RGB_COLORS,
                );

                DeleteObject(hbm as _);
                DeleteDC(hdc_mem);
                ReleaseDC(std::ptr::null_mut(), hdc_screen);

                if rows == 0 {
                    return Ok(None);
                }

                // Convert BGRA -> RGBA
                for px in pixels.chunks_exact_mut(4) {
                    px.swap(0, 2);
                    px[3] = 255;
                }

                let img =
                    RgbaImage::from_raw(cr.width, cr.height, pixels).map(DynamicImage::ImageRgba8);
                Ok(img)
            }
        }
    }

    #[derive(Debug, Default)]
    pub struct Win32PassiveInputTrigger {
        prev_lbutton: bool,
        prev_c: bool,
        prev_b: bool,
        prev_esc: bool,
        prev_tilde: bool,
        prev_m: bool,
    }

    impl Win32PassiveInputTrigger {
        #[inline]
        fn is_down(vk: i32) -> bool {
            unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
        }
    }

    impl InputTriggerSource for Win32PassiveInputTrigger {
        fn poll_trigger(&mut self) -> InputEvent {
            let alt = Self::is_down(VK_MENU as i32);
            let lbutton = Self::is_down(VK_LBUTTON as i32);
            let c_down = Self::is_down('C' as i32);
            let b_down = Self::is_down('B' as i32);
            let esc_down = Self::is_down(VK_ESCAPE as i32);
            let tilde_down = Self::is_down(VK_OEM_3 as i32);
            let m_down = Self::is_down('M' as i32);

            let mut ev = InputEvent::None;
            if alt && tilde_down && !self.prev_tilde {
                ev = InputEvent::ToggleHudLock;
            } else if alt && m_down && !self.prev_m {
                ev = InputEvent::ToggleDashboard;
            } else if (!lbutton && self.prev_lbutton)
                || (c_down && !self.prev_c)
                || (b_down && !self.prev_b)
                || (esc_down && !self.prev_esc)
            {
                ev = InputEvent::TriggerActivity;
            }

            self.prev_lbutton = lbutton;
            self.prev_c = c_down;
            self.prev_b = b_down;
            self.prev_esc = esc_down;
            self.prev_tilde = tilde_down;
            self.prev_m = m_down;
            ev
        }
    }

    /// Toggles `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` + `HWND_TOPMOST` on an overlay HWND.
    pub fn set_hwnd_click_through(hwnd: isize, click_through: bool) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let ex = GetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE);
            let mask = (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) as isize;
            let next = if click_through {
                ex | mask
            } else {
                ex & !(WS_EX_TRANSPARENT as isize)
            };
            SetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE, next);
            SetWindowPos(
                hwnd as HWND,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    /// Strips Windows 11 DWM border and corner rounding from transparent overlay windows
    /// while preserving DWM per-pixel alpha composition for WebView2.
    pub fn configure_frameless_transparent_overlay(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let h = hwnd as HWND;
            let style = GetWindowLongPtrW(h, GWL_STYLE);
            let strip = (WS_BORDER | WS_THICKFRAME | WS_CAPTION | WS_DLGFRAME) as isize;
            SetWindowLongPtrW(h, GWL_STYLE, style & !strip);

            let corner = DWMWCP_DONOTROUND as u32;
            let _ = DwmSetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let border_none: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
            let _ = DwmSetWindowAttribute(
                h,
                DWMWA_BORDER_COLOR as u32,
                &border_none as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );

            SetWindowPos(
                h,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    pub fn set_hwnd_visible(hwnd: isize, visible: bool) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            ShowWindow(
                hwnd as HWND,
                if visible { SW_SHOWNOACTIVATE } else { SW_HIDE },
            );
        }
    }

    pub fn restore_and_focus_hwnd(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let h = hwnd as HWND;
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            } else {
                ShowWindow(h, SW_SHOW);
            }
            SetForegroundWindow(h);
        }
    }

    pub fn is_window_alive(hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        unsafe { IsWindow(hwnd as HWND) != 0 }
    }

    pub fn get_primary_screen_size() -> (i32, i32) {
        unsafe {
            let w = GetSystemMetrics(SM_CXSCREEN);
            let h = GetSystemMetrics(SM_CYSCREEN);
            (if w > 0 { w } else { 1920 }, if h > 0 { h } else { 1080 })
        }
    }

    pub fn get_cursor_pos() -> Option<(i32, i32)> {
        let mut pt = POINT { x: 0, y: 0 };
        let ok = unsafe { GetCursorPos(&mut pt) };
        if ok != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }

    pub fn get_window_rect_origin(hwnd: isize) -> Option<(i32, i32)> {
        if hwnd == 0 {
            return None;
        }
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe { GetWindowRect(hwnd as HWND, &mut r) };
        if ok != 0 {
            Some((r.left, r.top))
        } else {
            None
        }
    }

    pub fn move_hwnd(hwnd: isize, x: i32, y: i32) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            SetWindowPos(
                hwnd as HWND,
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn move_and_resize_hwnd(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
        if hwnd == 0 || w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            SetWindowPos(hwnd as HWND, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;

    #[derive(Debug, Default, Clone)]
    pub struct Win32WindowMonitor;

    impl WindowMonitor for Win32WindowMonitor {
        fn is_game_foreground(&self) -> bool {
            false
        }
        fn foreground_title(&self) -> Option<String> {
            None
        }
        fn client_rect(&self) -> Option<ClientRect> {
            None
        }
    }

    #[derive(Debug, Default)]
    pub struct Win32FrameSource;

    impl FrameSource for Win32FrameSource {
        fn capture_frame(&mut self) -> Result<Option<DynamicImage>> {
            Ok(None)
        }
    }

    #[derive(Debug, Default)]
    pub struct Win32PassiveInputTrigger;

    impl InputTriggerSource for Win32PassiveInputTrigger {
        fn poll_trigger(&mut self) -> InputEvent {
            InputEvent::None
        }
    }

    pub fn set_hwnd_click_through(_hwnd: isize, _click_through: bool) {}
    pub fn configure_frameless_transparent_overlay(_hwnd: isize) {}
    pub fn set_hwnd_visible(_hwnd: isize, _visible: bool) {}
    pub fn restore_and_focus_hwnd(_hwnd: isize) {}
    pub fn is_window_alive(_hwnd: isize) -> bool {
        false
    }
    pub fn get_primary_screen_size() -> (i32, i32) {
        (1920, 1080)
    }
    pub fn get_cursor_pos() -> Option<(i32, i32)> {
        None
    }
    pub fn get_window_rect_origin(_hwnd: isize) -> Option<(i32, i32)> {
        None
    }
    pub fn move_hwnd(_hwnd: isize, _x: i32, _y: i32) {}
    pub fn move_and_resize_hwnd(_hwnd: isize, _x: i32, _y: i32, _w: i32, _h: i32) {}
}

pub use imp::{
    configure_frameless_transparent_overlay, get_cursor_pos, get_primary_screen_size,
    get_window_rect_origin, is_window_alive, move_and_resize_hwnd, move_hwnd,
    restore_and_focus_hwnd, set_hwnd_click_through, set_hwnd_visible, Win32FrameSource,
    Win32PassiveInputTrigger, Win32WindowMonitor,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_matching() {
        assert!(is_wuwa_window_title("鸣潮  "));
        assert!(is_wuwa_window_title("Wuthering Waves"));
        assert!(is_wuwa_window_title("Client-Win64-Shipping.exe"));
        assert!(!is_wuwa_window_title("鸣潮声骸助手 · 声骸管家"));
        assert!(!is_wuwa_window_title("鸣潮攻略 - Chrome"));
        assert!(!is_wuwa_window_title("Visual Studio Code"));
    }
}
