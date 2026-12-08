//! Normalizes KuroBBS `getRoleDetail` / snapshot JSON payloads into `LocalArchive`.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::GameDatabase;
use crate::logging;
use crate::storage::{LocalArchive, SlotSyncOutcome, DEFAULT_UID};
use crate::types::{
    BBox, DetectedMainStat, DetectedSubstat, DetectionResponse, LayoutAnchors, ScreenType,
    TimingBreakdown,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KuroSyncReport {
    pub characters_synced: usize,
    pub echoes_synced: usize,
    pub echoes_preserved_vision: usize,
    pub slots_cleared: usize,
    pub unknown_metadata_count: usize,
    pub failed_characters: Vec<String>,
}

/// Maps a KuroBBS Chinese stat name + raw value string (e.g. `"暴击"`, `"8.1%"`)
/// to `(canonical_key, standard_label, is_percent, numeric_value)`.
pub fn normalize_stat_name_and_value(raw_name: &str, raw_val: &str) -> (String, String, bool, f64) {
    let name = raw_name.trim();
    let val_trim = raw_val.trim();
    let is_pct = val_trim.ends_with('%');
    let num: f64 = val_trim.trim_end_matches('%').trim().parse().unwrap_or(0.0);

    let (key, label) = if name.contains("暴击伤害") || name == "暴伤" {
        ("crit_dmg", "暴击伤害")
    } else if name.contains("暴击") {
        ("crit_rate", "暴击率")
    } else if name.contains("共鸣效率") {
        ("energy_regen", "共鸣效率")
    } else if name.contains("普攻") {
        ("basic_dmg", "普攻伤害加成")
    } else if name.contains("重击") {
        ("heavy_dmg", "重击伤害加成")
    } else if name.contains("共鸣技能") {
        ("skill_dmg", "共鸣技能伤害加成")
    } else if name.contains("共鸣解放") {
        ("liberation_dmg", "共鸣解放伤害加成")
    } else if name.contains("治疗") {
        ("healing_bonus", "治疗效果加成")
    } else if name.contains("冷凝") {
        ("glacio_dmg", "冷凝伤害加成")
    } else if name.contains("热熔") {
        ("fusion_dmg", "热熔伤害加成")
    } else if name.contains("导电") {
        ("electro_dmg", "导电伤害加成")
    } else if name.contains("气动") {
        ("aero_dmg", "气动伤害加成")
    } else if name.contains("衍射") {
        ("spectro_dmg", "衍射伤害加成")
    } else if name.contains("湮灭") {
        ("havoc_dmg", "湮灭伤害加成")
    } else if name.contains("攻击") {
        if is_pct {
            ("atk_pct", "攻击%")
        } else {
            ("atk_flat", "攻击（小攻击）")
        }
    } else if name.contains("生命") {
        if is_pct {
            ("hp_pct", "生命%")
        } else {
            ("hp_flat", "生命（小生命）")
        }
    } else if name.contains("防御") {
        if is_pct {
            ("def_pct", "防御%")
        } else {
            ("def_flat", "防御（小防御）")
        }
    } else {
        ("unknown", name)
    };

    (key.to_string(), label.to_string(), is_pct, num)
}

fn snap_substat(db: &GameDatabase, raw_name: &str, raw_val: &str) -> Option<DetectedSubstat> {
    let (key, label, is_pct, raw_num) = normalize_stat_name_and_value(raw_name, raw_val);
    if key == "unknown" {
        return None;
    }
    let b = BBox {
        x0: 0.0,
        y0: 0.0,
        x1: 0.0,
        y1: 0.0,
    };
    if let Some(def) = db.find_substat_def(&key) {
        let mut best_idx = 0usize;
        let mut best_diff = f64::MAX;
        for (idx, &t) in def.tiers.iter().enumerate() {
            let d = (t - raw_num).abs();
            if d < best_diff {
                best_diff = d;
                best_idx = idx;
            }
        }
        let snapped = def.tiers.get(best_idx).copied().unwrap_or(raw_num);
        Some(DetectedSubstat {
            key,
            label: def.label.clone(),
            raw_value: raw_num,
            snapped_value: snapped,
            is_percent: def.is_percent,
            tier_index: best_idx + 1,
            total_tiers: def.tiers.len(),
            was_corrected: (snapped - raw_num).abs() > 0.05,
            correction_note: None,
            raw_text: format!("{} {}", raw_name, raw_val),
            bbox: b,
        })
    } else {
        Some(DetectedSubstat {
            key,
            label,
            raw_value: raw_num,
            snapped_value: raw_num,
            is_percent: is_pct,
            tier_index: 1,
            total_tiers: 8,
            was_corrected: false,
            correction_note: None,
            raw_text: format!("{} {}", raw_name, raw_val),
            bbox: b,
        })
    }
}

fn val_to_string(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        s.to_string()
    } else if let Some(n) = v.as_f64() {
        format!("{}", n)
    } else if let Some(n) = v.as_i64() {
        format!("{}", n)
    } else {
        String::new()
    }
}

/// Applies one KuroBBS `getRoleDetail` JSON object into `LocalArchive` under `uid`.
pub fn apply_kuro_role_detail(
    db: &GameDatabase,
    archive: &LocalArchive,
    uid: &str,
    detail: &Value,
    force_overwrite: bool,
    report: &mut KuroSyncReport,
) -> Result<()> {
    // Support both `{ "role": { ... } }` and flat `{ "roleId": ..., "roleName": ... }`
    let role_obj = detail.get("role").unwrap_or(detail);
    let role_name = role_obj
        .get("roleName")
        .or_else(|| detail.get("roleName"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let role_game_id = role_obj
        .get("roleId")
        .or_else(|| detail.get("roleId"))
        .map(val_to_string)
        .unwrap_or_default();

    let matched_char = db
        .find_character(&role_game_id)
        .or_else(|| db.find_character(role_name));

    let (char_id, char_name, mut char_unknown) = match matched_char {
        Some(ch) => (ch.id.clone(), ch.name.clone(), false),
        None => {
            let fallback_id = if !role_game_id.is_empty() {
                format!("kuro_{}", role_game_id)
            } else if !role_name.is_empty() {
                role_name.to_string()
            } else {
                anyhow::bail!("missing roleName/roleId in KuroBBS role detail");
            };
            report.unknown_metadata_count += 1;
            (fallback_id, role_name.to_string(), true)
        }
    };

    // 1. Sequence (resonance chain 0..6)
    let sequence: u8 = if let Some(arr) = detail.get("chainList").and_then(|v| v.as_array()) {
        arr.iter()
            .filter(|c| c.get("unlocked").and_then(|u| u.as_bool()).unwrap_or(false))
            .count()
            .min(6) as u8
    } else {
        role_obj
            .get("chainUnlockNum")
            .or_else(|| detail.get("chainUnlockNum"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
            .min(6) as u8
    };
    archive.upsert_character_sequence_with_source(
        uid,
        &char_id,
        sequence,
        "kurobbs",
        char_unknown,
    )?;

    // 2. Weapon
    if let Some(wp_root) = detail.get("weaponData") {
        let wp_inner = wp_root.get("weapon").unwrap_or(wp_root);
        let wp_name = wp_inner
            .get("weaponName")
            .and_then(|v| v.as_str())
            .unwrap_or("未知武器");
        let wp_game_id = wp_inner.get("weaponId").map(val_to_string);
        let wp_matched = wp_game_id
            .as_deref()
            .and_then(|id| db.find_weapon(id))
            .or_else(|| db.find_weapon(wp_name));
        let wp_unknown = wp_matched.is_none();
        if wp_unknown {
            char_unknown = true;
            report.unknown_metadata_count += 1;
        }
        let wp_level = wp_root
            .get("level")
            .and_then(|v| v.as_u64())
            .map(|l| format!("Lv.{}/90", l));
        let wp_rank = wp_root
            .get("resonLevel")
            .or_else(|| wp_root.get("breach"))
            .and_then(|v| v.as_u64())
            .unwrap_or(1)
            .clamp(1, 5) as u8;
        archive.upsert_character_weapon_with_source(
            uid,
            &char_id,
            wp_matched.map(|w| w.id.as_str()).or(wp_game_id.as_deref()),
            wp_matched.map(|w| w.name.as_str()).unwrap_or(wp_name),
            wp_level.as_deref(),
            wp_rank,
            "kurobbs",
            wp_unknown,
        )?;
    }

    // 3. Equipped echoes (slots 1..=5)
    let equip_list = detail
        .get("phantomData")
        .and_then(|p| p.get("equipPhantomList"))
        .and_then(|v| v.as_array());

    if let Some(slots) = equip_list {
        for idx in 0..5usize {
            let slot_index = (idx + 1) as u8;
            let Some(item) = slots.get(idx) else {
                report.slots_cleared += archive.clear_character_slot(uid, &char_id, slot_index)?;
                continue;
            };
            if item.is_null() {
                report.slots_cleared += archive.clear_character_slot(uid, &char_id, slot_index)?;
                continue;
            }
            let prop = item.get("phantomProp").unwrap_or(item);
            let echo_name = prop
                .get("name")
                .or_else(|| item.get("echoName"))
                .and_then(|v| v.as_str())
                .unwrap_or("未知声骸");
            let cost = prop
                .get("cost")
                .or_else(|| item.get("cost"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u8;
            let level = item.get("level").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
            let sonata_set = item
                .get("fetterDetail")
                .and_then(|f| f.get("name"))
                .or_else(|| item.get("sonataSet"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let main_stat = item
                .get("mainProps")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .map(|m| {
                    let rn = m
                        .get("attributeName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let rv = m
                        .get("attributeValue")
                        .map(val_to_string)
                        .unwrap_or_default();
                    let (key, label, is_percent, value) = normalize_stat_name_and_value(rn, &rv);
                    DetectedMainStat {
                        key,
                        label,
                        value,
                        is_percent,
                        raw_text: format!("{} {}", rn, rv),
                        bbox: BBox {
                            x0: 0.0,
                            y0: 0.0,
                            x1: 0.0,
                            y1: 0.0,
                        },
                    }
                });

            let fixed_secondary = item
                .get("mainProps")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.get(1))
                .map(|m| {
                    let rn = m
                        .get("attributeName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let rv = m
                        .get("attributeValue")
                        .map(val_to_string)
                        .unwrap_or_default();
                    let (_key, label, is_percent, value) = normalize_stat_name_and_value(rn, &rv);
                    if is_percent {
                        format!("{} {:.1}%", label, value)
                    } else {
                        format!("{} {}", label, value.round() as i64)
                    }
                });

            let mut substats = Vec::new();
            if let Some(subs) = item.get("subProps").and_then(|v| v.as_array()) {
                for s in subs {
                    let rn = s
                        .get("attributeName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let rv = s
                        .get("attributeValue")
                        .map(val_to_string)
                        .unwrap_or_default();
                    if let Some(sub) = snap_substat(db, rn, &rv) {
                        substats.push(sub);
                    }
                }
            }

            let echo_unknown = !db.echoes.iter().any(|e| e.name == echo_name);
            if echo_unknown {
                report.unknown_metadata_count += 1;
            }

            let det = DetectionResponse {
                ok: true,
                engine: "kurobbs".into(),
                pipeline_used: "kurobbs_api".into(),
                image_width: 0,
                image_height: 0,
                aspect_ratio: 0.0,
                screen_type: ScreenType::EchoDetail,
                uid: Some(uid.to_string()),
                echo_name: Some(echo_name.to_string()),
                cost: Some(cost),
                level: Some(level),
                main_stat,
                fixed_secondary,
                substats,
                sonata_set,
                character_id: Some(char_id.clone()),
                character_name: Some(char_name.clone()),
                character_source: Some("kurobbs".into()),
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

            match archive.sync_equipped_echo_with_source(
                uid,
                &char_id,
                slot_index,
                &det,
                "kurobbs",
                char_unknown || echo_unknown,
                force_overwrite,
            )? {
                SlotSyncOutcome::InsertedOrUpdated(_) => report.echoes_synced += 1,
                SlotSyncOutcome::PreservedRecentVision(_) => report.echoes_preserved_vision += 1,
                SlotSyncOutcome::Unchanged(_) => {}
            }
        }
    }

    report.characters_synced += 1;
    Ok(())
}

/// Imports an offline KuroBBS JSON snapshot (`{ "uid": "...", "playerName": "...", "roles": [...] }`).
pub fn import_kurobbs_snapshot_json(
    db: &GameDatabase,
    archive: &LocalArchive,
    json_str: &str,
    force_overwrite: bool,
) -> Result<KuroSyncReport> {
    let root: Value = serde_json::from_str(json_str).context("invalid KuroBBS snapshot JSON")?;
    let mut report = KuroSyncReport::default();

    let uid = root
        .get("uid")
        .or_else(|| root.get("roleId"))
        .map(val_to_string)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_UID.to_string());
    let player_name = root
        .get("playerName")
        .or_else(|| root.get("roleName"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    archive.upsert_account(&uid, player_name, None)?;
    if force_overwrite {
        archive.clear_account_character_data(&uid)?;
    }

    let items: Vec<Value> = if let Some(arr) = root.as_array() {
        arr.clone()
    } else if let Some(arr) = root.get("roles").and_then(|v| v.as_array()) {
        arr.clone()
    } else {
        vec![root]
    };

    for item in &items {
        if let Err(e) =
            apply_kuro_role_detail(db, archive, &uid, item, force_overwrite, &mut report)
        {
            report.failed_characters.push(format!("{}", e));
        }
    }
    let _ = archive.update_account_kuro_sync_time(&uid);
    archive.record_sync_event(
        &uid,
        "kurobbs_coldstart",
        None,
        &format!(
            "库街区同步完成：{} 名角色 / {} 件声骸",
            report.characters_synced, report.echoes_synced
        ),
    )?;
    logging::log_info(
        "kurobbs",
        &format!(
            "imported snapshot uid={} chars={} echoes={} overwrite={}",
            uid, report.characters_synced, report.echoes_synced, force_overwrite
        ),
    );
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn kurobbs_snapshot_import_and_unknown_metadata_resilience() {
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");
        let db = GameDatabase::load_from_dir(&data_dir).unwrap();
        let archive = LocalArchive::open_in_memory().unwrap();

        let sample_json = r#"{
            "roles": [
                {
                    "role": { "roleId": 1107, "roleName": "绯雪" },
                    "chainList": [
                        { "unlocked": true },
                        { "unlocked": true },
                        { "unlocked": false }
                    ],
                    "weaponData": {
                        "level": 90,
                        "resonLevel": 2,
                        "weapon": { "weaponName": "灼霜" }
                    },
                    "phantomData": {
                        "equipPhantomList": [
                            {
                                "level": 25,
                                "phantomProp": { "name": "赫卡忒", "cost": 4 },
                                "fetterDetail": { "name": "雪落无声之愿" },
                                "mainProps": [
                                    { "attributeName": "暴击", "attributeValue": "22.0%" },
                                    { "attributeName": "攻击", "attributeValue": "150" }
                                ],
                                "subProps": [
                                    { "attributeName": "暴击", "attributeValue": "8.1%" },
                                    { "attributeName": "暴击伤害", "attributeValue": "15.0%" },
                                    { "attributeName": "攻击", "attributeValue": "10.9%" }
                                ]
                            },
                            null,
                            null,
                            null,
                            null
                        ]
                    }
                },
                {
                    "role": { "roleId": 999999, "roleName": "未收录新角色" },
                    "chainList": [{ "unlocked": true }],
                    "phantomData": { "equipPhantomList": [] }
                }
            ]
        }"#;

        let report = import_kurobbs_snapshot_json(&db, &archive, sample_json, false).unwrap();
        assert_eq!(report.characters_synced, 2);
        assert_eq!(report.echoes_synced, 1);
        assert!(report.unknown_metadata_count >= 1);
        assert!(report.failed_characters.is_empty());

        let roster = archive.list_character_roster(DEFAULT_UID).unwrap();
        assert_eq!(roster.len(), 2);
        let first_cid = roster
            .iter()
            .find(|r| r.equipped_echo_count == 1)
            .map(|r| r.character_id.as_str())
            .unwrap();
        let echoes = archive
            .list_equipped_echoes(DEFAULT_UID, first_cid)
            .unwrap();
        assert_eq!(echoes.len(), 1);
    }
}
