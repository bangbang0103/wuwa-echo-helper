//! Tauri v2 desktop frontend module (Dashboard + Transparent HUD + Feixun Orb + System Tray).

pub mod commands;
pub mod dto;
pub mod state;

use std::path::{Component, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::http::{header, Response, StatusCode};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

use crate::capture::{
    move_and_resize_hwnd, set_hwnd_visible, spawn_funnel_worker, ClientRect, FunnelConfig,
    Win32FrameSource, Win32PassiveInputTrigger, Win32WindowMonitor, WindowMonitor,
};
use crate::logging;
use crate::ocr::engine::{EchoOcrEngine, EngineConfig, OcrMode};
use crate::types::ScreenType;
use crate::ui::commands::{
    build_hud_dto, build_orb_dto, build_shell_snapshot, create_hud_window, create_orb_window,
    ensure_dashboard_window, OverlayHandles, SharedState,
};
use crate::ui::state::AppState;

fn handle_wuwa_asset_request(req: tauri::http::Request<Vec<u8>>) -> Response<Vec<u8>> {
    let raw_path = req.uri().path().trim_start_matches('/');
    let decoded = percent_decode(raw_path);
    let rel = PathBuf::from(&decoded);

    // Reject path traversal
    if rel.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Response::builder()
            .status(StatusCode::FORBIDDEN)
            .body(Vec::new())
            .unwrap();
    }

    let is_avatar = rel.starts_with("data/avatars");
    let full_path = if is_avatar {
        rel
    } else {
        PathBuf::from("assets").join(&rel)
    };
    let cache_control = if is_avatar {
        "no-cache"
    } else {
        "public, max-age=86400"
    };
    match std::fs::read(&full_path) {
        Ok(bytes) => {
            let mime = match full_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str()
            {
                "webp" => "image/webp",
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "svg" => "image/svg+xml",
                _ => "application/octet-stream",
            };
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime)
                .header(header::CACHE_CONTROL, cache_control)
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .body(bytes)
                .unwrap()
        }
        Err(_) => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new())
            .unwrap(),
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Computes dynamic HUD `(x, y, width, height)` scaled to the game window height and placed
/// immediately beside the echo stat card (left for right-side cards, right for left-side enhance card).
fn compute_hud_rect(cr: ClientRect, screen_type: ScreenType) -> (i32, i32, i32, i32) {
    let scale = (cr.height as f32 / 1440.0).clamp(0.60, 1.50);
    let hud_w = (460.0 * scale).round() as i32;
    let hud_h = (660.0 * scale).round() as i32;
    let gap = (20.0 * scale).round() as i32;
    let w = cr.width as f32;
    let h = cr.height as f32;

    let raw_x = match screen_type {
        ScreenType::EchoEnhance => cr.x + (w * 0.365).round() as i32 + gap,
        ScreenType::BackpackEcho => cr.x + (w * 0.680).round() as i32 - hud_w - gap,
        _ => cr.x + (w * 0.714).round() as i32 - hud_w - gap,
    };
    let raw_y = cr.y + (h * 0.135).round() as i32;

    let min_x = cr.x + 12;
    let max_x = (cr.x + cr.width as i32 - hud_w - 12).max(min_x);
    let min_y = cr.y + 12;
    let max_y = (cr.y + cr.height as i32 - hud_h - 12).max(min_y);
    (
        raw_x.clamp(min_x, max_x),
        raw_y.clamp(min_y, max_y),
        hud_w,
        hud_h,
    )
}

/// Launches the Tauri v2 desktop application (Dashboard + HUD + Feixun Orb + System Tray).
pub fn run_tauri_app() {
    let shared_state: SharedState = Arc::new(Mutex::new(AppState::load_default()));
    let overlay_handles = Arc::new(OverlayHandles::default());

    let app = tauri::Builder::default()
        .manage(Arc::clone(&shared_state))
        .manage(Arc::clone(&overlay_handles))
        .register_uri_scheme_protocol("wuwa-asset", |_ctx, req| handle_wuwa_asset_request(req))
        .invoke_handler(tauri::generate_handler![
            commands::get_shell_snapshot,
            commands::get_roster_data,
            commands::get_backpack_data,
            commands::get_teams_data,
            commands::get_sync_logs,
            commands::get_hud_state,
            commands::get_orb_state,
            commands::get_active_training_character,
            commands::set_active_training_character,
            commands::switch_account,
            commands::skip_onboarding,
            commands::open_kurobbs_browser,
            commands::set_status_banner,
            commands::import_kuro_token,
            commands::login_kuro_sms,
            commands::run_kuro_sync,
            commands::refresh_single_character,
            commands::export_character_card,
            commands::clear_kuro_credentials,
            commands::toggle_team_buff_member,
            commands::open_dashboard_window,
            commands::show_hud_window,
            commands::show_orb_window,
            commands::trigger_orb_burst,
            commands::get_orb_window_pos,
            commands::move_orb_window,
            commands::quit_app,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // 1. System tray icon & menu
            let item_open =
                MenuItem::with_id(app, "open_dashboard", "打开声骸管家", true, None::<&str>)?;
            let item_hud = MenuItem::with_id(app, "show_hud", "显示 HUD 浮层", true, None::<&str>)?;
            let item_orb =
                MenuItem::with_id(app, "show_orb", "显示飞讯悬浮球", true, None::<&str>)?;
            let item_quit = MenuItem::with_id(app, "quit", "退出程序", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&item_open, &item_hud, &item_orb, &item_quit])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("鸣潮声骸助手")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open_dashboard" => ensure_dashboard_window(app),
                    "show_hud" => {
                        let handles = app.state::<Arc<OverlayHandles>>();
                        create_hud_window(app, handles.inner());
                    }
                    "show_orb" => {
                        let handles = app.state::<Arc<OverlayHandles>>();
                        create_orb_window(app, handles.inner());
                    }
                    "quit" => {
                        let handles = app.state::<Arc<OverlayHandles>>();
                        set_hwnd_visible(handles.hud_hwnd.load(Ordering::Relaxed), false);
                        set_hwnd_visible(handles.orb_hwnd.load(Ordering::Relaxed), false);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        ensure_dashboard_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder.build(app)?;

            // 2. Open main Dashboard window + transparent HUD & Feixun Orb overlays
            ensure_dashboard_window(&app_handle);
            let handles_ref = app.state::<Arc<OverlayHandles>>();
            create_hud_window(&app_handle, handles_ref.inner());
            create_orb_window(&app_handle, handles_ref.inner());

            // 3. Foreground watcher (250ms): show Orb when 《鸣潮》 is foreground, HUD when foreground AND has_detection
            let fg_handles = Arc::clone(&overlay_handles);
            let fg_state = Arc::clone(&shared_state);
            let fg_app = app_handle.clone();
            std::thread::spawn(move || {
                let monitor = Win32WindowMonitor;
                let mut last_fg: Option<bool> = None;
                let mut last_hud_vis: Option<bool> = None;
                loop {
                    let is_fg = monitor.is_game_foreground();
                    let has_det = fg_handles.has_detection.load(Ordering::Relaxed);
                    let hud_vis = is_fg && has_det;
                    if last_fg != Some(is_fg) {
                        last_fg = Some(is_fg);
                        fg_handles.overlays_visible.store(is_fg, Ordering::Relaxed);
                        set_hwnd_visible(fg_handles.orb_hwnd.load(Ordering::Relaxed), is_fg);
                        if let Ok(mut s) = fg_state.lock() {
                            s.overlays_visible = is_fg;
                            let _ = fg_app.emit("orb-updated", build_orb_dto(&s));
                        }
                    }
                    if last_hud_vis != Some(hud_vis) {
                        last_hud_vis = Some(hud_vis);
                        set_hwnd_visible(fg_handles.hud_hwnd.load(Ordering::Relaxed), hud_vis);
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            });

            // 3b. One-shot background avatar hydration if user already synced KuroBBS but avatar is missing
            {
                let needs_avatar = {
                    let s = shared_state.lock().unwrap();
                    if s.kuro_has_token
                        && !s.active_uid.is_empty()
                        && s.active_player_avatar.as_ref().map(|p| p.exists()) != Some(true)
                    {
                        Some(s.active_uid.clone())
                    } else {
                        None
                    }
                };
                if let Some(uid) = needs_avatar {
                    let av_state = Arc::clone(&shared_state);
                    let av_app = app_handle.clone();
                    std::thread::spawn(move || {
                        let Ok(Some(creds)) = crate::kurobbs::load_credentials(&PathBuf::from(
                            crate::kurobbs::DEFAULT_CRED_PATH,
                        )) else {
                            return;
                        };
                        let client = crate::kurobbs::KuroBbsClient::new(creds);
                        let Some(url) = client.fetch_user_mine_avatar() else {
                            return;
                        };
                        match client.download_player_avatar(
                            &uid,
                            &url,
                            std::path::Path::new("data/avatars"),
                        ) {
                            Ok(path) => {
                                if let Ok(archive) = crate::storage::LocalArchive::open(
                                    &PathBuf::from("data/local_archive.sqlite"),
                                ) {
                                    let _ = archive
                                        .update_account_avatar(&uid, &path.to_string_lossy());
                                }
                                if let Ok(mut s) = av_state.lock() {
                                    if s.active_uid == uid {
                                        s.active_player_avatar = Some(path);
                                        let _ =
                                            av_app.emit("state-changed", build_shell_snapshot(&s));
                                    }
                                }
                            }
                            Err(e) => {
                                logging::log_warn(
                                    "kurobbs",
                                    &format!("startup avatar download failed: {}", e),
                                );
                            }
                        }
                    });
                }
            }

            // 4. Background live capture + fast ROI-Only OCR worker (16:9 & 16:10 presets, no DBNet stalls)
            let ocr_db = {
                let s = shared_state.lock().unwrap();
                Arc::clone(&s.db)
            };
            let ocr_state = Arc::clone(&shared_state);
            let ocr_handles = Arc::clone(&overlay_handles);
            let ocr_app = app_handle.clone();
            std::thread::spawn(move || {
                let cfg = EngineConfig {
                    models_dir: PathBuf::from("models/ppocrv4"),
                    roi_config_path: PathBuf::from("config/roi_presets.toml"),
                    mode: OcrMode::RoiOnly,
                    intra_threads: 4,
                    debug_crops_dir: None,
                };
                let mut engine = match EchoOcrEngine::load(ocr_db, cfg) {
                    Ok(e) => {
                        logging::log_info(
                            "ocr",
                            "live ROI-Only (16:9/16:10, 4-thread) OCR engine loaded successfully",
                        );
                        e
                    }
                    Err(e) => {
                        logging::log_error(
                            "ocr",
                            &format!("failed to load live OCR engine: {e:#}"),
                        );
                        return;
                    }
                };

                let (frame_queue, _stop) = spawn_funnel_worker(
                    FunnelConfig {
                        debounce_ms: 80,
                        dhash_threshold: 5,
                        poll_interval_ms: 20,
                        min_ocr_interval_ms: 150,
                        heartbeat_interval_ms: 250,
                    },
                    Win32WindowMonitor,
                    Win32PassiveInputTrigger::default(),
                    Win32FrameSource::default(),
                );

                let pos_monitor = Win32WindowMonitor;
                while let Some(img) = frame_queue.recv() {
                    match engine.detect_image(&img, 0, Instant::now()) {
                        Ok(det) => {
                            let det_screen = det.screen_type;
                            if let Ok(mut s) = ocr_state.lock() {
                                let outcome = s.apply_live_detection(det);
                                ocr_handles
                                    .has_detection
                                    .store(outcome.has_detection, Ordering::Relaxed);
                                let hud_hwnd = ocr_handles.hud_hwnd.load(Ordering::Relaxed);
                                let vis = s.overlays_visible && outcome.has_detection;
                                if vis {
                                    if let Some(cr) = pos_monitor.client_rect() {
                                        let (hx, hy, hw, hh) = compute_hud_rect(cr, det_screen);
                                        move_and_resize_hwnd(hud_hwnd, hx, hy, hw, hh);
                                    }
                                }
                                set_hwnd_visible(hud_hwnd, vis);

                                let _ = ocr_app.emit("hud-updated", build_hud_dto(&s));
                                if outcome.orb_changed {
                                    let _ = ocr_app.emit("orb-updated", build_orb_dto(&s));
                                    let _ = ocr_app.emit("state-changed", build_shell_snapshot(&s));
                                }
                            }
                        }
                        Err(e) => {
                            logging::log_warn("ocr", &format!("live detect_image error: {e:#}"));
                        }
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            // Destroy Dashboard WebView on close to free memory, but keep app alive in tray
            if window.label() == "dashboard" {
                if let WindowEvent::CloseRequested { .. } = event {
                    logging::log_info(
                        "ui",
                        "dashboard window closed; keeping tray & overlays active",
                    );
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Tauri application");

    app.run(|_app_handle, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            // Only allow exit when explicitly requested via app.exit(0) (code.is_some())
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wuwa_asset_protocol_serves_avatars_and_blocks_traversal() {
        let dir = PathBuf::from("data/avatars");
        let dir_existed = dir.exists();
        let _ = std::fs::create_dir_all(&dir);
        let probe = dir.join("_unit_test_avatar.png");
        let _ = std::fs::write(&probe, b"\x89PNGtest");

        let req = tauri::http::Request::builder()
            .uri("http://wuwa-asset.localhost/data/avatars/_unit_test_avatar.png")
            .body(Vec::new())
            .unwrap();
        let resp = handle_wuwa_asset_request(req);
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/png"
        );
        assert_eq!(
            resp.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-cache"
        );
        assert_eq!(resp.body(), b"\x89PNGtest");

        let bad_req = tauri::http::Request::builder()
            .uri("http://wuwa-asset.localhost/../Cargo.toml")
            .body(Vec::new())
            .unwrap();
        let bad_resp = handle_wuwa_asset_request(bad_req);
        assert_eq!(bad_resp.status(), StatusCode::FORBIDDEN);

        let _ = std::fs::remove_file(&probe);
        if !dir_existed {
            let _ = std::fs::remove_dir(&dir);
            let _ = std::fs::remove_dir("data");
        }
    }

    #[test]
    fn hud_position_places_beside_echo_card() {
        let cr1440 = ClientRect {
            x: 0,
            y: 0,
            width: 2560,
            height: 1440,
        };
        let (dx, dy, dw, dh) = compute_hud_rect(cr1440, ScreenType::EchoDetail);
        assert_eq!((dx, dy, dw, dh), (1348, 194, 460, 660));

        let (bx, _, _, _) = compute_hud_rect(cr1440, ScreenType::BackpackEcho);
        assert_eq!(bx, 1261);

        let (ex, _, _, _) = compute_hud_rect(cr1440, ScreenType::EchoEnhance);
        assert_eq!(ex, 954);

        let cr1080 = ClientRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let (_, _, dw1080, dh1080) = compute_hud_rect(cr1080, ScreenType::EchoDetail);
        assert_eq!((dw1080, dh1080), (345, 495));
    }
}
