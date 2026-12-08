//! Native Windows System Tray Icon (`Shell_NotifyIconW`) + clean exit lifecycle.

use std::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ShowDashboard,
    Quit,
}

pub struct TrayHandle {
    #[cfg(target_os = "windows")]
    hwnd: isize,
}

impl TrayHandle {
    pub fn remove(&self) {
        #[cfg(target_os = "windows")]
        imp::destroy_tray_window(self.hwnd);
    }
}

pub fn spawn_system_tray() -> (mpsc::Receiver<TrayCommand>, TrayHandle) {
    let (tx, rx) = mpsc::channel();
    #[cfg(target_os = "windows")]
    {
        let hwnd = imp::spawn_tray_thread(tx);
        (rx, TrayHandle { hwnd })
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = tx;
        (rx, TrayHandle {})
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::mem::size_of;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW, PostMessageW, PostQuitMessage,
        RegisterClassW, SetForegroundWindow, TrackPopupMenu, TranslateMessage, IDI_APPLICATION,
        MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_COMMAND, WM_DESTROY,
        WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
    };

    const WM_TRAY_ICON: u32 = WM_APP + 42;
    const CMD_SHOW_DASHBOARD: usize = 1001;
    const CMD_QUIT: usize = 1002;

    static TRAY_TX: OnceLock<mpsc::Sender<TrayCommand>> = OnceLock::new();

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAY_ICON => {
                let ev = (lparam & 0xFFFF) as u32;
                if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                    if let Some(tx) = TRAY_TX.get() {
                        let _ = tx.send(TrayCommand::ShowDashboard);
                    }
                } else if ev == WM_RBUTTONUP {
                    let hmenu = CreatePopupMenu();
                    if !hmenu.is_null() {
                        let lbl_show = to_wide_null("打开主面板");
                        let lbl_quit = to_wide_null("彻底退出");
                        AppendMenuW(hmenu, MF_STRING, CMD_SHOW_DASHBOARD, lbl_show.as_ptr());
                        AppendMenuW(hmenu, MF_STRING, CMD_QUIT, lbl_quit.as_ptr());

                        let mut pt = POINT { x: 0, y: 0 };
                        GetCursorPos(&mut pt);
                        SetForegroundWindow(hwnd);
                        TrackPopupMenu(
                            hmenu,
                            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                            pt.x,
                            pt.y,
                            0,
                            hwnd,
                            null(),
                        );
                        DestroyMenu(hmenu);
                    }
                }
                0
            }
            WM_COMMAND => {
                let cmd = wparam & 0xFFFF;
                if cmd == CMD_SHOW_DASHBOARD {
                    if let Some(tx) = TRAY_TX.get() {
                        let _ = tx.send(TrayCommand::ShowDashboard);
                    }
                } else if cmd == CMD_QUIT {
                    if let Some(tx) = TRAY_TX.get() {
                        let _ = tx.send(TrayCommand::Quit);
                    }
                }
                0
            }
            WM_DESTROY => {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &nid);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn spawn_tray_thread(tx: mpsc::Sender<TrayCommand>) -> isize {
        let _ = TRAY_TX.set(tx);
        let ready_hwnd = std::sync::Arc::new(AtomicIsize::new(0));
        let ready_clone = std::sync::Arc::clone(&ready_hwnd);
        let (init_tx, init_rx) = mpsc::channel::<()>();

        std::thread::spawn(move || unsafe {
            let class_name = to_wide_null("WuWaEchoHelperTrayClass");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(tray_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: null_mut(),
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );

            if !hwnd.is_null() {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
                nid.uCallbackMessage = WM_TRAY_ICON;
                nid.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
                let tip = to_wide_null("鸣潮声骸助手");
                let copy_len = tip.len().min(nid.szTip.len());
                nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
                Shell_NotifyIconW(NIM_ADD, &nid);
                ready_clone.store(hwnd as isize, Ordering::SeqCst);
            }
            let _ = init_tx.send(());

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });

        let _ = init_rx.recv_timeout(std::time::Duration::from_millis(800));
        ready_hwnd.load(Ordering::SeqCst)
    }

    pub fn destroy_tray_window(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let h = hwnd as HWND;
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = h;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
            PostMessageW(h, WM_DESTROY, 0, 0);
        }
    }
}
