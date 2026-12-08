use anyhow::{anyhow, Result};

use crate::db::{main_stat_label, GameDatabase};
use crate::scorer::{derive_dynamic_weights, DynamicWeightContext};
use crate::types::{DetectionResponse, ScoreReport, SubstatScoreDetail, UnmaxedAdvice};

pub struct ScoreRequest<'a> {
    pub character_override: Option<&'a str>,
    pub sequence: u8,
    pub weapon_override: Option<&'a str>,
    pub use_dynamic_weights: bool,
}

fn tier_grade(tier_index: usize, total_tiers: usize) -> &'static str {
    if total_tiers == 0 {
        return "未知";
    }
    if tier_index >= total_tiers {
        return "满档";
    }
    let ratio = tier_index as f64 / total_tiers as f64;
    if ratio >= 0.75 {
        "高档"
    } else if ratio >= 0.45 {
        "中档"
    } else {
        "低档"
    }
}

fn score_to_grade(score: f64, main_stat_valid: bool) -> String {
    let raw = if score >= 90.0 {
        "ACE"
    } else if score >= 82.0 {
        "SSS"
    } else if score >= 74.0 {
        "SS"
    } else if score >= 65.0 {
        "S"
    } else if score >= 55.0 {
        "A"
    } else if score >= 42.0 {
        "B"
    } else {
        "C"
    };

    if !main_stat_valid && matches!(raw, "ACE" | "SSS" | "SS" | "S" | "A") {
        "B (主词条不匹配上限)".to_string()
    } else {
        raw.to_string()
    }
}

/// Exact hypergeometric probability of drawing `k` desired items from a pool of `pool_size`
/// containing `target_count` desired items, in `draws` draws without replacement.
fn comb(n: usize, k: usize) -> f64 {
    if k > n {
        return 0.0;
    }
    let k = k.min(n - k);
    let mut res = 1.0f64;
    for i in 0..k {
        res = res * (n - i) as f64 / (i + 1) as f64;
    }
    res
}

fn compute_unmaxed_advice(
    unlocked: usize,
    current_crit_count: usize,
    effective_non_crit_count: usize,
) -> Option<UnmaxedAdvice> {
    if unlocked >= 5 {
        return None;
    }
    let remaining_rolls = 5 - unlocked;
    let remaining_pool = 13usize.saturating_sub(unlocked);
    let remaining_crits = 2usize.saturating_sub(current_crit_count);
    let total_ways = comb(remaining_pool, remaining_rolls).max(1.0);

    // Probability of ending up with BOTH crit_rate and crit_dmg
    let prob_double_crit = if remaining_crits == 0 {
        1.0
    } else if remaining_rolls < remaining_crits {
        0.0
    } else {
        let ways = comb(
            remaining_pool - remaining_crits,
            remaining_rolls - remaining_crits,
        );
        (ways / total_ways).clamp(0.0, 1.0)
    };

    // Probability of ending up with AT LEAST 1 crit stat
    let prob_at_least_one_crit = if current_crit_count >= 1 {
        1.0
    } else {
        let ways_zero = comb(
            remaining_pool.saturating_sub(remaining_crits),
            remaining_rolls,
        );
        (1.0 - ways_zero / total_ways).clamp(0.0, 1.0)
    };

    let (verdict, reason) = if current_crit_count >= 2 {
        (
            "已出双暴，强烈建议拉满".to_string(),
            "双暴已全部到位，继续调谐只增不减。".to_string(),
        )
    } else if current_crit_count == 1 && unlocked <= 3 {
        (
            "高潜力，建议继续强化".to_string(),
            format!(
                "已出单暴，剩余 {} 次调谐补齐双暴概率 {:.1}%。",
                remaining_rolls,
                prob_double_crit * 100.0
            ),
        )
    } else if current_crit_count == 0 && unlocked >= 3 {
        (
            "建议止损".to_string(),
            format!(
                "前 {} 条未出任何双暴，剩余 {} 条凑齐双暴概率仅 {:.2}%。",
                unlocked,
                remaining_rolls,
                prob_double_crit * 100.0
            ),
        )
    } else if current_crit_count == 0 && unlocked == 2 && effective_non_crit_count == 0 {
        (
            "偏弱，可考虑止损".to_string(),
            format!(
                "前 2 条无双暴且无核心有效词条，后续凑齐双暴概率 {:.1}%。",
                prob_double_crit * 100.0
            ),
        )
    } else {
        (
            "可继续观望强化".to_string(),
            format!(
                "剩余 {} 次调谐，双暴成型概率 {:.1}%，至少单暴概率 {:.1}%。",
                remaining_rolls,
                prob_double_crit * 100.0,
                prob_at_least_one_crit * 100.0
            ),
        )
    };

    Some(UnmaxedAdvice {
        unlocked_substats: unlocked,
        remaining_rolls,
        current_crit_count,
        prob_double_crit: (prob_double_crit * 10000.0).round() / 100.0,
        prob_at_least_one_crit: (prob_at_least_one_crit * 10000.0).round() / 100.0,
        verdict,
        reason,
    })
}

pub fn evaluate_echo(
    db: &GameDatabase,
    det: &DetectionResponse,
    req: &ScoreRequest<'_>,
) -> Result<ScoreReport> {
    let char_query = req
        .character_override
        .or(det.character_id.as_deref())
        .or(det.character_name.as_deref())
        .ok_or_else(|| {
            anyhow!("无法确定目标角色：截图未识别到装配角色且未通过 --character 指定")
        })?;

    let ch = db
        .find_character(char_query)
        .ok_or_else(|| anyhow!("角色数据库中未找到角色「{}」", char_query))?;

    let seq = req.sequence.min(6);
    let effective_weights = if req.use_dynamic_weights {
        let weapon = req.weapon_override.and_then(|q| db.find_weapon(q));
        derive_dynamic_weights(
            db,
            ch,
            &DynamicWeightContext {
                sequence: seq,
                weapon,
                ..DynamicWeightContext::default()
            },
        )
    } else {
        db.effective_weights(ch, seq)
    };
    let active_buffs = db.active_provided_buffs(ch, seq);

    // 1. Main stat gate check
    let (main_stat_valid, main_stat_note) = match (det.cost, det.main_stat.as_ref()) {
        (Some(cost), Some(ms)) => {
            if let Some(allowed) = ch.recommended_main_stats.get(&cost.to_string()) {
                if allowed.iter().any(|k| k == &ms.key) {
                    (true, format!("{}C 主词条「{}」符合推荐", cost, ms.label))
                } else {
                    let rec_labels: Vec<&str> =
                        allowed.iter().map(|k| main_stat_label(k)).collect();
                    (
                        false,
                        format!(
                            "{}C 主词条「{}」偏离推荐（推荐：{}）",
                            cost,
                            ms.label,
                            rec_labels.join(" / ")
                        ),
                    )
                }
            } else {
                (
                    true,
                    format!("{}C 主词条「{}」（无门控限制）", cost, ms.label),
                )
            }
        }
        (None, Some(ms)) => (
            true,
            format!("主词条「{}」（未识别到 COST，跳过门控）", ms.label),
        ),
        _ => (true, "未识别到主词条，仅按副词条计分".to_string()),
    };

    // 2. Sonata check
    let sonata_recommended = match (
        det.sonata_set.as_deref(),
        ch.recommended_sonata_sets.is_empty(),
    ) {
        (Some(set), false) => Some(ch.recommended_sonata_sets.iter().any(|s| s == set)),
        _ => None,
    };

    // 3. Top-5 weight denominator
    let mut weight_vals: Vec<f64> = effective_weights.values().copied().collect();
    weight_vals.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let top5_sum: f64 = weight_vals.into_iter().take(5).sum::<f64>().max(1e-6);

    // 4. Per-substat weighted score
    let mut substat_details = Vec::with_capacity(det.substats.len());
    let mut total_weighted = 0.0f64;
    let mut crit_count = 0usize;
    let mut effective_non_crit_count = 0usize;

    for sub in &det.substats {
        let weight = effective_weights.get(&sub.key).copied().unwrap_or(0.0);
        let max_value = db
            .find_substat_def(&sub.key)
            .and_then(|d| d.tiers.last().copied())
            .unwrap_or(sub.snapped_value.max(1.0));
        let ratio = (sub.snapped_value / max_value).clamp(0.0, 1.0);
        let weighted_score = weight * ratio;
        let max_possible_score = weight;
        let contribution_pct = (weighted_score / top5_sum) * 100.0;

        total_weighted += weighted_score;
        if sub.key == "crit_rate" || sub.key == "crit_dmg" {
            crit_count += 1;
        } else if weight >= 0.45 {
            effective_non_crit_count += 1;
        }

        substat_details.push(SubstatScoreDetail {
            key: sub.key.clone(),
            label: sub.label.clone(),
            snapped_value: sub.snapped_value,
            is_percent: sub.is_percent,
            tier_index: sub.tier_index,
            total_tiers: sub.total_tiers,
            tier_grade: tier_grade(sub.tier_index, sub.total_tiers).to_string(),
            weight,
            max_value,
            weighted_score: (weighted_score * 1000.0).round() / 1000.0,
            max_possible_score,
            contribution_pct: (contribution_pct * 100.0).round() / 100.0,
        });
    }

    let raw_score = ((total_weighted / top5_sum) * 100.0 * 100.0).round() / 100.0;
    let final_score = if main_stat_valid {
        raw_score
    } else {
        (raw_score * 0.65 * 100.0).round() / 100.0
    };
    let grade = score_to_grade(final_score, main_stat_valid);
    let unmaxed_advice =
        compute_unmaxed_advice(det.substats.len(), crit_count, effective_non_crit_count);

    Ok(ScoreReport {
        character_id: ch.id.clone(),
        character_name: ch.name.clone(),
        element: ch.element.clone(),
        sequence: seq,
        main_stat_valid,
        main_stat_note,
        sonata_recommended,
        raw_score,
        final_score,
        grade,
        effective_weights,
        substat_details,
        unmaxed_advice,
        active_buffs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        BBox, DetectedMainStat, DetectedSubstat, LayoutAnchors, ScreenType, TimingBreakdown,
    };
    use std::path::PathBuf;

    #[test]
    fn scores_echo_with_sequence_weights_and_unmaxed_advice() {
        let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data");
        let db = GameDatabase::load_from_dir(&data_dir).expect("load db");
        let dummy = BBox {
            x0: 0.0,
            y0: 0.0,
            x1: 10.0,
            y1: 10.0,
        };

        let det = DetectionResponse {
            ok: true,
            engine: "test".into(),
            pipeline_used: "roi+svtr".into(),
            image_width: 2560,
            image_height: 1440,
            aspect_ratio: 1.78,
            screen_type: ScreenType::EchoDetail,
            uid: None,
            echo_name: Some("共鸣回响·鸣式·虚造神型".into()),
            cost: Some(4),
            level: Some(15),
            main_stat: Some(DetectedMainStat {
                key: "crit_rate".into(),
                label: "暴击率".into(),
                value: 22.0,
                is_percent: true,
                raw_text: "暴击 22.0%".into(),
                bbox: dummy,
            }),
            fixed_secondary: Some("攻击 150".into()),
            substats: vec![
                DetectedSubstat {
                    key: "atk_pct".into(),
                    label: "攻击%".into(),
                    raw_value: 8.6,
                    snapped_value: 8.6,
                    is_percent: true,
                    tier_index: 4,
                    total_tiers: 8,
                    was_corrected: false,
                    correction_note: None,
                    raw_text: "攻击 8.6%".into(),
                    bbox: dummy,
                },
                DetectedSubstat {
                    key: "energy_regen".into(),
                    label: "共鸣效率".into(),
                    raw_value: 10.0,
                    snapped_value: 10.0,
                    is_percent: true,
                    tier_index: 5,
                    total_tiers: 8,
                    was_corrected: false,
                    correction_note: None,
                    raw_text: "共鸣效率 10.0%".into(),
                    bbox: dummy,
                },
                DetectedSubstat {
                    key: "liberation_dmg".into(),
                    label: "共鸣解放伤害加成".into(),
                    raw_value: 9.4,
                    snapped_value: 9.4,
                    is_percent: true,
                    tier_index: 5,
                    total_tiers: 8,
                    was_corrected: false,
                    correction_note: None,
                    raw_text: "共鸣解放伤害加成 9.4%".into(),
                    bbox: dummy,
                },
            ],
            sonata_set: Some("雪落无声之愿".into()),
            character_id: Some("feixue".into()),
            character_name: Some("绯雪".into()),
            character_source: Some("test".into()),
            character_profile: None,
            weapon_info: None,
            resonance_chain: None,
            anchors: LayoutAnchors::default(),
            boxes: vec![],
            correction_logs: vec![],
            timing: TimingBreakdown {
                decode_ms: 1,
                det_ms: 0,
                rec_ms: 10,
                layout_parse_ms: 1,
                total_ms: 12,
            },
        };

        let report = evaluate_echo(
            &db,
            &det,
            &ScoreRequest {
                character_override: None,
                sequence: 0,
                weapon_override: None,
                use_dynamic_weights: false,
            },
        )
        .expect("score echo");

        assert!(report.main_stat_valid);
        assert!(report.final_score > 0.0);
        let advice = report.unmaxed_advice.expect("should have unmaxed advice");
        assert_eq!(advice.verdict, "建议止损");
        assert!((advice.prob_double_crit - 2.22).abs() < 0.05);
    }
}
