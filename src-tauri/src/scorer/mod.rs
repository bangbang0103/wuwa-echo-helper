pub mod compare;
pub mod evaluator;

pub use compare::{
    compare_echo_replacement, recommend_characters_for_echo,
    recommend_characters_for_echo_with_roster,
};
pub use evaluator::{evaluate_echo, ScoreRequest};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::db::{CharacterEntry, GameDatabase, WeaponEntry};
use crate::types::ProvidedBuff;

/// Returns `true` when a character's equipped weapon is built enough (`>= 4★` and `>= Lv.70`,
/// or `weapon_level == 0` when level is unknown) to drive dynamic marginal weights.
/// Unarmed, <4★ placeholder, or <Lv.70 weapons fall back to static character weights.
pub fn weapon_qualifies_for_dynamic(
    db: &GameDatabase,
    weapon_name: Option<&str>,
    weapon_level: u8,
) -> bool {
    let Some(wname) = weapon_name.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let Some(weapon) = db.find_weapon(wname) else {
        return false;
    };
    if weapon.rarity < 4 {
        return false;
    }
    weapon_level == 0 || weapon_level >= 70
}

/// Checks whether a weapon passive buff applies to the wielder's own combat panel:
/// 1. `target` must include the wielder (`self` or `team`; skips `teammates_only` / `next_character`).
/// 2. `condition` must be satisfiable by the character's kit (status effects, healing, shields, damage types).
pub fn weapon_buff_applies_to_character(ch: &CharacterEntry, wb: &ProvidedBuff) -> bool {
    if wb.target != "self" && wb.target != "team" {
        return false;
    }
    let cond = wb.condition.as_deref().unwrap_or("always");
    match cond {
        ""
        | "always"
        | "intro"
        | "outro"
        | "resonance_skill"
        | "resonance_liberation"
        | "echo_skill" => true,
        "basic_atk" => {
            ch.damage_type_ratio.get("basic").copied().unwrap_or(0.0) >= 0.15
                || ch.primary_damage_types.iter().any(|t| t == "basic")
        }
        "heavy_atk" => {
            ch.damage_type_ratio.get("heavy").copied().unwrap_or(0.0) >= 0.15
                || ch.primary_damage_types.iter().any(|t| t == "heavy")
        }
        "heal" => {
            ch.combat_styles.iter().any(|s| s.contains("治疗")) || ch.outro_desc.contains("治疗")
        }
        "shield" => ch.combat_styles.iter().any(|s| s.contains("护盾")) || ch.scaling_stat == "def",
        "coordinated_attack" => ch.combat_styles.iter().any(|s| s.contains("协同")),
        "glacio_chafe" => character_mentions_keyword(ch, "霜渐"),
        "spectro_frazzle" => character_mentions_keyword(ch, "光噪"),
        "aero_erosion" => character_mentions_keyword(ch, "风蚀"),
        "havoc_bane" => {
            character_mentions_keyword(ch, "虚湮") || character_mentions_keyword(ch, "湮灭效应")
        }
        "fusion_burst" => character_mentions_keyword(ch, "聚爆"),
        "electro_flare" => character_mentions_keyword(ch, "电磁"),
        _ => true,
    }
}

fn character_mentions_keyword(ch: &CharacterEntry, kw: &str) -> bool {
    ch.combat_styles.iter().any(|s| s.contains(kw))
        || ch.outro_desc.contains(kw)
        || ch.sequences.iter().any(|sq| sq.description.contains(kw))
}

/// Self-only static weight context (no teammate buffs).
/// Considers ONLY: character base stats + self buffs + sequence + weapon base & passive + sonata + conversion rules.
#[derive(Debug, Clone, Default)]
pub struct DynamicWeightContext<'a> {
    pub sequence: u8,
    pub weapon: Option<&'a WeaponEntry>,
    pub sonata_atk_pct: f64,
    pub sonata_dmg_bonus_pct: f64,
    pub sonata_er_pct: f64,
}

/// Computed real combat stats + skill-segment combat power for a character.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterCombatPanel {
    pub character_id: String,
    pub element: String,
    pub hp: f64,
    pub atk: f64,
    pub def: f64,
    pub crit_rate_pct: f64,
    pub crit_dmg_pct: f64,
    pub er_pct: f64,
    pub element_dmg_bonus_pct: f64,
    pub basic_dmg_bonus_pct: f64,
    pub heavy_dmg_bonus_pct: f64,
    pub skill_dmg_bonus_pct: f64,
    pub liberation_dmg_bonus_pct: f64,
    pub conversion_notes: Vec<String>,
    /// Combat power computed from real stats × Lv.10 skill segment multipliers × damage types.
    pub combat_power: f64,
}

/// Additive echo + team buff input applied to a character when computing real combat stats & power.
#[derive(Debug, Clone, Default)]
pub struct AppliedTeamBuffs {
    pub atk_pct: f64,
    pub atk_flat: f64,
    pub hp_pct: f64,
    pub hp_flat: f64,
    pub def_pct: f64,
    pub def_flat: f64,
    pub crit_rate_pct: f64,
    pub crit_dmg_pct: f64,
    pub dmg_bonus_pct: f64,
    pub basic_dmg_pct: f64,
    pub heavy_dmg_pct: f64,
    pub skill_dmg_pct: f64,
    pub liberation_dmg_pct: f64,
    pub er_pct: f64,
    pub deepen_pct: f64,
}

#[derive(Debug, Clone, Copy)]
struct BasePanel {
    base_atk: f64,
    atk_pct: f64,
    atk_flat: f64,
    base_hp: f64,
    hp_pct: f64,
    hp_flat: f64,
    base_def: f64,
    def_pct: f64,
    def_flat: f64,
    crit_rate: f64,
    crit_dmg: f64,
    dmg_bonus_base: f64,
    er_pct: f64,
    basic_bonus: f64,
    heavy_bonus: f64,
    skill_bonus: f64,
    lib_bonus: f64,
    deepen_pct: f64,
}

fn parse_stat_num(val: Option<&serde_json::Value>, default: f64) -> f64 {
    match val {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(default),
        Some(serde_json::Value::String(s)) => s
            .trim()
            .trim_end_matches('%')
            .parse::<f64>()
            .unwrap_or(default),
        _ => default,
    }
}

fn build_self_base_panel(ch: &CharacterEntry, ctx: &DynamicWeightContext<'_>) -> BasePanel {
    let char_atk = parse_stat_num(ch.base_stats_lv90.get("攻击"), 420.0);
    let char_hp = parse_stat_num(ch.base_stats_lv90.get("生命"), 11000.0);
    let char_def = parse_stat_num(ch.base_stats_lv90.get("防御"), 1150.0);

    let weapon_atk = ctx.weapon.and_then(|w| w.base_atk_lv90).unwrap_or(500.0);
    let mut panel = BasePanel {
        base_atk: char_atk + weapon_atk,
        atk_pct: 36.0 + ctx.sonata_atk_pct,
        atk_flat: 350.0,
        base_hp: char_hp,
        hp_pct: 0.0,
        hp_flat: 4560.0,
        base_def: char_def,
        def_pct: 0.0,
        def_flat: 0.0,
        crit_rate: 5.0 + 22.0,
        crit_dmg: 150.0,
        dmg_bonus_base: 60.0 + 10.0 + ctx.sonata_dmg_bonus_pct,
        er_pct: 100.0 + ctx.sonata_er_pct,
        basic_bonus: 0.0,
        heavy_bonus: 0.0,
        skill_bonus: 0.0,
        lib_bonus: 0.0,
        deepen_pct: 0.0,
    };

    if ch.scaling_stat == "hp" {
        panel.atk_pct = ctx.sonata_atk_pct;
        panel.hp_pct = 45.6;
    } else if ch.scaling_stat == "def" {
        panel.atk_pct = ctx.sonata_atk_pct;
        panel.def_pct = 36.0;
    }

    // Weapon substat + weapon passive self buffs
    if let Some(w) = ctx.weapon {
        if let (Some(lbl), Some(val_str)) = (&w.sub_stat_label, &w.sub_stat_value) {
            let v = val_str
                .trim()
                .trim_end_matches('%')
                .parse::<f64>()
                .unwrap_or(0.0);
            if lbl.contains("暴击伤害") {
                panel.crit_dmg += v;
            } else if lbl.contains("暴击") {
                panel.crit_rate += v;
            } else if lbl.contains("共鸣效率") {
                panel.er_pct += v;
            } else if lbl.contains("攻击") {
                panel.atk_pct += v;
            } else if lbl.contains("生命") {
                panel.hp_pct += v;
            } else if lbl.contains("防御") {
                panel.def_pct += v;
            }
        }
        for wb in &w.provided_buffs {
            if !weapon_buff_applies_to_character(ch, wb) {
                continue;
            }
            let Some(v) = wb.value_pct else { continue };
            match wb.stat.as_str() {
                "atk_pct" => panel.atk_pct += v,
                "hp_pct" => panel.hp_pct += v,
                "def_pct" => panel.def_pct += v,
                "crit_rate" => panel.crit_rate += v,
                "crit_dmg" => panel.crit_dmg += v,
                "energy_regen" => panel.er_pct += v,
                "all_dmg_bonus" => panel.dmg_bonus_base += v,
                _ => {}
            }
        }
    }

    // Self-only buffs from character sequences up to ctx.sequence
    for b in &ch.provided_buffs {
        if b.min_sequence > ctx.sequence {
            continue;
        }
        if let Some(rest) = b.source.strip_prefix("sequence_") {
            if let Ok(req) = rest.parse::<u8>() {
                if req > ctx.sequence {
                    continue;
                }
            }
        }
        if b.target != "self" && b.target != "team" {
            continue;
        }
        let Some(v) = b.value_pct else { continue };
        if b.stat == "crit_dmg" && v > 150.0 {
            continue;
        }
        match b.stat.as_str() {
            "crit_rate" => panel.crit_rate += v,
            "crit_dmg" => panel.crit_dmg += v,
            "atk_pct" => panel.atk_pct += v,
            "hp_pct" => panel.hp_pct += v,
            "def_pct" => panel.def_pct += v,
            "energy_regen" => panel.er_pct += v,
            "all_dmg_bonus" => panel.dmg_bonus_base += v,
            _ => {}
        }
    }

    panel
}

/// Applies general attribute conversion rules (e.g. Brant ER->ATK, Shorekeeper ER->CR/CD, HP->ATK, DEF->ATK).
fn apply_conversions(ch: &CharacterEntry, mut p: BasePanel) -> (BasePanel, Vec<String>) {
    let mut notes = Vec::new();
    for rule in &ch.conversion_rules {
        let src_val = match rule.from_stat.as_str() {
            "energy_regen" => p.er_pct,
            "hp" => p.base_hp * (1.0 + p.hp_pct / 100.0) + p.hp_flat,
            "def" => p.base_def * (1.0 + p.def_pct / 100.0) + p.def_flat,
            "crit_rate" => p.crit_rate,
            _ => continue,
        };
        let eff = (src_val.min(rule.cap) - rule.threshold).max(0.0);
        if eff <= 0.0 {
            continue;
        }
        let gain = eff * rule.ratio_per_pct;
        match rule.to_stat.as_str() {
            "atk_flat" => {
                p.atk_flat += gain;
                notes.push(format!("转模: 攻击 +{:.0}", gain));
            }
            "crit_rate" => {
                p.crit_rate += gain;
                notes.push(format!("转模: 暴击 +{:.1}%", gain));
            }
            "crit_dmg" => {
                p.crit_dmg += gain;
                notes.push(format!("转模: 暴伤 +{:.1}%", gain));
            }
            "dmg_bonus" => {
                p.dmg_bonus_base += gain;
                notes.push(format!("转模: 增伤 +{:.1}%", gain));
            }
            _ => {}
        }
    }

    // Special built-in secondary conversion for Shorekeeper: ER (100..250%) also grants up to +25% Crit DMG
    if ch.id == "shorekeeper" {
        let eff = (p.er_pct.min(250.0) - 100.0).max(0.0);
        if eff > 0.0 {
            let cd_gain = (eff / 150.0) * 25.0;
            p.crit_dmg += cd_gain;
            notes.push(format!("星域转模: 暴伤 +{:.1}%", cd_gain));
        }
    }

    (p, notes)
}

fn expected_damage(ch: &CharacterEntry, panel: BasePanel) -> f64 {
    let (p, _) = apply_conversions(ch, panel);
    let scaling_val = match ch.scaling_stat.as_str() {
        "hp" => p.base_hp * (1.0 + p.hp_pct / 100.0) + p.hp_flat,
        "def" => p.base_def * (1.0 + p.def_pct / 100.0) + p.def_flat,
        _ => p.base_atk * (1.0 + p.atk_pct / 100.0) + p.atk_flat,
    };

    let r_basic = ch
        .damage_type_ratio
        .get("basic_dmg")
        .copied()
        .unwrap_or(0.15);
    let r_heavy = ch
        .damage_type_ratio
        .get("heavy_dmg")
        .copied()
        .unwrap_or(0.15);
    let r_skill = ch
        .damage_type_ratio
        .get("skill_dmg")
        .copied()
        .unwrap_or(0.35);
    let r_lib = ch
        .damage_type_ratio
        .get("liberation_dmg")
        .copied()
        .unwrap_or(0.35);

    let dmg_mult = 1.0
        + p.dmg_bonus_base / 100.0
        + (r_basic * p.basic_bonus
            + r_heavy * p.heavy_bonus
            + r_skill * p.skill_bonus
            + r_lib * p.lib_bonus)
            / 100.0;

    let cr = (p.crit_rate / 100.0).clamp(0.0, 1.0);
    let cd = (p.crit_dmg / 100.0).max(1.0);
    let crit_mult = 1.0 + cr * (cd - 1.0);
    let deepen_mult = 1.0 + p.deepen_pct / 100.0;

    scaling_val * dmg_mult * crit_mult * deepen_mult
}

/// Self-only static weight derivation via single-roll marginal perturbation + ER gap + conversion rules.
/// Never reads teammate buffs so individual echo scores remain completely stable.
pub fn derive_dynamic_weights(
    db: &GameDatabase,
    ch: &CharacterEntry,
    ctx: &DynamicWeightContext<'_>,
) -> BTreeMap<String, f64> {
    let is_pure_healer = ch.combat_styles.iter().any(|s| s == "生存治疗")
        && !ch.combat_styles.iter().any(|s| s == "主力输出");
    if is_pure_healer {
        let mut w = db.effective_weights(ch, ctx.sequence);
        let base = build_self_base_panel(ch, ctx);
        let er_gap = (ch.target_er - base.er_pct).max(0.0);
        let er_w = if er_gap <= 0.0 {
            0.15
        } else {
            (er_gap / 30.0).min(1.0).max(0.5)
        };
        w.insert("energy_regen".to_string(), (er_w * 100.0).round() / 100.0);
        return w;
    }

    let base = build_self_base_panel(ch, ctx);
    let d0 = expected_damage(ch, base).max(1e-6);

    let mut deltas: BTreeMap<String, f64> = BTreeMap::new();
    for def in &db.substat_tiers {
        let Some(&max_roll) = def.tiers.last() else {
            continue;
        };
        let mut p = base;
        match def.key.as_str() {
            "crit_rate" => p.crit_rate += max_roll,
            "crit_dmg" => p.crit_dmg += max_roll,
            "atk_pct" => p.atk_pct += max_roll,
            "atk_flat" => p.atk_flat += max_roll,
            "hp_pct" => p.hp_pct += max_roll,
            "hp_flat" => p.hp_flat += max_roll,
            "def_pct" => p.def_pct += max_roll,
            "def_flat" => p.def_flat += max_roll,
            "basic_dmg" => p.basic_bonus += max_roll,
            "heavy_dmg" => p.heavy_bonus += max_roll,
            "skill_dmg" => p.skill_bonus += max_roll,
            "liberation_dmg" => p.lib_bonus += max_roll,
            "energy_regen" => p.er_pct += max_roll,
            _ => {}
        }
        let d1 = expected_damage(ch, p);
        let rel_gain = ((d1 - d0) / d0).max(0.0);
        deltas.insert(def.key.clone(), rel_gain);
    }

    let max_delta = deltas.values().copied().fold(0.0f64, f64::max).max(1e-6);

    let mut weights: BTreeMap<String, f64> = BTreeMap::new();
    for (k, v) in deltas {
        let normalized = (v / max_delta).clamp(0.0, 1.0);
        weights.insert(k, (normalized * 100.0).round() / 100.0);
    }

    let w_max = 0.85;
    let er_gap = (ch.target_er - base.er_pct).max(0.0);
    let gap_weight = if er_gap <= 0.0 {
        0.0
    } else {
        ((er_gap / 30.0) * w_max).min(w_max)
    };
    let conv_er_weight = weights.get("energy_regen").copied().unwrap_or(0.0);
    let final_er = (gap_weight + conv_er_weight).min(0.95);
    weights.insert(
        "energy_regen".to_string(),
        (final_er * 100.0).round() / 100.0,
    );

    weights
}

/// Computes a character's full real combat stats (applying conversions + team buffs)
/// and calculates their concrete combat power contribution for the Team Detail page.
pub fn compute_character_combat_panel(
    ch: &CharacterEntry,
    sequence: u8,
    weapon: Option<&WeaponEntry>,
    echo_cr: f64,
    echo_cd: f64,
    echo_er: f64,
    echo_atk_pct: f64,
    echo_hp_pct: f64,
    echo_dmg_bonus: f64,
    team_buffs: &AppliedTeamBuffs,
) -> CharacterCombatPanel {
    let mut p = build_self_base_panel(
        ch,
        &DynamicWeightContext {
            sequence,
            weapon,
            ..DynamicWeightContext::default()
        },
    );

    // Replace default echo assumptions with actual equipped echo totals + active buffs
    p.crit_rate = 5.0 + echo_cr + team_buffs.crit_rate_pct;
    p.crit_dmg = 150.0 + echo_cd + team_buffs.crit_dmg_pct;
    p.er_pct = 100.0 + echo_er + team_buffs.er_pct;
    p.atk_pct = echo_atk_pct + team_buffs.atk_pct;
    p.atk_flat += team_buffs.atk_flat;
    p.hp_pct = echo_hp_pct + team_buffs.hp_pct;
    p.hp_flat += team_buffs.hp_flat;
    p.def_pct += team_buffs.def_pct;
    p.def_flat += team_buffs.def_flat;
    p.dmg_bonus_base = echo_dmg_bonus + team_buffs.dmg_bonus_pct;
    p.basic_bonus = team_buffs.basic_dmg_pct;
    p.heavy_bonus = team_buffs.heavy_dmg_pct;
    p.skill_bonus = team_buffs.skill_dmg_pct;
    p.lib_bonus = team_buffs.liberation_dmg_pct;
    p.deepen_pct = team_buffs.deepen_pct;

    // Re-add weapon substat on top of echo stats
    if let Some(w) = weapon {
        if let (Some(lbl), Some(val_str)) = (&w.sub_stat_label, &w.sub_stat_value) {
            let v = val_str
                .trim()
                .trim_end_matches('%')
                .parse::<f64>()
                .unwrap_or(0.0);
            if lbl.contains("暴击伤害") {
                p.crit_dmg += v;
            } else if lbl.contains("暴击") {
                p.crit_rate += v;
            } else if lbl.contains("共鸣效率") {
                p.er_pct += v;
            } else if lbl.contains("攻击") {
                p.atk_pct += v;
            } else if lbl.contains("生命") {
                p.hp_pct += v;
            }
        }
    }

    let (converted, notes) = apply_conversions(ch, p);
    let final_hp = converted.base_hp * (1.0 + converted.hp_pct / 100.0) + converted.hp_flat;
    let final_atk = converted.base_atk * (1.0 + converted.atk_pct / 100.0) + converted.atk_flat;
    let final_def = converted.base_def * (1.0 + converted.def_pct / 100.0) + converted.def_flat;

    let cr = (converted.crit_rate / 100.0).clamp(0.0, 1.0);
    let cd = (converted.crit_dmg / 100.0).max(1.0);
    let crit_mult = 1.0 + cr * (cd - 1.0);
    let deepen_mult = 1.0 + converted.deepen_pct / 100.0;
    let seq_mult = 1.0 + (sequence as f64) * 0.09;
    let er_efficiency = if converted.er_pct >= ch.target_er {
        1.0
    } else {
        (converted.er_pct / ch.target_er.max(1.0)).clamp(0.75, 1.0)
    };

    // Skill-segment damage summation using real Lv.10 multipliers & per-segment damage type!
    let total_kit_dmg: f64 = if !ch.skill_segments.is_empty() {
        ch.skill_segments
            .iter()
            .map(|seg| {
                let scale_val = match seg.scaling_stat.as_str() {
                    "hp" => final_hp,
                    "def" => final_def,
                    _ => final_atk,
                };
                let type_bonus = match seg.damage_type.as_str() {
                    "basic_dmg" => converted.basic_bonus,
                    "heavy_dmg" => converted.heavy_bonus,
                    "skill_dmg" => converted.skill_bonus,
                    "liberation_dmg" => converted.lib_bonus,
                    _ => 0.0,
                };
                let dmg_mult = 1.0 + (converted.dmg_bonus_base + type_bonus) / 100.0;
                // Average per-rotation contribution weighted by Lv.10 multiplier
                scale_val * (seg.total_lv10_pct / 100.0) * dmg_mult * crit_mult * deepen_mult
            })
            .sum::<f64>()
            / 10.0 // scale full-kit sum to clean readable rotation power index
    } else {
        expected_damage(ch, p) * 2.0
    };

    let combat_power = (total_kit_dmg * seq_mult * er_efficiency).round();

    CharacterCombatPanel {
        character_id: ch.id.clone(),
        element: ch.element.clone(),
        hp: final_hp.round(),
        atk: final_atk.round(),
        def: final_def.round(),
        crit_rate_pct: (converted.crit_rate * 10.0).round() / 10.0,
        crit_dmg_pct: (converted.crit_dmg * 10.0).round() / 10.0,
        er_pct: (converted.er_pct * 10.0).round() / 10.0,
        element_dmg_bonus_pct: (converted.dmg_bonus_base * 10.0).round() / 10.0,
        basic_dmg_bonus_pct: (converted.basic_bonus * 10.0).round() / 10.0,
        heavy_dmg_bonus_pct: (converted.heavy_bonus * 10.0).round() / 10.0,
        skill_dmg_bonus_pct: (converted.skill_bonus * 10.0).round() / 10.0,
        liberation_dmg_bonus_pct: (converted.lib_bonus * 10.0).round() / 10.0,
        conversion_notes: notes,
        combat_power,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn weapon_qualification_and_buff_filtering_work() {
        let db = GameDatabase::load_from_dir(Path::new("../data")).unwrap();

        // Unarmed or low-level weapon falls back to static weights
        assert!(!weapon_qualifies_for_dynamic(&db, None, 0));
        assert!(!weapon_qualifies_for_dynamic(&db, Some("未装备武器"), 0));
        assert!(!weapon_qualifies_for_dynamic(&db, Some("清音"), 50));
        assert!(weapon_qualifies_for_dynamic(&db, Some("清音"), 70));
        assert!(weapon_qualifies_for_dynamic(&db, Some("清音"), 90));

        // Target & condition filtering on weapon buffs
        let feixue = db.find_character("feixue").unwrap();
        let team_only_buff = ProvidedBuff {
            source: "weapon_passive".into(),
            min_sequence: 0,
            target: "teammates_only".into(),
            stat: "atk_pct".into(),
            value_pct: Some(20.0),
            description: "其他角色攻击提升20%".into(),
            condition: Some("always".into()),
        };
        assert!(!weapon_buff_applies_to_character(feixue, &team_only_buff));

        let team_all_buff = ProvidedBuff {
            target: "team".into(),
            ..team_only_buff.clone()
        };
        assert!(weapon_buff_applies_to_character(feixue, &team_all_buff));

        let heal_buff = ProvidedBuff {
            target: "self".into(),
            condition: Some("heal".into()),
            ..team_only_buff.clone()
        };
        assert!(!weapon_buff_applies_to_character(feixue, &heal_buff));
    }
}
