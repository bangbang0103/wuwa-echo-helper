use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct BBox {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl BBox {
    pub fn width(&self) -> f32 {
        (self.x1 - self.x0).max(0.0)
    }

    pub fn height(&self) -> f32 {
        (self.y1 - self.y0).max(0.0)
    }

    pub fn cx(&self) -> f32 {
        0.5 * (self.x0 + self.x1)
    }

    pub fn cy(&self) -> f32 {
        0.5 * (self.y0 + self.y1)
    }

    pub fn union(&self, other: &BBox) -> BBox {
        BBox {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextRole {
    EchoName,
    CostBadge,
    MainStat,
    FixedSecondary,
    Substat,
    SonataSet,
    CharacterName,
    AnchorSkill,
    AnchorSonata,
    SkillIgnored,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedTextBox {
    pub id: usize,
    pub bbox: BBox,
    pub text: String,
    pub det_score: f32,
    pub rec_score: f32,
    pub role: TextRole,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScreenType {
    EchoDetail,
    BackpackEcho,
    EchoEnhance,
    CharacterProfile,
    EchoOverview,
    WeaponPage,
    ResonanceChainPage,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponPageInfo {
    pub weapon_id: Option<String>,
    pub weapon_name: String,
    pub level_text: Option<String>,
    pub refinement_rank: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResonanceChainInfo {
    pub activated_nodes: u8,
    pub node_gold_scores: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedSubstat {
    pub key: String,
    pub label: String,
    pub raw_value: f64,
    pub snapped_value: f64,
    pub is_percent: bool,
    pub tier_index: usize,
    pub total_tiers: usize,
    pub was_corrected: bool,
    pub correction_note: Option<String>,
    pub raw_text: String,
    pub bbox: BBox,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedMainStat {
    pub key: String,
    pub label: String,
    pub value: f64,
    pub is_percent: bool,
    pub raw_text: String,
    pub bbox: BBox,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterProfileInfo {
    pub character_id: Option<String>,
    pub character_name: String,
    pub element: Option<String>,
    pub level_text: Option<String>,
    pub summary_stats: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LayoutAnchors {
    pub card_bbox: Option<BBox>,
    pub cost_bbox: Option<BBox>,
    pub skill_fence_bbox: Option<BBox>,
    pub sonata_fence_bbox: Option<BBox>,
    pub character_bbox: Option<BBox>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimingBreakdown {
    pub decode_ms: u64,
    pub det_ms: u64,
    pub rec_ms: u64,
    pub layout_parse_ms: u64,
    pub total_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectionResponse {
    pub ok: bool,
    pub engine: String,
    pub pipeline_used: String,
    pub image_width: u32,
    pub image_height: u32,
    pub aspect_ratio: f32,
    pub screen_type: ScreenType,
    #[serde(default)]
    pub uid: Option<String>,
    pub echo_name: Option<String>,
    pub cost: Option<u8>,
    pub level: Option<u8>,
    pub main_stat: Option<DetectedMainStat>,
    pub fixed_secondary: Option<String>,
    pub substats: Vec<DetectedSubstat>,
    pub sonata_set: Option<String>,
    pub character_id: Option<String>,
    pub character_name: Option<String>,
    pub character_source: Option<String>,
    pub character_profile: Option<CharacterProfileInfo>,
    #[serde(default)]
    pub weapon_info: Option<WeaponPageInfo>,
    #[serde(default)]
    pub resonance_chain: Option<ResonanceChainInfo>,
    pub anchors: LayoutAnchors,
    pub boxes: Vec<DetectedTextBox>,
    pub correction_logs: Vec<String>,
    pub timing: TimingBreakdown,
}

// ============================================================
// Scoring & Database Output Types
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvidedBuff {
    pub source: String,
    #[serde(default)]
    pub min_sequence: u8,
    pub target: String,
    pub stat: String,
    pub value_pct: Option<f64>,
    pub description: String,
    #[serde(default)]
    pub condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubstatScoreDetail {
    pub key: String,
    pub label: String,
    pub snapped_value: f64,
    pub is_percent: bool,
    pub tier_index: usize,
    pub total_tiers: usize,
    pub tier_grade: String,
    pub weight: f64,
    pub max_value: f64,
    pub weighted_score: f64,
    pub max_possible_score: f64,
    pub contribution_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnmaxedAdvice {
    pub unlocked_substats: usize,
    pub remaining_rolls: usize,
    pub current_crit_count: usize,
    pub prob_double_crit: f64,
    pub prob_at_least_one_crit: f64,
    pub verdict: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreReport {
    pub character_id: String,
    pub character_name: String,
    pub element: String,
    pub sequence: u8,
    pub main_stat_valid: bool,
    pub main_stat_note: String,
    pub sonata_recommended: Option<bool>,
    pub raw_score: f64,
    pub final_score: f64,
    pub grade: String,
    pub effective_weights: BTreeMap<String, f64>,
    pub substat_details: Vec<SubstatScoreDetail>,
    pub unmaxed_advice: Option<UnmaxedAdvice>,
    pub active_buffs: Vec<ProvidedBuff>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterMatchRecommendation {
    pub character_id: String,
    pub character_name: String,
    pub element: String,
    pub score: f64,
    pub grade: String,
    pub main_stat_valid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplacementComparison {
    pub slot_index: u8,
    pub old_score: f64,
    pub new_score: f64,
    pub score_delta: f64,
    pub expected_dmg_delta_pct: f64,
    pub total_crit_rate_pct: f64,
    pub crit_overflow_warning: bool,
    pub total_er_pct: f64,
    pub er_satisfied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullAnalysisResponse {
    pub detection: DetectionResponse,
    pub score: Option<ScoreReport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cross_character_matches: Vec<CharacterMatchRecommendation>,
}
