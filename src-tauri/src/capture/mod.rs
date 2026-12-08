//! M5 Three-Layer Funnel Screen Capture & Passive Input Triggering.

pub mod dhash;
pub mod funnel;
pub mod tray;
pub mod win32;

pub use dhash::{compute_dhash64, hamming_distance, AnchorProbe, NormRect};
pub use funnel::{spawn_funnel_worker, FunnelConfig, FunnelController, FunnelDecision};
pub use tray::{spawn_system_tray, TrayCommand, TrayHandle};
pub use win32::{
    configure_frameless_transparent_overlay, get_cursor_pos, get_primary_screen_size,
    get_window_rect_origin, is_window_alive, is_wuwa_window_title, move_and_resize_hwnd, move_hwnd,
    restore_and_focus_hwnd, set_hwnd_click_through, set_hwnd_visible, ClientRect,
    FileSequenceFrameSource, FrameSource, InputEvent, InputTriggerSource, Win32FrameSource,
    Win32PassiveInputTrigger, Win32WindowMonitor, WindowMonitor,
};
