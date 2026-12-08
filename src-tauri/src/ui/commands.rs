//! Tauri v2 command handlers, shared state, and window/overlay management.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::capture::{
    configure_frameless_transparent_overlay, get_primary_screen_size, get_window_rect_origin,
    move_hwnd, restore_and_focus_hwnd, set_hwnd_click_through, set_hwnd_visible,
    Win32WindowMonitor, WindowMonitor,
};
use crate::kurobbs::{
    load_credentials, open_kurobbs_in_browser, save_credentials, KuroBbsClient, DEFAULT_CRED_PATH,
    KURO_EXTRACT_SNIPPET,
};
use crate::logging;
use crate::storage::LocalArchive;
use crate::ui::dto::{
    AccountSummaryDto, BackpackEchoDto, EchoSlotDto, HudMatchDto, HudStateDto, OrbStateDto,
    RosterCharacterDto, ShellSnapshotDto, SubstatDto, SyncLogsDto, TeamBuffDto, TeamMemberDto,
    TeamPresetDto,
};
use crate::ui::state::{classify_sync_error, infer_substat_weight, AppState, SyncErrorKind};

pub type SharedState = Arc<Mutex<AppState>>;

pub struct OverlayHandles {
    pub hud_hwnd: AtomicIsize,
    pub orb_hwnd: AtomicIsize,
    pub overlays_visible: AtomicBool,
    pub has_detection: AtomicBool,
}

impl Default for OverlayHandles {
    fn default() -> Self {
        Self {
            hud_hwnd: AtomicIsize::new(0),
            orb_hwnd: AtomicIsize::new(0),
            overlays_visible: AtomicBool::new(false),
            has_detection: AtomicBool::new(false),
        }
    }
}

pub fn extract_hwnd_from_webview(win: &tauri::WebviewWindow) -> isize {
    #[cfg(target_os = "windows")]
    {
        if let Ok(hwnd) = win.hwnd() {
            return hwnd.0 as isize;
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = win;
    0
}

pub fn build_orb_dto(s: &AppState) -> OrbStateDto {
    let avatar_url = s.resolve_asset_url(
        s.feixun_orb
            .active_character_id
            .as_deref()
            .and_then(|cid| s.assets.character_circle(&s.db, cid)),
    );
    OrbStateDto::from_orb(&s.feixun_orb, avatar_url, s.overlays_visible)
}

pub fn build_shell_snapshot(s: &AppState) -> ShellSnapshotDto {
    let user_avatar = s
        .active_player_avatar
        .clone()
        .filter(|p| p.exists())
        .or_else(|| {
            s.feixun_orb
                .active_character_id
                .as_deref()
                .and_then(|cid| s.assets.character_circle(&s.db, cid))
        })
        .or_else(|| s.assets.character_circle(&s.db, "feixue"));
    ShellSnapshotDto {
        active_uid: s.active_uid.clone(),
        active_player_name: s.active_player_name.clone(),
        user_avatar_url: s.resolve_asset_url(user_avatar),
        accounts: s
            .accounts
            .iter()
            .map(|a| AccountSummaryDto {
                uid: a.uid.clone(),
                player_name: a.player_name.clone(),
            })
            .collect(),
        needs_onboarding: s.needs_onboarding,
        kuro_has_token: s.kuro_has_token,
        kuro_last_sync_at: s.kuro_last_sync_at.clone(),
        kuro_sync_progress: s.kuro_sync_progress.clone(),
        status_banner: s.status_banner.clone(),
        roster_count: s.roster.len(),
        backpack_count: s.backpack_echoes.len(),
        team_count: s.teams.len(),
        sync_count: s.sync_logs.len(),
        orb: build_orb_dto(s),
        kuro_extract_snippet: KURO_EXTRACT_SNIPPET.to_string(),
        sync_error: s.sync_error.as_ref().map(Into::into),
    }
}

pub fn build_hud_dto(s: &AppState) -> HudStateDto {
    let Some(det) = s.current_detection.as_ref() else {
        return HudStateDto {
            has_detection: false,
            echo_name: String::new(),
            echo_icon_url: None,
            sonata_set: None,
            sonata_icon_url: None,
            cost_lv: String::new(),
            character_name: String::new(),
            element: String::new(),
            element_icon_url: None,
            sequence: 0,
            main_stat_text: String::new(),
            main_stat_valid: true,
            advice: None,
            score_text: "—".into(),
            grade: String::new(),
            has_score: false,
            substats: Vec::new(),
            matches: Vec::new(),
        };
    };

    let score = s.current_score.as_ref();
    let echo_name = det.echo_name.clone().unwrap_or_else(|| "未识别声骸".into());
    let echo_icon_url = s.resolve_asset_url(s.assets.echo_icon(&s.db, &echo_name));
    let sonata_set = det.sonata_set.clone();
    let sonata_icon_url = sonata_set.as_deref().and_then(|name| {
        let p = PathBuf::from(format!("assets/sonata/{}.webp", name));
        if p.exists() {
            s.resolve_asset_url(Some(p))
        } else {
            None
        }
    });
    let cost_lv = format!(
        "{}C · +{}",
        det.cost
            .map(|c| c.to_string())
            .unwrap_or_else(|| "?".into()),
        det.level
            .map(|l| l.to_string())
            .unwrap_or_else(|| "?".into()),
    );
    let char_name = score
        .map(|sc| sc.character_name.clone())
        .or_else(|| det.character_name.clone())
        .unwrap_or_else(|| "未绑定角色".into());
    let element =
        s.db.find_character(&char_name)
            .map(|c| c.element.clone())
            .unwrap_or_default();
    let element_icon_url = s.resolve_asset_url(s.assets.element_icon(&element));
    let sequence = score.map(|sc| sc.sequence).unwrap_or(0);

    let main_stat_text = det
        .main_stat
        .as_ref()
        .map(|m| {
            if m.is_percent {
                format!("{} {:.1}%", m.label, m.value)
            } else {
                format!("{} {}", m.label, m.value.round() as i64)
            }
        })
        .unwrap_or_else(|| "主词条未知".into());

    let (score_text, grade, main_stat_valid, advice, has_score) = match score {
        Some(sc) => (
            format!("{:.1}", sc.final_score),
            sc.grade.clone(),
            sc.main_stat_valid,
            sc.unmaxed_advice
                .as_ref()
                .map(|a| format!("{} · {}", a.verdict, a.reason)),
            true,
        ),
        None => ("—".into(), String::new(), true, None, false),
    };

    let substats = if let Some(sc) = score {
        sc.substat_details
            .iter()
            .map(|sub| SubstatDto {
                label: sub.label.clone(),
                value: if sub.is_percent {
                    format!("{:.1}%", sub.snapped_value)
                } else {
                    format!("{}", sub.snapped_value.round() as i64)
                },
                tier: sub.tier_index,
                total: sub.total_tiers,
                contrib: format!("+{:.1}", sub.contribution_pct),
                weight: sub.weight,
            })
            .collect()
    } else {
        det.substats
            .iter()
            .map(|sub| SubstatDto {
                label: sub.label.clone(),
                value: if sub.is_percent {
                    format!("{:.1}%", sub.snapped_value)
                } else {
                    format!("{}", sub.snapped_value.round() as i64)
                },
                tier: sub.tier_index,
                total: sub.total_tiers,
                contrib: "—".into(),
                weight: infer_substat_weight(&sub.label),
            })
            .collect()
    };

    let matches = s
        .cross_matches
        .iter()
        .take(5)
        .map(|m| HudMatchDto {
            character_id: m.character_id.clone(),
            character_name: m.character_name.clone(),
            avatar_url: s.resolve_asset_url(s.assets.character_circle(&s.db, &m.character_id)),
            score: format!("{:.1}", m.score),
            grade: m.grade.clone(),
        })
        .collect();

    HudStateDto {
        has_detection: true,
        echo_name,
        echo_icon_url,
        sonata_set,
        sonata_icon_url,
        cost_lv,
        character_name: char_name,
        element,
        element_icon_url,
        sequence,
        main_stat_text,
        main_stat_valid,
        advice,
        score_text,
        grade,
        has_score,
        substats,
        matches,
    }
}

pub fn ensure_dashboard_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("dashboard") {
        let hwnd = extract_hwnd_from_webview(&win);
        if hwnd != 0 {
            restore_and_focus_hwnd(hwnd);
        } else {
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
        }
        return;
    }

    match WebviewWindowBuilder::new(
        app,
        "dashboard",
        WebviewUrl::App("index.html?window=dashboard".into()),
    )
    .title("鸣潮声骸助手 · 声骸管家")
    .inner_size(1180.0, 760.0)
    .min_inner_size(960.0, 620.0)
    .center()
    .build()
    {
        Ok(win) => {
            let _ = win.set_focus();
        }
        Err(e) => {
            logging::log_error("ui", &format!("failed to open dashboard window: {e:#}"));
        }
    }
}

pub fn create_hud_window(app: &AppHandle, handles: &OverlayHandles) {
    if let Some(win) = app.get_webview_window("hud") {
        let hwnd = extract_hwnd_from_webview(&win);
        handles.hud_hwnd.store(hwnd, Ordering::Relaxed);
        set_hwnd_visible(hwnd, true);
        return;
    }

    if let Ok(win) =
        WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("index.html?window=hud".into()))
            .title("wuwa-hud")
            .inner_size(460.0, 620.0)
            .position(28.0, 140.0)
            .transparent(true)
            .background_color(tauri::window::Color(0, 0, 0, 0))
            .decorations(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .visible(false)
            .focused(false)
            .build()
    {
        let hwnd = extract_hwnd_from_webview(&win);
        if hwnd != 0 {
            configure_frameless_transparent_overlay(hwnd);
            move_hwnd(hwnd, 28, 140);
            set_hwnd_click_through(hwnd, true);
            set_hwnd_visible(hwnd, false);
        }
        handles.hud_hwnd.store(hwnd, Ordering::Relaxed);
    }
}

pub fn create_orb_window(app: &AppHandle, handles: &OverlayHandles) {
    if let Some(win) = app.get_webview_window("orb") {
        let hwnd = extract_hwnd_from_webview(&win);
        handles.orb_hwnd.store(hwnd, Ordering::Relaxed);
        set_hwnd_visible(hwnd, true);
        return;
    }

    let (screen_w, _) = get_primary_screen_size();
    let orb_x = (screen_w - 170).max(20);
    let orb_y = 84;

    if let Ok(win) =
        WebviewWindowBuilder::new(app, "orb", WebviewUrl::App("index.html?window=orb".into()))
            .title("wuwa-orb")
            .inner_size(124.0, 124.0)
            .position(orb_x as f64, orb_y as f64)
            .transparent(true)
            .background_color(tauri::window::Color(0, 0, 0, 0))
            .decorations(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .visible(false)
            .focused(false)
            .build()
    {
        let hwnd = extract_hwnd_from_webview(&win);
        if hwnd != 0 {
            configure_frameless_transparent_overlay(hwnd);
            move_hwnd(hwnd, orb_x, orb_y);
            let is_fg = Win32WindowMonitor.is_game_foreground();
            set_hwnd_visible(hwnd, is_fg);
        }
        handles.orb_hwnd.store(hwnd, Ordering::Relaxed);
    }
}

fn emit_all_updates(app: &AppHandle, s: &AppState) {
    let _ = app.emit("state-changed", build_shell_snapshot(s));
    let _ = app.emit("orb-updated", build_orb_dto(s));
}

#[tauri::command]
pub fn get_shell_snapshot(state: State<'_, SharedState>) -> Result<ShellSnapshotDto, String> {
    let s = state.lock().map_err(|e| e.to_string())?;
    Ok(build_shell_snapshot(&s))
}

#[tauri::command]
pub fn get_roster_data(state: State<'_, SharedState>) -> Result<Vec<RosterCharacterDto>, String> {
    let s = state.lock().map_err(|e| e.to_string())?;
    Ok(s.roster
        .iter()
        .map(|r| {
            let elem_icon = s.resolve_asset_url(s.assets.element_icon(&r.element));
            let avatar_url = s.resolve_asset_url(s.assets.character_circle(&s.db, &r.character_id));
            let portrait_url =
                s.resolve_asset_url(s.assets.character_portrait(&s.db, &r.character_id));
            let weapon_icon_url = s.resolve_asset_url(s.assets.weapon_icon(&s.db, &r.weapon_name));
            let slots = r
                .slots
                .iter()
                .map(|sl| EchoSlotDto {
                    slot_index: sl.slot_index,
                    echo_name: sl.echo_name.clone(),
                    echo_icon_url: s.resolve_asset_url(s.assets.echo_icon(&s.db, &sl.echo_name)),
                    cost: sl.cost,
                    sonata_set: sl.sonata_set.clone(),
                    main_stat_text: sl.main_stat_text.clone(),
                    score: sl.score,
                    grade: sl.grade.clone(),
                    substats: sl
                        .substats
                        .iter()
                        .map(|(lbl, val, tier, total, contrib)| SubstatDto {
                            label: lbl.clone(),
                            value: val.clone(),
                            tier: *tier,
                            total: *total,
                            contrib: format!("+{:.1}", contrib),
                            weight: infer_substat_weight(lbl),
                        })
                        .collect(),
                })
                .collect();
            RosterCharacterDto {
                character_id: r.character_id.clone(),
                name: r.name.clone(),
                element: r.element.clone(),
                element_icon_url: elem_icon,
                avatar_url,
                portrait_url,
                sequence: r.sequence,
                weapon_name: r.weapon_name.clone(),
                weapon_icon_url,
                weapon_rank: r.weapon_rank,
                total_score: r.total_score,
                avg_grade: r.avg_grade.clone(),
                effective_rolls: r.effective_rolls,
                crit_rate_pct: r.crit_rate_pct,
                crit_dmg_pct: r.crit_dmg_pct,
                er_pct: r.er_pct,
                target_er_pct: r.target_er_pct,
                combat_panel: r.combat_panel.clone(),
                self_buff_tags: r.self_buff_tags.clone(),
                slots,
            }
        })
        .collect())
}

#[tauri::command]
pub fn get_backpack_data(state: State<'_, SharedState>) -> Result<Vec<BackpackEchoDto>, String> {
    let s = state.lock().map_err(|e| e.to_string())?;
    Ok(s.backpack_echoes
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let echo_icon_url = s.resolve_asset_url(s.assets.echo_icon(&s.db, &item.echo_name));
            let (equipped_name, equipped_avatar_url) = match &item.equipped_by {
                Some(cid) => {
                    let cname =
                        s.db.find_character(cid)
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| cid.clone());
                    let av = s.resolve_asset_url(s.assets.character_circle(&s.db, cid));
                    (Some(cname), av)
                }
                None => (None, None),
            };
            BackpackEchoDto {
                index: idx,
                echo_name: item.echo_name.clone(),
                echo_icon_url,
                cost: item.cost,
                level: item.level,
                sonata_set: item.sonata_set.clone(),
                main_stat_text: item.main_stat_text.clone(),
                score: item.score,
                grade: item.grade.clone(),
                equipped_by: item.equipped_by.clone(),
                equipped_name,
                equipped_avatar_url,
                substats: item
                    .substats
                    .iter()
                    .map(|(lbl, val, tier, total, sc, w)| SubstatDto {
                        label: lbl.clone(),
                        value: val.clone(),
                        tier: *tier,
                        total: *total,
                        contrib: if *sc > 0.0 {
                            format!("+{:.1}", sc)
                        } else {
                            "—".into()
                        },
                        weight: *w,
                    })
                    .collect(),
            }
        })
        .collect())
}

#[tauri::command]
pub fn get_teams_data(state: State<'_, SharedState>) -> Result<Vec<TeamPresetDto>, String> {
    let s = state.lock().map_err(|e| e.to_string())?;
    Ok(s.teams
        .iter()
        .enumerate()
        .map(|(idx, t)| {
            let members = t
                .members
                .iter()
                .map(|cid| {
                    let ch = s.db.find_character(cid);
                    let name = ch.map(|c| c.name.clone()).unwrap_or_else(|| cid.clone());
                    let element = ch.map(|c| c.element.clone()).unwrap_or_default();
                    let element_icon_url = s.resolve_asset_url(s.assets.element_icon(&element));
                    let avatar_url = s.resolve_asset_url(s.assets.character_circle(&s.db, cid));
                    let roster_m = s.roster.iter().find(|r| r.character_id == *cid);
                    let sequence = roster_m.map(|r| r.sequence).unwrap_or(0);
                    let weapon_name = roster_m
                        .map(|r| r.weapon_name.clone())
                        .unwrap_or_else(|| "默认武器".into());
                    let weapon_rank = roster_m.map(|r| r.weapon_rank).unwrap_or(1);
                    let panel = t
                        .member_panels
                        .iter()
                        .find(|p| p.character_id == *cid)
                        .cloned();
                    let echoes = roster_m
                        .map(|r| {
                            r.slots
                                .iter()
                                .map(|sl| EchoSlotDto {
                                    slot_index: sl.slot_index,
                                    echo_name: sl.echo_name.clone(),
                                    echo_icon_url: s.resolve_asset_url(
                                        s.assets.echo_icon(&s.db, &sl.echo_name),
                                    ),
                                    cost: sl.cost,
                                    sonata_set: sl.sonata_set.clone(),
                                    main_stat_text: sl.main_stat_text.clone(),
                                    score: sl.score,
                                    grade: sl.grade.clone(),
                                    substats: sl
                                        .substats
                                        .iter()
                                        .map(|(lbl, val, tier, total, contrib)| SubstatDto {
                                            label: lbl.clone(),
                                            value: val.clone(),
                                            tier: *tier,
                                            total: *total,
                                            contrib: format!("+{:.1}", contrib),
                                            weight: infer_substat_weight(lbl),
                                        })
                                        .collect(),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    TeamMemberDto {
                        character_id: cid.clone(),
                        name,
                        element,
                        element_icon_url,
                        avatar_url,
                        sequence,
                        weapon_name,
                        weapon_rank,
                        panel,
                        echoes,
                    }
                })
                .collect();

            TeamPresetDto {
                index: idx,
                id: t.id.clone(),
                name: t.name.clone(),
                is_template: t.is_template,
                team_combat_power: t.team_combat_power,
                grade: t.grade.clone(),
                members,
                team_buffs: t
                    .team_buffs
                    .iter()
                    .map(|b| TeamBuffDto {
                        id: b.id.clone(),
                        source_char_id: b.source_char_id.clone(),
                        source_tag: b.source_tag.clone(),
                        label: b.label.clone(),
                        stat_key: b.stat_key.clone(),
                        value_pct: b.value_pct,
                        scope: b.scope,
                        target_members: b.target_members.clone(),
                    })
                    .collect(),
            }
        })
        .collect())
}

#[tauri::command]
pub fn get_sync_logs(state: State<'_, SharedState>) -> Result<SyncLogsDto, String> {
    let s = state.lock().map_err(|e| e.to_string())?;
    Ok(SyncLogsDto {
        kuro_has_token: s.kuro_has_token,
        kuro_last_sync_at: s.kuro_last_sync_at.clone(),
        kuro_sync_progress: s.kuro_sync_progress.clone(),
        is_syncing: s.feixun_orb.is_syncing,
        logs: s.sync_logs.clone(),
        orb: build_orb_dto(&s),
    })
}

#[tauri::command]
pub fn get_hud_state(state: State<'_, SharedState>) -> Result<HudStateDto, String> {
    let s = state.lock().map_err(|e| e.to_string())?;
    Ok(build_hud_dto(&s))
}

#[tauri::command]
pub fn get_orb_state(state: State<'_, SharedState>) -> Result<OrbStateDto, String> {
    let s = state.lock().map_err(|e| e.to_string())?;
    Ok(build_orb_dto(&s))
}

#[tauri::command]
pub fn get_active_training_character(
    state: State<'_, SharedState>,
) -> Result<Option<String>, String> {
    let s = state.lock().map_err(|e| e.to_string())?;
    Ok(s.active_training_character())
}

#[tauri::command]
pub fn set_active_training_character(
    app: AppHandle,
    state: State<'_, SharedState>,
    character_id: String,
) -> Result<ShellSnapshotDto, String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.set_active_training_character(&character_id)?;
    if s.current_detection.is_some() {
        s.rescore_current_detection();
        let _ = app.emit("hud-updated", build_hud_dto(&s));
    }
    emit_all_updates(&app, &s);
    Ok(build_shell_snapshot(&s))
}

#[tauri::command]
pub fn switch_account(
    app: AppHandle,
    state: State<'_, SharedState>,
    uid: String,
) -> Result<ShellSnapshotDto, String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.switch_account(&uid);
    emit_all_updates(&app, &s);
    Ok(build_shell_snapshot(&s))
}

#[tauri::command]
pub fn skip_onboarding(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<ShellSnapshotDto, String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.skip_onboarding();
    emit_all_updates(&app, &s);
    Ok(build_shell_snapshot(&s))
}

#[tauri::command]
pub fn open_kurobbs_browser(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<ShellSnapshotDto, String> {
    open_kurobbs_in_browser();
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.status_banner = "已在浏览器打开库街区，登录后可点击「复制提取脚本」并在控制台粘贴回车".into();
    emit_all_updates(&app, &s);
    Ok(build_shell_snapshot(&s))
}

#[tauri::command]
pub fn set_status_banner(
    app: AppHandle,
    state: State<'_, SharedState>,
    message: String,
) -> Result<ShellSnapshotDto, String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.status_banner = message;
    emit_all_updates(&app, &s);
    Ok(build_shell_snapshot(&s))
}

#[tauri::command]
pub fn import_kuro_token(
    app: AppHandle,
    state: State<'_, SharedState>,
    raw_text: String,
) -> Result<ShellSnapshotDto, String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.import_kuro_token_from_text(Some(raw_text));
    emit_all_updates(&app, &s);
    Ok(build_shell_snapshot(&s))
}

fn spawn_kuro_sync_task(app: AppHandle, shared: SharedState, force_overwrite: bool) {
    let (db, is_syncing) = {
        let mut s = match shared.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if s.feixun_orb.is_syncing {
            return;
        }
        if load_credentials(&PathBuf::from(DEFAULT_CRED_PATH))
            .ok()
            .flatten()
            .is_none()
        {
            s.record_sync_error(
                SyncErrorKind::AuthExpired,
                "未保存库街区凭证，需要重新授权。".into(),
            );
            s.status_banner = "未保存库街区凭证，请先导入 Token 或手机号登录".into();
            emit_all_updates(&app, &s);
            return;
        }
        s.feixun_orb.is_syncing = true;
        s.sync_error = None;
        s.kuro_sync_progress = Some("正在连接库街区获取绑定角色与玩家名称...".into());
        s.status_banner = "库街区覆盖同步中（库街区数据存在延时，请耐心等待）...".into();
        emit_all_updates(&app, &s);
        (Arc::clone(&s.db), true)
    };
    let _ = is_syncing;

    std::thread::spawn(move || {
        let res = (|| -> anyhow::Result<(crate::kurobbs::KuroSyncReport, Option<String>)> {
            let creds = load_credentials(&PathBuf::from(DEFAULT_CRED_PATH))?
                .ok_or_else(|| anyhow::anyhow!("未找到库街区凭证"))?;
            let archive = LocalArchive::open(&PathBuf::from("data/local_archive.sqlite"))?;
            let client = KuroBbsClient::new(creds);
            let rep = client.sync_all_characters(&db, &archive, force_overwrite, |_p| {})?;
            let latest_uid = archive.get_meta("kurobbs_role_id").ok().flatten();
            if let Some(ref u) = latest_uid {
                let _ = archive.set_meta("last_active_uid", u);
            }
            Ok((rep, latest_uid))
        })();

        if let Ok(mut s) = shared.lock() {
            s.feixun_orb.is_syncing = false;
            s.kuro_sync_progress = None;
            match res {
                Ok((rep, latest_uid)) => {
                    if let Some(u) = latest_uid {
                        s.active_uid = u;
                    }
                    s.needs_onboarding = false;
                    s.reload_roster_from_archive();
                    s.feixun_orb.trigger_burst();
                    s.clear_sync_error();
                    s.status_banner = format!(
                        "库街区同步完成 [UID:{} · {}]：{} 名角色 / {} 件声骸",
                        s.active_uid,
                        s.active_player_name,
                        rep.characters_synced,
                        rep.echoes_synced
                    );
                }
                Err(err) => {
                    let message = format!("{err:#}");
                    logging::log_error("ui", &format!("KuroBBS sync error: {message}"));
                    let kind = classify_sync_error(&message);
                    s.record_sync_error(kind, message.clone());
                    s.status_banner = format!("库街区同步失败: {message}");
                }
            }
            emit_all_updates(&app, &s);
        }
    });
}

#[tauri::command]
pub fn run_kuro_sync(
    app: AppHandle,
    state: State<'_, SharedState>,
    force_overwrite: bool,
) -> Result<(), String> {
    logging::log_info(
        "ui",
        &format!("starting KuroBBS sync force_overwrite={}", force_overwrite),
    );
    spawn_kuro_sync_task(app, Arc::clone(state.inner()), force_overwrite);
    Ok(())
}

#[tauri::command]
pub fn login_kuro_sms(
    app: AppHandle,
    state: State<'_, SharedState>,
    mobile: String,
    sms_code: String,
) -> Result<(), String> {
    let m = mobile.trim().to_string();
    let c = sms_code.trim().to_string();
    if m.is_empty() || c.is_empty() {
        return Err("请输入手机号和验证码".into());
    }

    let shared = Arc::clone(state.inner());
    {
        let mut s = shared.lock().map_err(|e| e.to_string())?;
        if s.feixun_orb.is_syncing {
            return Ok(());
        }
        s.feixun_orb.is_syncing = true;
        s.kuro_sync_progress = Some("正在通过手机号验证码登录库街区并绑定设备标识...".into());
        s.status_banner = "正在登录库街区（sdkLogin）...".into();
        emit_all_updates(&app, &s);
    }

    std::thread::spawn(move || {
        let res = (|| -> anyhow::Result<()> {
            let creds = KuroBbsClient::login_with_sms_code(&m, &c)?;
            save_credentials(&PathBuf::from(DEFAULT_CRED_PATH), &creds)?;
            Ok(())
        })();

        let mut ok_sync = false;
        if let Ok(mut s) = shared.lock() {
            s.feixun_orb.is_syncing = false;
            s.kuro_sync_progress = None;
            match res {
                Ok(()) => {
                    s.kuro_has_token = true;
                    s.status_banner = "库街区登录成功！正在自动拉取角色数据...".into();
                    ok_sync = true;
                }
                Err(err) => {
                    logging::log_error("ui", &format!("sdkLogin failed: {err:#}"));
                    s.status_banner = format!("手机号登录失败: {err:#}");
                }
            }
            emit_all_updates(&app, &s);
        }
        if ok_sync {
            spawn_kuro_sync_task(app, shared, true);
        }
    });

    Ok(())
}

#[tauri::command]
pub fn refresh_single_character(
    app: AppHandle,
    state: State<'_, SharedState>,
    char_id: String,
) -> Result<(), String> {
    let shared = Arc::clone(state.inner());
    {
        let mut s = shared.lock().map_err(|e| e.to_string())?;
        s.feixun_orb.is_syncing = true;
        s.status_banner = format!("正在刷新角色 {} 的库街区数据...", char_id);
        emit_all_updates(&app, &s);
    }

    std::thread::spawn(move || {
        if let Ok(mut s) = shared.lock() {
            s.refresh_single_character_from_kuro(&char_id);
            s.feixun_orb.is_syncing = false;
            emit_all_updates(&app, &s);
        }
    });
    Ok(())
}

#[tauri::command]
pub fn export_character_card(
    app: AppHandle,
    state: State<'_, SharedState>,
    char_id: String,
) -> Result<String, String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    let Some(card) = s.roster.iter().find(|c| c.character_id == char_id).cloned() else {
        return Err("未找到指定角色".into());
    };
    let out = PathBuf::from(format!("exports/{}_card.png", card.character_id));
    match crate::export::export_character_card_png(&s.db, &s.assets, &card, &out) {
        Ok(saved) => {
            let msg = format!("已导出练度长图 -> {}", saved.display());
            s.status_banner = msg.clone();
            emit_all_updates(&app, &s);
            Ok(msg)
        }
        Err(e) => {
            let msg = format!("导出练度长图失败: {e:#}");
            s.status_banner = msg.clone();
            emit_all_updates(&app, &s);
            Err(msg)
        }
    }
}

#[tauri::command]
pub fn clear_kuro_credentials(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<ShellSnapshotDto, String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.clear_kuro_credentials();
    emit_all_updates(&app, &s);
    Ok(build_shell_snapshot(&s))
}

#[tauri::command]
pub fn toggle_team_buff_member(
    app: AppHandle,
    state: State<'_, SharedState>,
    team_idx: usize,
    buff_idx: usize,
    char_id: String,
) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.toggle_team_buff_member(team_idx, buff_idx, &char_id);
    emit_all_updates(&app, &s);
    Ok(())
}

#[tauri::command]
pub fn open_dashboard_window(app: AppHandle) {
    ensure_dashboard_window(&app);
}

#[tauri::command]
pub fn show_hud_window(app: AppHandle, handles: State<'_, Arc<OverlayHandles>>) {
    create_hud_window(&app, handles.inner());
}

#[tauri::command]
pub fn show_orb_window(app: AppHandle, handles: State<'_, Arc<OverlayHandles>>) {
    create_orb_window(&app, handles.inner());
}

#[tauri::command]
pub fn trigger_orb_burst(app: AppHandle, state: State<'_, SharedState>) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.feixun_orb.trigger_burst();
    let _ = app.emit("orb-updated", build_orb_dto(&s));
    Ok(())
}

#[tauri::command]
pub fn get_orb_window_pos(handles: State<'_, Arc<OverlayHandles>>) -> Option<(i32, i32)> {
    let hwnd = handles.orb_hwnd.load(Ordering::Relaxed);
    get_window_rect_origin(hwnd)
}

#[tauri::command]
pub fn move_orb_window(handles: State<'_, Arc<OverlayHandles>>, x: i32, y: i32) {
    let hwnd = handles.orb_hwnd.load(Ordering::Relaxed);
    move_hwnd(hwnd, x, y);
}

#[tauri::command]
pub fn quit_app(app: AppHandle, handles: State<'_, Arc<OverlayHandles>>) {
    set_hwnd_visible(handles.hud_hwnd.load(Ordering::Relaxed), false);
    set_hwnd_visible(handles.orb_hwnd.load(Ordering::Relaxed), false);
    app.exit(0);
}
