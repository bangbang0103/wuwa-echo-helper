use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::types::ProvidedBuff;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubstatTierDef {
    pub key: String,
    pub label: String,
    pub is_percent: bool,
    pub tiers: Vec<f64>,
    #[serde(default)]
    pub tier_probs: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MainStatOption {
    pub key: String,
    pub label: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostMainStatTable {
    pub fixed_secondary: MainStatOption,
    pub primary_options: Vec<MainStatOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubstatTiersFile {
    pub version: String,
    pub substats: Vec<SubstatTierDef>,
    pub main_stats_lv25: HashMap<String, CostMainStatTable>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequenceEntry {
    pub level: u8,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub weight_overrides: BTreeMap<String, f64>,
    #[serde(default)]
    pub provided_buffs: Vec<ProvidedBuff>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillSegment {
    pub damage_type: String,
    pub scaling_stat: String,
    pub hit_count: usize,
    pub total_lv10_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionRule {
    pub from_stat: String,
    pub to_stat: String,
    pub threshold: f64,
    pub cap: f64,
    pub ratio_per_pct: f64,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterEntry {
    pub id: String,
    pub game_id: u64,
    pub name: String,
    pub rarity: u8,
    pub element: String,
    pub weapon_type: String,
    #[serde(default)]
    pub combat_styles: Vec<String>,
    pub scaling_stat: String,
    #[serde(default)]
    pub primary_damage_types: Vec<String>,
    #[serde(default)]
    pub damage_type_ratio: BTreeMap<String, f64>,
    #[serde(default)]
    pub skill_segments: Vec<SkillSegment>,
    #[serde(default = "default_target_er")]
    pub target_er: f64,
    #[serde(default)]
    pub conversion_rules: Vec<ConversionRule>,
    #[serde(default)]
    pub base_stats_lv90: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub recommended_sonata_sets: Vec<String>,
    #[serde(default)]
    pub recommended_main_stats: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub default_weights: BTreeMap<String, f64>,
    #[serde(default)]
    pub sequence_weight_overrides: HashMap<String, BTreeMap<String, f64>>,
    #[serde(default)]
    pub outro_desc: String,
    #[serde(default)]
    pub provided_buffs: Vec<ProvidedBuff>,
    #[serde(default)]
    pub sequences: Vec<SequenceEntry>,
}

fn default_target_er() -> f64 {
    120.0
}

#[derive(Debug, Clone, Deserialize)]
struct CharactersFile {
    characters: Vec<CharacterEntry>,
}

/// 可选的单角色精细配置覆写文件（`data/character_builds/<id>.json`）
#[derive(Debug, Clone, Deserialize)]
pub struct CharacterBuildOverride {
    pub id: String,
    #[serde(default)]
    pub recommended_sonata_sets: Option<Vec<String>>,
    #[serde(default)]
    pub recommended_main_stats: Option<HashMap<String, Vec<String>>>,
    #[serde(default)]
    pub default_weights: Option<BTreeMap<String, f64>>,
    #[serde(default)]
    pub sequence_weight_overrides: Option<HashMap<String, BTreeMap<String, f64>>>,
    #[serde(default)]
    pub provided_buffs: Option<Vec<ProvidedBuff>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeaponEntry {
    pub id: String,
    pub name: String,
    pub rarity: u8,
    pub weapon_type: String,
    pub base_atk_lv90: Option<f64>,
    pub sub_stat_label: Option<String>,
    pub sub_stat_value: Option<String>,
    #[serde(default)]
    pub passive_name: String,
    #[serde(default)]
    pub passive_desc: String,
    #[serde(default)]
    pub provided_buffs: Vec<ProvidedBuff>,
}

#[derive(Debug, Clone, Deserialize)]
struct WeaponsFile {
    weapons: Vec<WeaponEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EchoEntry {
    pub id: u64,
    pub name: String,
    pub cost: u8,
    #[serde(default)]
    pub intensity: String,
    #[serde(default)]
    pub element: String,
    #[serde(default)]
    pub sonata_sets: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct EchoesFile {
    echoes: Vec<EchoEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SonataEffect {
    pub pieces: u8,
    pub effect: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SonataSetEntry {
    pub name: String,
    #[serde(default)]
    pub effects: Vec<SonataEffect>,
}

#[derive(Debug, Clone, Deserialize)]
struct SonataSetsFile {
    sonata_sets: Vec<SonataSetEntry>,
}

#[derive(Debug, Clone)]
pub struct GameDatabase {
    pub substat_tiers: Vec<SubstatTierDef>,
    pub main_stats_lv25: HashMap<String, CostMainStatTable>,
    pub characters: Vec<CharacterEntry>,
    pub weapons: Vec<WeaponEntry>,
    pub echoes: Vec<EchoEntry>,
    pub sonata_sets: Vec<SonataSetEntry>,
}

impl GameDatabase {
    pub fn load_from_dir(data_dir: &Path) -> Result<Self> {
        let tiers_path = data_dir.join("substat_tiers.json");
        let tiers_file: SubstatTiersFile = serde_json::from_str(
            &fs::read_to_string(&tiers_path)
                .with_context(|| format!("failed to read {}", tiers_path.display()))?,
        )
        .with_context(|| format!("failed to parse {}", tiers_path.display()))?;

        let chars_path = data_dir.join("characters.json");
        let mut chars_file: CharactersFile = serde_json::from_str(
            &fs::read_to_string(&chars_path)
                .with_context(|| format!("failed to read {}", chars_path.display()))?,
        )
        .with_context(|| format!("failed to parse {}", chars_path.display()))?;

        // Apply optional per-character curated overrides from data/character_builds/*.json
        let builds_dir = data_dir.join("character_builds");
        if builds_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&builds_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()) != Some("json") {
                        continue;
                    }
                    if let Ok(raw) = fs::read_to_string(&p) {
                        if let Ok(ov) = serde_json::from_str::<CharacterBuildOverride>(&raw) {
                            if let Some(ch) = chars_file
                                .characters
                                .iter_mut()
                                .find(|c| c.id.eq_ignore_ascii_case(&ov.id) || c.name == ov.id)
                            {
                                if let Some(sets) = ov.recommended_sonata_sets {
                                    ch.recommended_sonata_sets = sets;
                                }
                                if let Some(mains) = ov.recommended_main_stats {
                                    ch.recommended_main_stats = mains;
                                }
                                if let Some(weights) = ov.default_weights {
                                    ch.default_weights = weights;
                                }
                                if let Some(seq_ov) = ov.sequence_weight_overrides {
                                    ch.sequence_weight_overrides = seq_ov;
                                }
                                if let Some(buffs) = ov.provided_buffs {
                                    ch.provided_buffs = buffs;
                                }
                            }
                        }
                    }
                }
            }
        }

        let weapons_path = data_dir.join("weapons.json");
        let weapons_file: WeaponsFile = serde_json::from_str(
            &fs::read_to_string(&weapons_path)
                .with_context(|| format!("failed to read {}", weapons_path.display()))?,
        )
        .with_context(|| format!("failed to parse {}", weapons_path.display()))?;

        let echoes_path = data_dir.join("echoes.json");
        let echoes_file: EchoesFile = serde_json::from_str(
            &fs::read_to_string(&echoes_path)
                .with_context(|| format!("failed to read {}", echoes_path.display()))?,
        )
        .with_context(|| format!("failed to parse {}", echoes_path.display()))?;

        let sonata_path = data_dir.join("sonata_sets.json");
        let sonata_file: SonataSetsFile = serde_json::from_str(
            &fs::read_to_string(&sonata_path)
                .with_context(|| format!("failed to read {}", sonata_path.display()))?,
        )
        .with_context(|| format!("failed to parse {}", sonata_path.display()))?;

        Ok(Self {
            substat_tiers: tiers_file.substats,
            main_stats_lv25: tiers_file.main_stats_lv25,
            characters: chars_file.characters,
            weapons: weapons_file.weapons,
            echoes: echoes_file.echoes,
            sonata_sets: sonata_file.sonata_sets,
        })
    }

    pub fn find_substat_def(&self, key: &str) -> Option<&SubstatTierDef> {
        self.substat_tiers.iter().find(|s| s.key == key)
    }

    pub fn find_character(&self, query: &str) -> Option<&CharacterEntry> {
        let q = query.trim();
        if q.is_empty() {
            return None;
        }
        self.characters.iter().find(|c| {
            c.id.eq_ignore_ascii_case(q)
                || c.name == q
                || c.game_id.to_string() == q
        })
    }

    pub fn find_weapon(&self, query: &str) -> Option<&WeaponEntry> {
        let q = query.trim();
        self.weapons
            .iter()
            .find(|w| w.id == q || w.name == q)
    }

    /// 计算角色在指定共鸣链（0..=6 命）下的生效词条权重表
    pub fn effective_weights(&self, ch: &CharacterEntry, sequence: u8) -> BTreeMap<String, f64> {
        let mut weights = ch.default_weights.clone();
        let capped_seq = sequence.min(6);
        for lvl in 1..=capped_seq {
            // 1) 从 sequences[] 中的 weight_overrides 叠加
            if let Some(seq_entry) = ch.sequences.iter().find(|s| s.level == lvl) {
                for (k, &v) in &seq_entry.weight_overrides {
                    weights.insert(k.clone(), v);
                }
            }
            // 2) 从 character_builds 覆写的 sequence_weight_overrides 叠加
            if let Some(ov_map) = ch.sequence_weight_overrides.get(&lvl.to_string()) {
                for (k, &v) in ov_map {
                    weights.insert(k.clone(), v);
                }
            }
        }
        weights
    }

    /// 汇总角色在指定共鸣链（0..=6 命）下可提供的全部加成词条
    pub fn active_provided_buffs(&self, ch: &CharacterEntry, sequence: u8) -> Vec<ProvidedBuff> {
        let capped_seq = sequence.min(6);
        ch.provided_buffs
            .iter()
            .filter(|b| {
                if b.min_sequence > capped_seq {
                    return false;
                }
                if let Some(rest) = b.source.strip_prefix("sequence_") {
                    if let Ok(req) = rest.parse::<u8>() {
                        return req <= capped_seq;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }
}

pub fn main_stat_label(key: &str) -> &'static str {
    match key {
        "crit_rate" => "暴击率",
        "crit_dmg" => "暴击伤害",
        "healing_bonus" => "治疗效果加成",
        "atk_pct" => "攻击%",
        "hp_pct" => "生命%",
        "def_pct" => "防御%",
        "energy_regen" => "共鸣效率",
        "glacio_dmg" => "冷凝伤害加成",
        "fusion_dmg" => "热熔伤害加成",
        "electro_dmg" => "导电伤害加成",
        "aero_dmg" => "气动伤害加成",
        "spectro_dmg" => "衍射伤害加成",
        "havoc_dmg" => "湮灭伤害加成",
        _ => "攻击%",
    }
}
