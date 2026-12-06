use crate::db::{CharacterEntry, GameDatabase};
use crate::scorer::evaluator::{evaluate_echo, ScoreRequest};
use crate::types::{
    CharacterMatchRecommendation, DetectionResponse, ReplacementComparison,
};

/// Cross-character fit matching (套装 + 主词条 + 评分 >= A / 55.0).
/// Evaluates a single detected Echo against all characters (including the equipped character itself)
/// and returns Top-K matches that satisfy main stat + sonata compatibility and reach grade A or higher.
pub fn recommend_characters_for_echo(
    db: &GameDatabase,
    det: &DetectionResponse,
    top_k: usize,
) -> Vec<CharacterMatchRecommendation> {
    if det.substats.is_empty() && det.main_stat.is_none() {
        return Vec::new();
    }

    let sonata_text = det.sonata_set.as_deref().and_then(|set_name| {
        db.sonata_sets
            .iter()
            .find(|s| s.name == set_name)
            .map(|s| {
                s.effects
                    .iter()
                    .map(|e| e.effect.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
    });

    let mut matches: Vec<CharacterMatchRecommendation> = db
        .characters
        .iter()
        .filter_map(|ch| {
            // 1. Sonata compatibility check when echo's sonata set is known
            if let Some(echo_set) = det.sonata_set.as_deref() {
                if !ch.recommended_sonata_sets.is_empty() {
                    if !ch.recommended_sonata_sets.iter().any(|s| s == echo_set) {
                        return None;
                    }
                } else if let Some(eff_text) = sonata_text.as_deref() {
                    // Check if the sonata set is element-locked to a different element
                    let other_elems = ["冷凝", "热熔", "导电", "气动", "衍射", "湮灭"];
                    let mentions_any_elem = other_elems.iter().any(|e| eff_text.contains(e));
                    if mentions_any_elem && !eff_text.contains(&ch.element) {
                        return None;
                    }
                }
            }

            let report = evaluate_echo(
                db,
                det,
                &ScoreRequest {
                    character_override: Some(&ch.id),
                    sequence: 0,
                    weapon_override: None,
                    use_dynamic_weights: true,
                },
            )
            .ok()?;

            // 2. Must match main stat AND reach Grade A (>= 55.0)
            if !report.main_stat_valid || report.final_score < 55.0 {
                return None;
            }

            Some(CharacterMatchRecommendation {
                character_id: ch.id.clone(),
                character_name: ch.name.clone(),
                element: ch.element.clone(),
                score: (report.final_score * 100.0).round() / 100.0,
                grade: report.grade,
                main_stat_valid: report.main_stat_valid,
            })
        })
        .collect();

    matches.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    matches.truncate(top_k);
    matches
}

/// PRD §5.1 & §6: Full 5-echo A/B replacement comparison with crit overflow & ER satisfaction check.
pub fn compare_echo_replacement(
    db: &GameDatabase,
    ch: &CharacterEntry,
    sequence: u8,
    equipped_slots: &[Option<DetectionResponse>; 5],
    slot_index: u8,
    new_echo: &DetectionResponse,
) -> Option<ReplacementComparison> {
    if !(1..=5).contains(&slot_index) {
        return None;
    }
    let idx = (slot_index - 1) as usize;

    let req = ScoreRequest {
        character_override: Some(&ch.id),
        sequence,
        weapon_override: None,
        use_dynamic_weights: false,
    };
    let old_score = equipped_slots[idx]
        .as_ref()
        .and_then(|e| evaluate_echo(db, e, &req).ok())
        .map(|r| r.final_score)
        .unwrap_or(0.0);
    let new_score = evaluate_echo(db, new_echo, &req).ok()?.final_score;

    let mut after_slots = equipped_slots.clone();
    after_slots[idx] = Some(new_echo.clone());

    let (old_cr, old_cd, _old_er, old_atk_pct) = aggregate_echo_stats(equipped_slots);
    let (new_cr, new_cd, new_er, new_atk_pct) = aggregate_echo_stats(&after_slots);

    let old_dmg = (1.0 + old_atk_pct / 100.0)
        * (1.0 + ((5.0 + old_cr) / 100.0).clamp(0.0, 1.0) * ((150.0 + old_cd) / 100.0 - 1.0));
    let new_dmg = (1.0 + new_atk_pct / 100.0)
        * (1.0 + ((5.0 + new_cr) / 100.0).clamp(0.0, 1.0) * ((150.0 + new_cd) / 100.0 - 1.0));

    let expected_dmg_delta_pct = if old_dmg > 1e-6 {
        ((new_dmg - old_dmg) / old_dmg * 10000.0).round() / 100.0
    } else {
        0.0
    };
    let total_crit_rate_pct = ((5.0 + new_cr) * 10.0).round() / 10.0;
    let total_er_pct = ((100.0 + new_er) * 10.0).round() / 10.0;

    Some(ReplacementComparison {
        slot_index,
        old_score,
        new_score,
        score_delta: ((new_score - old_score) * 100.0).round() / 100.0,
        expected_dmg_delta_pct,
        total_crit_rate_pct,
        crit_overflow_warning: total_crit_rate_pct > 100.0,
        total_er_pct,
        er_satisfied: total_er_pct >= ch.target_er,
    })
}

fn aggregate_echo_stats(slots: &[Option<DetectionResponse>; 5]) -> (f64, f64, f64, f64) {
    let (mut cr, mut cd, mut er, mut atk_pct) = (0.0, 0.0, 0.0, 0.0);
    for det in slots.iter().flatten() {
        if let Some(ms) = &det.main_stat {
            match ms.key.as_str() {
                "crit_rate" => cr += ms.value,
                "crit_dmg" => cd += ms.value,
                "energy_regen" => er += ms.value,
                "atk_pct" => atk_pct += ms.value,
                _ => {}
            }
        }
        for s in &det.substats {
            match s.key.as_str() {
                "crit_rate" => cr += s.snapped_value,
                "crit_dmg" => cd += s.snapped_value,
                "energy_regen" => er += s.snapped_value,
                "atk_pct" => atk_pct += s.snapped_value,
                _ => {}
            }
        }
    }
    (cr, cd, er, atk_pct)
}
