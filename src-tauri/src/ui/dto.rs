//! Serializable DTOs for Tauri IPC commands and events.

use serde::Serialize;

use crate::scorer::CharacterCombatPanel;
use crate::ui::state::{BuffScope, FeixunOrbState, SyncErrorInfo, SyncLogItem};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummaryDto {
    pub uid: String,
    pub player_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncErrorDto {
    pub kind: String,
    pub message: String,
    pub at: String,
}

impl From<&SyncErrorInfo> for SyncErrorDto {
    fn from(info: &SyncErrorInfo) -> Self {
        Self {
            kind: info.kind.as_str().to_string(),
            message: info.message.clone(),
            at: info.at.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellSnapshotDto {
    pub active_uid: String,
    pub active_player_name: String,
    pub user_avatar_url: Option<String>,
    pub accounts: Vec<AccountSummaryDto>,
    pub needs_onboarding: bool,
    pub kuro_has_token: bool,
    pub kuro_last_sync_at: Option<String>,
    pub kuro_sync_progress: Option<String>,
    pub status_banner: String,
    pub roster_count: usize,
    pub backpack_count: usize,
    pub team_count: usize,
    pub sync_count: usize,
    pub orb: OrbStateDto,
    pub kuro_extract_snippet: String,
    pub sync_error: Option<SyncErrorDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubstatDto {
    pub label: String,
    pub value: String,
    pub tier: usize,
    pub total: usize,
    pub contrib: String,
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EchoSlotDto {
    pub slot_index: u8,
    pub echo_name: String,
    pub echo_icon_url: Option<String>,
    pub cost: u8,
    pub sonata_set: String,
    pub main_stat_text: String,
    pub score: f64,
    pub grade: String,
    pub substats: Vec<SubstatDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterCharacterDto {
    pub character_id: String,
    pub name: String,
    pub element: String,
    pub element_icon_url: Option<String>,
    pub avatar_url: Option<String>,
    pub portrait_url: Option<String>,
    pub sequence: u8,
    pub weapon_name: String,
    pub weapon_icon_url: Option<String>,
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
    pub slots: Vec<EchoSlotDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackpackEchoDto {
    pub index: usize,
    pub echo_name: String,
    pub echo_icon_url: Option<String>,
    pub cost: u8,
    pub level: u8,
    pub sonata_set: String,
    pub main_stat_text: String,
    pub score: f64,
    pub grade: String,
    pub equipped_by: Option<String>,
    pub equipped_name: Option<String>,
    pub equipped_avatar_url: Option<String>,
    pub substats: Vec<SubstatDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamBuffDto {
    pub id: String,
    pub source_char_id: String,
    pub source_tag: String,
    pub label: String,
    pub stat_key: String,
    pub value_pct: f64,
    pub scope: BuffScope,
    pub target_members: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberDto {
    pub character_id: String,
    pub name: String,
    pub element: String,
    pub element_icon_url: Option<String>,
    pub avatar_url: Option<String>,
    pub sequence: u8,
    pub weapon_name: String,
    pub weapon_rank: u8,
    pub panel: Option<CharacterCombatPanel>,
    pub echoes: Vec<EchoSlotDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamPresetDto {
    pub index: usize,
    pub id: String,
    pub name: String,
    pub is_template: bool,
    pub team_combat_power: f64,
    pub grade: String,
    pub members: Vec<TeamMemberDto>,
    pub team_buffs: Vec<TeamBuffDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLogsDto {
    pub kuro_has_token: bool,
    pub kuro_last_sync_at: Option<String>,
    pub kuro_sync_progress: Option<String>,
    pub is_syncing: bool,
    pub logs: Vec<SyncLogItem>,
    pub orb: OrbStateDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HudMatchDto {
    pub character_id: String,
    pub character_name: String,
    pub avatar_url: Option<String>,
    pub score: String,
    pub grade: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HudStateDto {
    pub has_detection: bool,
    pub echo_name: String,
    pub echo_icon_url: Option<String>,
    pub sonata_set: Option<String>,
    pub sonata_icon_url: Option<String>,
    pub cost_lv: String,
    pub character_name: String,
    pub element: String,
    pub element_icon_url: Option<String>,
    pub sequence: u8,
    pub main_stat_text: String,
    pub main_stat_valid: bool,
    pub advice: Option<String>,
    pub score_text: String,
    pub grade: String,
    pub has_score: bool,
    pub substats: Vec<SubstatDto>,
    pub matches: Vec<HudMatchDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrbStateDto {
    pub burst_seq: u64,
    pub is_syncing: bool,
    pub active_character_id: Option<String>,
    pub avatar_url: Option<String>,
    pub overlays_visible: bool,
}

impl OrbStateDto {
    pub fn from_orb(
        orb: &FeixunOrbState,
        avatar_url: Option<String>,
        overlays_visible: bool,
    ) -> Self {
        Self {
            burst_seq: orb.burst_seq,
            is_syncing: orb.is_syncing,
            active_character_id: orb.active_character_id.clone(),
            avatar_url,
            overlays_visible,
        }
    }
}
