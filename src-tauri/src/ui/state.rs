//! Shared UI application state bridging `GameDatabase`, `LocalArchive`, and Tauri commands.
//! Production flow: strictly loads persisted UID accounts, characters, echoes, and sync logs from SQLite.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::assets::AssetIndex;
use crate::db::GameDatabase;
use crate::kurobbs::{
    clear_credentials, load_credentials, parse_credentials_from_text, save_credentials,
    KuroBbsClient, DEFAULT_CRED_PATH,
};
use crate::logging;
use crate::scorer::{
    compute_character_combat_panel, evaluate_echo, recommend_characters_for_echo_with_roster,
    weapon_qualifies_for_dynamic, AppliedTeamBuffs, CharacterCombatPanel, ScoreRequest,
};
use crate::storage::{AccountRecord, LocalArchive};
use crate::types::{
    CharacterMatchRecommendation, DetectionResponse, LayoutAnchors, ScoreReport, ScreenType,
    TimingBreakdown,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncErrorKind {
    AuthExpired,
    PrivacyOff,
    Interrupted,
    RateLimited,
}

impl SyncErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuthExpired => "auth_expired",
            Self::PrivacyOff => "privacy_off",
            Self::Interrupted => "interrupted",
            Self::RateLimited => "rate_limited",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SyncErrorInfo {
    pub kind: SyncErrorKind,
    pub message: String,
    pub at: String,
}

/// Stores the active training character per account in the local archive meta table.
pub fn training_character_meta_key(uid: &str) -> String {
    format!("active_training_character:{uid}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = year + if month <= 2 { 1 } else { 0 };
    (year, month as u32, day as u32)
}

/// RFC3339 / ISO-8601 UTC timestamp so `Date.parse` / `formatRelativeTime` work.
fn sync_error_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let remainder = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = remainder / 3_600;
    let minute = (remainder % 3_600) / 60;
    let second = remainder % 60;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, month, day, hour, minute, second
    )
}

pub fn classify_sync_error(message: &str) -> SyncErrorKind {
    let lower = message.to_lowercase();
    if message.contains("隐私") || message.contains("展示权限") {
        SyncErrorKind::PrivacyOff
    } else if message.contains("频繁")
        || message.contains("限流")
        || lower.contains("rate limit")
        || lower.contains("too many")
        || lower.contains("429")
    {
        SyncErrorKind::RateLimited
    } else if message.contains("登录")
        || message.contains("凭证")
        || message.contains("风控")
        || lower.contains("token")
        || lower.contains("auth")
        || lower.contains("401")
    {
        SyncErrorKind::AuthExpired
    } else {
        SyncErrorKind::Interrupted
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeixunOrbState {
    pub burst_seq: u64,
    pub is_syncing: bool,
    pub active_character_id: Option<String>,
}

impl FeixunOrbState {
    pub fn trigger_burst(&mut self) {
        self.burst_seq = self.burst_seq.wrapping_add(1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardTab {
    Roster,
    Backpack,
    Teams,
    TeamDetail(usize),
    SyncHistory,
}

#[derive(Debug, Clone)]
pub struct BackpackEchoItem {
    pub echo_name: String,
    pub cost: u8,
    pub level: u8,
    pub sonata_set: String,
    pub main_stat_text: String,
    pub score: f64,
    pub grade: String,
    pub equipped_by: Option<String>,
    /// (label, value_str, tier_index, total_tiers, substat_score, weight)
    pub substats: Vec<(String, String, usize, usize, f64, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BuffScope {
    SelfOnly,
    TeammatesOnly,
    AnyMember,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuffToggle {
    pub id: String,
    pub source_char_id: String,
    pub source_tag: String,
    pub label: String,
    pub stat_key: String,
    pub value_pct: f64,
    pub scope: BuffScope,
    pub target_members: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct EchoSlotPreview {
    pub slot_index: u8,
    pub echo_name: String,
    pub cost: u8,
    pub sonata_set: String,
    pub main_stat_text: String,
    pub score: f64,
    pub grade: String,
    /// (label, value_str, tier_index, total_tiers, substat_score)
    pub substats: Vec<(String, String, usize, usize, f64)>,
}

#[derive(Debug, Clone)]
pub struct RosterCharacterCard {
    pub character_id: String,
    pub name: String,
    pub element: String,
    pub sequence: u8,
    pub weapon_name: String,
    pub weapon_level: u8,
    pub weapon_rank: u8,
    pub total_score: f64,
    pub avg_grade: String,
    pub effective_rolls: usize,
    pub crit_rate_pct: f64,
    pub crit_dmg_pct: f64,
    pub er_pct: f64,
    pub target_er_pct: f64,
    pub combat_panel: Option<CharacterCombatPanel>,
    pub self_buff_tags: Vec<String>,
    pub slots: Vec<EchoSlotPreview>,
}

#[derive(Debug, Clone)]
pub struct TeamPreset {
    pub id: String,
    pub name: String,
    pub is_template: bool,
    pub members: Vec<String>,
    pub combined_score: f64,
    pub grade: String,
    pub team_combat_power: f64,
    pub member_panels: Vec<CharacterCombatPanel>,
    pub team_buffs: Vec<BuffToggle>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLogItem {
    pub timestamp: String,
    pub page_type: String,
    pub character_name: String,
    pub summary: String,
    pub status: String,
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct LiveDetectionOutcome {
    pub has_detection: bool,
    pub orb_changed: bool,
}

pub struct AppState {
    pub db: Arc<GameDatabase>,
    pub assets: AssetIndex,
    pub active_tab: DashboardTab,
    pub selected_roster_idx: usize,
    pub selected_echo_slot: usize,
    pub selected_backpack_idx: usize,
    pub use_dynamic_weights: bool,
    pub current_detection: Option<DetectionResponse>,
    pub current_score: Option<ScoreReport>,
    pub cross_matches: Vec<CharacterMatchRecommendation>,
    pub buff_toggles: Vec<BuffToggle>,
    pub roster: Vec<RosterCharacterCard>,
    pub backpack_echoes: Vec<BackpackEchoItem>,
    pub teams: Vec<TeamPreset>,
    pub sync_logs: Vec<SyncLogItem>,
    pub status_banner: String,
    pub feixun_orb: FeixunOrbState,
    pub active_uid: String,
    pub active_player_name: String,
    pub active_player_avatar: Option<PathBuf>,
    pub accounts: Vec<AccountRecord>,
    pub needs_onboarding: bool,
    pub overlays_visible: bool,
    pub kuro_has_token: bool,
    pub kuro_last_sync_at: Option<String>,
    pub kuro_sync_progress: Option<String>,
    pub sync_error: Option<SyncErrorInfo>,
}

impl AppState {
    pub fn load_default() -> Self {
        logging::log_info("ui", "AppState::load_default() loading data/ game database");
        let data_dir = PathBuf::from("data");
        let db = Arc::new(
            GameDatabase::load_from_dir(&data_dir).expect("failed to load data/ game database"),
        );
        logging::log_info(
            "ui",
            &format!("loaded {} characters from data/", db.characters.len()),
        );

        let archive_ok = LocalArchive::open(&PathBuf::from("data/local_archive.sqlite")).ok();
        let accounts = archive_ok
            .as_ref()
            .and_then(|a| a.list_accounts().ok())
            .unwrap_or_default();
        let last_uid = archive_ok
            .as_ref()
            .and_then(|a| a.get_meta("last_active_uid").ok().flatten());

        let needs_onboarding = accounts.is_empty();
        let active_acc = last_uid
            .as_deref()
            .and_then(|lu| accounts.iter().find(|a| a.uid == lu))
            .or_else(|| accounts.first())
            .cloned();

        let active_uid = active_acc
            .as_ref()
            .map(|a| a.uid.clone())
            .unwrap_or_default();
        let active_player_name = active_acc
            .as_ref()
            .map(|a| a.player_name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| {
                if needs_onboarding {
                    "未绑定账号".to_string()
                } else {
                    "漂泊者".to_string()
                }
            });
        let active_player_avatar = active_acc
            .as_ref()
            .and_then(|a| a.avatar_path.as_deref())
            .map(PathBuf::from)
            .filter(|p| p.exists());
        let kuro_has_token = load_credentials(&PathBuf::from(DEFAULT_CRED_PATH))
            .ok()
            .flatten()
            .is_some();
        let kuro_last_sync_at = active_acc
            .as_ref()
            .and_then(|a| a.kuro_last_sync_at.map(|ts| ts.to_string()));

        let status_banner = if needs_onboarding {
            "首次使用：请导入库街区 Token 拉取角色数据，或等待游戏内自动识别 UID".into()
        } else {
            format!(
                "就绪 · 已加载账号 {} (UID {})",
                active_player_name, active_uid
            )
        };

        let mut app = Self {
            db,
            assets: AssetIndex::load("."),
            active_tab: DashboardTab::Roster,
            selected_roster_idx: 0,
            selected_echo_slot: 0,
            selected_backpack_idx: 0,
            use_dynamic_weights: true,
            current_detection: None,
            current_score: None,
            cross_matches: Vec::new(),
            buff_toggles: Vec::new(),
            roster: Vec::new(),
            backpack_echoes: Vec::new(),
            teams: Vec::new(),
            sync_logs: Vec::new(),
            status_banner,
            feixun_orb: FeixunOrbState::default(),
            active_uid,
            active_player_name,
            active_player_avatar,
            accounts,
            needs_onboarding,
            overlays_visible: false,
            kuro_has_token,
            kuro_last_sync_at,
            kuro_sync_progress: None,
            sync_error: None,
        };
        if !app.needs_onboarding {
            app.reload_roster_from_archive();
        }
        app
    }

    pub fn active_training_character(&self) -> Option<String> {
        self.feixun_orb.active_character_id.clone()
    }

    /// Persists the training character for the active account and keeps the orb target in sync.
    pub fn set_active_training_character(&mut self, character_id: &str) -> Result<(), String> {
        let cid = character_id.trim();
        if cid.is_empty() {
            return Err("培养角色不能为空".into());
        }
        let Some(pos) = self
            .roster
            .iter()
            .position(|character| character.character_id == cid)
        else {
            return Err("该角色不在当前账号档案中".into());
        };
        if self.active_uid.trim().is_empty() {
            return Err("当前没有已绑定的账号".into());
        }
        let archive = LocalArchive::open(&PathBuf::from("data/local_archive.sqlite"))
            .map_err(|e| format!("打开本地档案失败: {e}"))?;
        archive
            .set_meta(&training_character_meta_key(&self.active_uid), cid)
            .map_err(|e| format!("保存培养角色失败: {e}"))?;

        self.selected_roster_idx = pos;
        self.feixun_orb.active_character_id = Some(cid.to_string());
        Ok(())
    }

    pub fn clear_sync_error(&mut self) {
        self.sync_error = None;
    }

    pub fn record_sync_error(&mut self, kind: SyncErrorKind, message: String) {
        self.sync_error = Some(SyncErrorInfo {
            kind,
            message,
            at: sync_error_timestamp(),
        });
    }

    /// Converts a local asset `PathBuf` (e.g. `./assets/characters/avatar_circle/1102.webp`)
    /// into a `http://wuwa-asset.localhost/...` URL served by Tauri's custom protocol.
    pub fn resolve_asset_url(&self, path: Option<PathBuf>) -> Option<String> {
        let p = path?;
        let s = p.to_string_lossy().replace('\\', "/");
        let rel = if let Some(idx) = s.find("assets/") {
            &s[idx + "assets/".len()..]
        } else {
            s.trim_start_matches("./")
        };
        Some(format!("http://wuwa-asset.localhost/{}", rel))
    }

    pub fn skip_onboarding(&mut self) {
        self.needs_onboarding = false;
        self.status_banner = "已跳过冷启动引导 · 等待游戏内识别 UID 自动建档".into();
        logging::log_info("ui", "user skipped first-run onboarding");
    }

    pub fn recompute_roster_panels(&mut self) {
        for r in &mut self.roster {
            let Some(ch) = self.db.find_character(&r.character_id) else {
                continue;
            };
            let weapon = self.db.find_weapon(&r.weapon_name);
            let echo_cr = (r.crit_rate_pct - 5.0).max(0.0);
            let echo_cd = (r.crit_dmg_pct - 150.0).max(0.0);
            let echo_er = (r.er_pct - 100.0).max(0.0);
            let echo_atk_pct = if ch.scaling_stat == "atk" { 62.0 } else { 18.0 };
            let echo_hp_pct = if ch.scaling_stat == "hp" { 75.0 } else { 0.0 };
            let echo_dmg = 60.0;

            let mut self_tags = Vec::new();
            let mut self_buffs = AppliedTeamBuffs::default();

            for sl in &r.slots {
                for (lbl, val_str, _, _, _) in &sl.substats {
                    let v = val_str
                        .trim()
                        .trim_end_matches('%')
                        .parse::<f64>()
                        .unwrap_or(0.0);
                    if lbl.contains("普攻") {
                        self_buffs.basic_dmg_pct += v;
                    } else if lbl.contains("重击") {
                        self_buffs.heavy_dmg_pct += v;
                    } else if lbl.contains("共鸣技能") {
                        self_buffs.skill_dmg_pct += v;
                    } else if lbl.contains("共鸣解放") {
                        self_buffs.liberation_dmg_pct += v;
                    }
                }
            }

            if let Some(w) = weapon {
                if let (Some(lbl), Some(val)) = (&w.sub_stat_label, &w.sub_stat_value) {
                    self_tags.push(format!("武器 {} · {} {}", w.name, lbl, val));
                }
                for wb in &w.provided_buffs {
                    if let Some(v) = wb.value_pct {
                        self_tags.push(format!("武器被动 · {} +{:.0}%", wb.stat, v));
                        match wb.stat.as_str() {
                            "atk_pct" => self_buffs.atk_pct += v,
                            "hp_pct" => self_buffs.hp_pct += v,
                            "crit_rate" => self_buffs.crit_rate_pct += v,
                            "crit_dmg" => self_buffs.crit_dmg_pct += v,
                            "all_dmg_bonus" => self_buffs.dmg_bonus_pct += v,
                            "energy_regen" => self_buffs.er_pct += v,
                            _ => {}
                        }
                    }
                }
            }

            if let Some(first_slot) = r.slots.first() {
                if !first_slot.sonata_set.is_empty() {
                    self_tags.push(format!("套装 {} · 属伤 +20%", first_slot.sonata_set));
                    self_buffs.dmg_bonus_pct += 20.0;
                }
            }

            for b in self.db.active_provided_buffs(ch, r.sequence) {
                if b.target == "self" || b.target == "team" {
                    if let Some(v) = b.value_pct {
                        if b.stat == "crit_dmg" && v > 150.0 {
                            continue;
                        }
                        self_tags.push(format!("{} · {} +{:.0}%", b.source, b.stat, v));
                        match b.stat.as_str() {
                            "atk_pct" => self_buffs.atk_pct += v,
                            "hp_pct" => self_buffs.hp_pct += v,
                            "crit_rate" => self_buffs.crit_rate_pct += v,
                            "crit_dmg" => self_buffs.crit_dmg_pct += v,
                            "all_dmg_bonus" => self_buffs.dmg_bonus_pct += v,
                            "energy_regen" => self_buffs.er_pct += v,
                            _ => {}
                        }
                    }
                }
            }

            let panel = compute_character_combat_panel(
                ch,
                r.sequence,
                weapon,
                echo_cr,
                echo_cd,
                echo_er,
                echo_atk_pct,
                echo_hp_pct,
                echo_dmg,
                &self_buffs,
            );
            r.combat_panel = Some(panel);
            r.self_buff_tags = self_tags;
        }
    }

    pub fn toggle_team_buff_member(&mut self, team_idx: usize, buff_idx: usize, char_id: &str) {
        if let Some(team) = self.teams.get_mut(team_idx) {
            if let Some(buff) = team.team_buffs.get_mut(buff_idx) {
                match buff.scope {
                    BuffScope::SelfOnly if char_id != buff.source_char_id => return,
                    BuffScope::TeammatesOnly if char_id == buff.source_char_id => return,
                    _ => {}
                }
                if let Some(pos) = buff.target_members.iter().position(|m| m == char_id) {
                    buff.target_members.remove(pos);
                } else {
                    buff.target_members.push(char_id.to_string());
                }
            }
        }
        self.recompute_team_power(team_idx);
    }

    pub fn recompute_team_power(&mut self, team_idx: usize) {
        let Some(team) = self.teams.get(team_idx).cloned() else {
            return;
        };
        let mut panels = Vec::with_capacity(team.members.len());
        let mut total_power = 0.0;

        for cid in &team.members {
            let Some(ch) = self.db.find_character(cid) else {
                continue;
            };
            let roster_m = self.roster.iter().find(|r| r.character_id == *cid);
            let seq = roster_m.map(|r| r.sequence).unwrap_or(0);
            let weapon = roster_m.and_then(|r| self.db.find_weapon(&r.weapon_name));

            let echo_cr = roster_m
                .map(|r| (r.crit_rate_pct - 5.0).max(0.0))
                .unwrap_or(45.0);
            let echo_cd = roster_m
                .map(|r| (r.crit_dmg_pct - 150.0).max(0.0))
                .unwrap_or(65.0);
            let echo_er = roster_m
                .map(|r| (r.er_pct - 100.0).max(0.0))
                .unwrap_or(20.0);
            let echo_atk_pct = if ch.scaling_stat == "atk" { 62.0 } else { 18.0 };
            let echo_hp_pct = if ch.scaling_stat == "hp" { 75.0 } else { 0.0 };
            let echo_dmg = 60.0;

            let mut applied = AppliedTeamBuffs::default();
            if let Some(rm) = roster_m {
                for sl in &rm.slots {
                    for (lbl, val_str, _, _, _) in &sl.substats {
                        let v = val_str
                            .trim()
                            .trim_end_matches('%')
                            .parse::<f64>()
                            .unwrap_or(0.0);
                        if lbl.contains("普攻") {
                            applied.basic_dmg_pct += v;
                        } else if lbl.contains("重击") {
                            applied.heavy_dmg_pct += v;
                        } else if lbl.contains("共鸣技能") {
                            applied.skill_dmg_pct += v;
                        } else if lbl.contains("共鸣解放") {
                            applied.liberation_dmg_pct += v;
                        }
                    }
                }
            }
            for b in &team.team_buffs {
                if !b.target_members.iter().any(|t| t == cid) {
                    continue;
                }
                match b.stat_key.as_str() {
                    "crit_rate" => applied.crit_rate_pct += b.value_pct,
                    "crit_dmg" => applied.crit_dmg_pct += b.value_pct,
                    "atk_pct" => applied.atk_pct += b.value_pct,
                    "hp_pct" => applied.hp_pct += b.value_pct,
                    "def_pct" => applied.def_pct += b.value_pct,
                    "all_dmg_bonus" => applied.dmg_bonus_pct += b.value_pct,
                    "energy_regen" => applied.er_pct += b.value_pct,
                    "deepen" => applied.deepen_pct += b.value_pct,
                    _ => {}
                }
            }

            let panel = compute_character_combat_panel(
                ch,
                seq,
                weapon,
                echo_cr,
                echo_cd,
                echo_er,
                echo_atk_pct,
                echo_hp_pct,
                echo_dmg,
                &applied,
            );
            total_power += panel.combat_power;
            panels.push(panel);
        }

        if let Some(team_mut) = self.teams.get_mut(team_idx) {
            team_mut.member_panels = panels;
            team_mut.team_combat_power = total_power.round();
        }
    }

    pub fn import_kuro_token_from_text(&mut self, raw_text: Option<String>) -> bool {
        let Some(raw) = raw_text.filter(|s| !s.trim().is_empty()) else {
            self.status_banner = "输入为空，请先复制库街区 Token / cURL / Cookie".into();
            return false;
        };
        let Some(creds) = parse_credentials_from_text(&raw) else {
            self.status_banner =
                "未能识别出库街区 Token（支持提取脚本 JSON、cURL、Cookie 或纯 Token）".into();
            return false;
        };
        match save_credentials(&PathBuf::from(DEFAULT_CRED_PATH), &creds) {
            Ok(()) => {
                self.kuro_has_token = true;
                self.feixun_orb.trigger_burst();
                if matches!(
                    self.sync_error.as_ref().map(|error| error.kind),
                    Some(SyncErrorKind::AuthExpired)
                ) {
                    self.sync_error = None;
                }
                self.status_banner = "已加密保存库街区凭证，可点击「同步库街区数据」".into();
                true
            }
            Err(e) => {
                self.status_banner = format!("保存库街区凭证失败: {}", e);
                false
            }
        }
    }

    pub fn clear_kuro_credentials(&mut self) {
        match clear_credentials(&PathBuf::from(DEFAULT_CRED_PATH)) {
            Ok(_) => {
                self.kuro_has_token = false;
                self.sync_error = None;
                self.status_banner = "已断开库街区并清除本地加密凭证（练度档案已保留）".into();
            }
            Err(e) => {
                self.status_banner = format!("清除凭证失败: {}", e);
            }
        }
    }

    pub fn switch_account(&mut self, uid: &str) {
        let target = uid.trim();
        if target.is_empty() {
            return;
        }
        logging::log_info(
            "ui",
            &format!(
                "switching active account UID: {} -> {}",
                self.active_uid, target
            ),
        );
        self.active_uid = target.to_string();
        self.needs_onboarding = false;
        self.sync_error = None;
        self.selected_roster_idx = 0;
        self.selected_echo_slot = 0;
        self.selected_backpack_idx = 0;
        if let Ok(archive) = LocalArchive::open(&PathBuf::from("data/local_archive.sqlite")) {
            let _ = archive.upsert_account(&self.active_uid, None, None);
            let _ = archive.set_meta("last_active_uid", &self.active_uid);
            if let Ok(Some(acc)) = archive.get_account(&self.active_uid) {
                if !acc.player_name.is_empty() {
                    self.active_player_name = acc.player_name;
                }
                self.active_player_avatar = acc
                    .avatar_path
                    .as_deref()
                    .map(PathBuf::from)
                    .filter(|p| p.exists());
                self.kuro_last_sync_at = acc.kuro_last_sync_at.map(|t| t.to_string());
            }
            if let Ok(list) = archive.list_accounts() {
                self.accounts = list;
            }
        }
        self.reload_roster_from_archive();
        self.status_banner = format!(
            "已切换账号 UID: {} ({})",
            self.active_uid, self.active_player_name
        );
    }

    pub fn apply_live_detection(&mut self, det: DetectionResponse) -> LiveDetectionOutcome {
        let mut orb_changed = false;

        if let Some(ref uid) = det.uid {
            let u = uid.trim();
            if !u.is_empty() && u != self.active_uid {
                self.switch_account(u);
                orb_changed = true;
            }
        }

        let is_valid_echo =
            det.main_stat.is_some() && (det.echo_name.is_some() || !det.substats.is_empty());
        let is_character_view_screen = matches!(
            det.screen_type,
            crate::types::ScreenType::CharacterProfile
                | crate::types::ScreenType::EchoOverview
                | crate::types::ScreenType::WeaponPage
                | crate::types::ScreenType::ResonanceChainPage
        );

        // Character viewing screens (Profile / Weapon / EchoOverview / ResonanceChain) always switch
        // the active target character. Echo cards ("XX装配中") only set active_character_id when no
        // target character has been selected yet, so inspecting another character's equipped echo
        // still scores for the character you are currently building.
        if let Some(ref cname) = det.character_name {
            if let Some(ch) = self.db.find_character(cname) {
                let cid = ch.id.clone();
                let should_switch =
                    is_character_view_screen || self.feixun_orb.active_character_id.is_none();
                if should_switch
                    && self.feixun_orb.active_character_id.as_deref() != Some(cid.as_str())
                {
                    self.feixun_orb.active_character_id = Some(cid.clone());
                    self.feixun_orb.trigger_burst();
                    orb_changed = true;
                    logging::log_info("ui", &format!("switched orb active character -> {}", cid));
                }
                if should_switch {
                    if let Some(pos) = self.roster.iter().position(|r| r.character_id == cid) {
                        self.selected_roster_idx = pos;
                    }
                }
            }
        }

        if is_valid_echo {
            let roster_weapons: std::collections::HashMap<String, (u8, Option<String>, u8)> = self
                .roster
                .iter()
                .map(|r| {
                    (
                        r.character_id.clone(),
                        (r.sequence, Some(r.weapon_name.clone()), r.weapon_level),
                    )
                })
                .collect();
            let cross_matches =
                recommend_characters_for_echo_with_roster(&self.db, &det, 5, Some(&roster_weapons));
            let target_char_id = self
                .feixun_orb
                .active_character_id
                .clone()
                .or_else(|| {
                    det.character_name
                        .as_deref()
                        .and_then(|c| self.db.find_character(c))
                        .map(|c| c.id.clone())
                })
                .or_else(|| cross_matches.first().map(|m| m.character_id.clone()));

            let (seq, weapon_name, weapon_level) = target_char_id
                .as_deref()
                .and_then(|cid| self.roster.iter().find(|r| r.character_id == cid))
                .map(|r| (r.sequence, Some(r.weapon_name.clone()), r.weapon_level))
                .unwrap_or((0, None, 0));

            let use_dynamic = self.use_dynamic_weights
                && weapon_qualifies_for_dynamic(&self.db, weapon_name.as_deref(), weapon_level);

            let score = evaluate_echo(
                &self.db,
                &det,
                &ScoreRequest {
                    character_override: target_char_id.as_deref(),
                    sequence: seq,
                    weapon_override: if use_dynamic {
                        weapon_name.as_deref()
                    } else {
                        None
                    },
                    use_dynamic_weights: use_dynamic,
                },
            )
            .ok();

            self.current_detection = Some(det);
            self.current_score = score;
            self.cross_matches = cross_matches;
            LiveDetectionOutcome {
                has_detection: true,
                orb_changed,
            }
        } else {
            self.current_detection = None;
            self.current_score = None;
            self.cross_matches.clear();
            LiveDetectionOutcome {
                has_detection: false,
                orb_changed,
            }
        }
    }

    /// Loads characters, echoes, and sync logs strictly from `data/local_archive.sqlite` for `self.active_uid`.
    pub fn reload_roster_from_archive(&mut self) {
        let Ok(archive) = LocalArchive::open(&PathBuf::from("data/local_archive.sqlite")) else {
            return;
        };
        if let Ok(list) = archive.list_accounts() {
            self.accounts = list;
            if let Some(acc) = self.accounts.iter().find(|a| a.uid == self.active_uid) {
                if !acc.player_name.is_empty() {
                    self.active_player_name = acc.player_name.clone();
                }
                self.active_player_avatar = acc
                    .avatar_path
                    .as_deref()
                    .map(PathBuf::from)
                    .filter(|p| p.exists());
                if let Some(ts) = acc.kuro_last_sync_at {
                    self.kuro_last_sync_at = Some(ts.to_string());
                }
            }
        }

        if self.active_uid.is_empty() {
            self.roster.clear();
            self.backpack_echoes.clear();
            self.sync_logs.clear();
            self.feixun_orb.active_character_id = None;
            return;
        }

        let stored_roster = archive
            .list_character_roster(&self.active_uid)
            .unwrap_or_default();
        let mut next_roster = Vec::with_capacity(stored_roster.len());

        for sp in stored_roster {
            let Some(ch) = self.db.find_character(&sp.character_id) else {
                continue;
            };
            let equipped = archive
                .list_equipped_echoes(&self.active_uid, &sp.character_id)
                .unwrap_or_default();
            let mut slots = Vec::new();
            let mut total_score = 0.0;
            let mut total_cr = 5.0;
            let mut total_cd = 150.0;
            let mut total_er = 100.0;

            let parsed_weapon_level: u8 = sp
                .weapon_level
                .as_deref()
                .and_then(|s| {
                    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                    digits.parse::<u8>().ok()
                })
                .unwrap_or(0);
            let use_dynamic_for_roster = self.use_dynamic_weights
                && weapon_qualifies_for_dynamic(
                    &self.db,
                    sp.weapon_name.as_deref(),
                    parsed_weapon_level,
                );

            for (idx, e) in equipped.iter().enumerate() {
                if let Some(ms) = &e.main_stat {
                    match ms.key.as_str() {
                        "crit_rate" => total_cr += ms.value,
                        "crit_dmg" => total_cd += ms.value,
                        "energy_regen" => total_er += ms.value,
                        _ => {}
                    }
                }
                for sub in &e.substats {
                    match sub.key.as_str() {
                        "crit_rate" => total_cr += sub.snapped_value,
                        "crit_dmg" => total_cd += sub.snapped_value,
                        "energy_regen" => total_er += sub.snapped_value,
                        _ => {}
                    }
                }

                let main_text = e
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
                let det = DetectionResponse {
                    ok: true,
                    engine: e.source.clone(),
                    pipeline_used: e.source.clone(),
                    image_width: 0,
                    image_height: 0,
                    aspect_ratio: 0.0,
                    screen_type: ScreenType::EchoDetail,
                    uid: Some(self.active_uid.clone()),
                    echo_name: Some(e.echo_name.clone()),
                    cost: Some(e.cost),
                    level: Some(e.level),
                    main_stat: e.main_stat.clone(),
                    fixed_secondary: None,
                    substats: e.substats.clone(),
                    sonata_set: e.sonata_set.clone(),
                    character_id: Some(ch.id.clone()),
                    character_name: Some(ch.name.clone()),
                    character_source: Some(e.source.clone()),
                    character_profile: None,
                    weapon_info: None,
                    resonance_chain: None,
                    anchors: LayoutAnchors::default(),
                    boxes: vec![],
                    correction_logs: vec![],
                    timing: TimingBreakdown {
                        decode_ms: 0,
                        det_ms: 0,
                        rec_ms: 0,
                        layout_parse_ms: 0,
                        total_ms: 0,
                    },
                };
                let sc_report = evaluate_echo(
                    &self.db,
                    &det,
                    &ScoreRequest {
                        character_override: Some(&ch.id),
                        sequence: sp.sequence,
                        weapon_override: if use_dynamic_for_roster {
                            sp.weapon_name.as_deref()
                        } else {
                            None
                        },
                        use_dynamic_weights: use_dynamic_for_roster,
                    },
                )
                .ok();
                let (sc, gr, sub_tuples) = if let Some(rep) = sc_report {
                    let st = rep
                        .substat_details
                        .iter()
                        .map(|d| {
                            let val_s = if d.is_percent {
                                format!("{:.1}%", d.snapped_value)
                            } else {
                                format!("{}", d.snapped_value.round() as i64)
                            };
                            (
                                d.label.clone(),
                                val_s,
                                d.tier_index,
                                d.total_tiers,
                                d.contribution_pct,
                            )
                        })
                        .collect();
                    (rep.final_score, rep.grade, st)
                } else {
                    (0.0, "C".into(), Vec::new())
                };
                total_score += sc;
                slots.push(EchoSlotPreview {
                    slot_index: e.slot_index.unwrap_or((idx + 1) as u8),
                    echo_name: e.echo_name.clone(),
                    cost: e.cost,
                    sonata_set: e.sonata_set.clone().unwrap_or_default(),
                    main_stat_text: main_text,
                    score: sc,
                    grade: gr,
                    substats: sub_tuples,
                });
            }

            let avg = if slots.is_empty() {
                0.0
            } else {
                total_score / slots.len() as f64
            };
            next_roster.push(RosterCharacterCard {
                character_id: ch.id.clone(),
                name: ch.name.clone(),
                element: ch.element.clone(),
                sequence: sp.sequence,
                weapon_name: sp.weapon_name.unwrap_or_else(|| "未装备武器".into()),
                weapon_level: parsed_weapon_level,
                weapon_rank: sp.weapon_rank,
                total_score: (total_score * 10.0).round() / 10.0,
                avg_grade: if avg >= 82.0 {
                    "SSS".into()
                } else if avg >= 75.0 {
                    "SS".into()
                } else if avg >= 68.0 {
                    "S".into()
                } else if avg >= 55.0 {
                    "A".into()
                } else {
                    "B".into()
                },
                effective_rolls: slots.iter().map(|s| s.substats.len()).sum(),
                crit_rate_pct: total_cr,
                crit_dmg_pct: total_cd,
                er_pct: total_er,
                target_er_pct: ch.target_er,
                combat_panel: None,
                self_buff_tags: Vec::new(),
                slots,
            });
        }
        self.roster = next_roster;
        self.selected_roster_idx = self
            .selected_roster_idx
            .min(self.roster.len().saturating_sub(1));
        if !self.active_uid.trim().is_empty() {
            if let Ok(Some(preferred)) =
                archive.get_meta(&training_character_meta_key(&self.active_uid))
            {
                if let Some(pos) = self
                    .roster
                    .iter()
                    .position(|character| character.character_id == preferred)
                {
                    self.selected_roster_idx = pos;
                }
            }
        }
        self.feixun_orb.active_character_id = self
            .roster
            .get(self.selected_roster_idx)
            .map(|r| r.character_id.clone());

        // Populate backpack echoes from SQLite
        let all_echoes = archive
            .list_all_echoes(&self.active_uid)
            .unwrap_or_default();
        self.backpack_echoes = all_echoes
            .into_iter()
            .map(|e| {
                let main_text = e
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
                let subs = e
                    .substats
                    .iter()
                    .map(|sub| {
                        let vs = if sub.is_percent {
                            format!("{:.1}%", sub.snapped_value)
                        } else {
                            format!("{}", sub.snapped_value.round() as i64)
                        };
                        (
                            sub.label.clone(),
                            vs,
                            sub.tier_index,
                            sub.total_tiers,
                            0.0,
                            infer_substat_weight(&sub.label),
                        )
                    })
                    .collect();
                BackpackEchoItem {
                    echo_name: e.echo_name,
                    cost: e.cost,
                    level: e.level,
                    sonata_set: e.sonata_set.unwrap_or_default(),
                    main_stat_text: main_text,
                    score: 0.0,
                    grade: "—".into(),
                    equipped_by: e.equipped_character_id,
                    substats: subs,
                }
            })
            .collect();

        // Populate sync logs from SQLite
        let events = archive
            .list_recent_sync_events(&self.active_uid, 40)
            .unwrap_or_default();
        self.sync_logs = events
            .into_iter()
            .map(|ev| SyncLogItem {
                timestamp: ev.created_at.to_string(),
                page_type: ev.event_type,
                character_name: ev
                    .character_id
                    .unwrap_or_else(|| self.active_player_name.clone()),
                summary: ev.summary,
                status: "已入库".into(),
                fingerprint: None,
            })
            .collect();

        self.recompute_roster_panels();
    }

    pub fn refresh_single_character_from_kuro(&mut self, char_id: &str) {
        let Ok(Some(creds)) = load_credentials(&PathBuf::from(DEFAULT_CRED_PATH)) else {
            let message = "未保存库街区凭证，需要重新授权。".to_string();
            self.record_sync_error(SyncErrorKind::AuthExpired, message.clone());
            self.status_banner = message;
            return;
        };
        let Ok(archive) = LocalArchive::open(&PathBuf::from("data/local_archive.sqlite")) else {
            let message = "打开本地档案失败，无法刷新单角色。".to_string();
            self.record_sync_error(SyncErrorKind::Interrupted, message.clone());
            self.status_banner = message;
            return;
        };
        let client = KuroBbsClient::new(creds);
        match client.sync_single_character(&self.db, &archive, char_id, false) {
            Ok(rep) => {
                self.reload_roster_from_archive();
                self.feixun_orb.trigger_burst();
                self.clear_sync_error();
                self.status_banner = format!(
                    "已单角色刷新 {}：同步 {} 件声骸",
                    char_id, rep.echoes_synced
                );
            }
            Err(e) => {
                let message = format!("单角色刷新失败: {}", e);
                let kind = classify_sync_error(&message);
                self.record_sync_error(kind, message.clone());
                self.status_banner = message;
            }
        }
    }

    /// Re-evaluates the active live detection against the new training character.
    pub fn rescore_current_detection(&mut self) {
        let Some(det) = self.current_detection.clone() else {
            return;
        };
        let target_char_id = self
            .feixun_orb
            .active_character_id
            .clone()
            .or_else(|| {
                det.character_name
                    .as_deref()
                    .and_then(|name| self.db.find_character(name))
                    .map(|character| character.id.clone())
            })
            .or_else(|| {
                self.cross_matches
                    .first()
                    .map(|matched| matched.character_id.clone())
            });
        let (sequence, weapon_name, weapon_level) = target_char_id
            .as_deref()
            .and_then(|cid| self.roster.iter().find(|entry| entry.character_id == cid))
            .map(|entry| {
                (
                    entry.sequence,
                    Some(entry.weapon_name.clone()),
                    entry.weapon_level,
                )
            })
            .unwrap_or((0, None, 0));
        let use_dynamic = self.use_dynamic_weights
            && weapon_qualifies_for_dynamic(&self.db, weapon_name.as_deref(), weapon_level);
        self.current_score = evaluate_echo(
            &self.db,
            &det,
            &ScoreRequest {
                character_override: target_char_id.as_deref(),
                sequence,
                weapon_override: if use_dynamic {
                    weapon_name.as_deref()
                } else {
                    None
                },
                use_dynamic_weights: use_dynamic,
            },
        )
        .ok();
    }
}

pub fn infer_substat_weight(label: &str) -> f64 {
    if label.contains("暴击") || label.contains("暴伤") {
        1.0
    } else if label.contains("攻击%") {
        0.70
    } else if label.contains("共鸣解放") {
        0.60
    } else if label.contains("共鸣效率") {
        0.40
    } else if label.contains("普攻")
        || label.contains("重击")
        || label.contains("共鸣技能")
        || label.contains("小攻击")
    {
        0.25
    } else {
        0.0
    }
}
