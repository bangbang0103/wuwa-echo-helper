use std::collections::HashSet;

use crate::db::GameDatabase;
use crate::ocr::parser::{
    build_main_stat, classify_stat_row, extract_cost_from_text, extract_level_from_text,
    match_character, match_echo_name, match_sonata_set, normalize_line, resolve_substat_key,
    snap_substat, split_label_and_value, MainStatClassification,
};
use crate::types::{
    BBox, CharacterProfileInfo, DetectedMainStat, DetectedSubstat, DetectedTextBox, LayoutAnchors,
    ScreenType, TextRole,
};

pub struct LayoutParseResult {
    pub screen_type: ScreenType,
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
    pub anchors: LayoutAnchors,
    pub boxes: Vec<DetectedTextBox>,
    pub correction_logs: Vec<String>,
}

struct GroupedRow {
    box_indices: Vec<usize>,
    bbox: BBox,
    text: String,
}

fn group_indices_into_rows(
    boxes: &[DetectedTextBox],
    indices: &[usize],
    line_h: f32,
) -> Vec<GroupedRow> {
    let mut sorted = indices.to_vec();
    sorted.sort_by(|&a, &b| {
        boxes[a]
            .bbox
            .cy()
            .partial_cmp(&boxes[b].bbox.cy())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let y_tol = (line_h * 0.62).max(8.0);
    let mut rows: Vec<Vec<usize>> = Vec::new();

    for idx in sorted {
        let cy = boxes[idx].bbox.cy();
        if let Some(last_row) = rows.last_mut() {
            let avg_cy: f32 =
                last_row.iter().map(|&i| boxes[i].bbox.cy()).sum::<f32>() / last_row.len() as f32;
            if (cy - avg_cy).abs() <= y_tol {
                last_row.push(idx);
                continue;
            }
        }
        rows.push(vec![idx]);
    }

    rows.into_iter()
        .map(|mut row| {
            row.sort_by(|&a, &b| {
                boxes[a]
                    .bbox
                    .x0
                    .partial_cmp(&boxes[b].bbox.x0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut union = boxes[row[0]].bbox;
            let mut texts = Vec::with_capacity(row.len());
            for &i in &row {
                union = union.union(&boxes[i].bbox);
                texts.push(boxes[i].text.as_str());
            }
            GroupedRow {
                box_indices: row,
                bbox: union,
                text: normalize_line(&texts.join(" ")),
            }
        })
        .collect()
}

/// Zero-hardcoded-coordinate semantic layout analyzer (used by DBNet fallback mode).
pub fn analyze_semantic_layout(
    db: &GameDatabase,
    mut boxes: Vec<DetectedTextBox>,
    img_w: u32,
    img_h: u32,
) -> LayoutParseResult {
    let w_f = img_w as f32;
    let h_f = img_h as f32;

    let mut cost_anchor_idx: Option<usize> = None;
    let mut overview_cost_idx: Option<usize> = None;
    let mut skill_anchor_idx: Option<usize> = None;
    let mut sonata_anchor_idx: Option<usize> = None;
    let mut equipped_anchor_idx: Option<usize> = None;
    let mut profile_title_idx: Option<usize> = None;
    let mut has_replace_or_recommend = false;
    let mut has_unequip_or_upgrade = false;

    for (i, b) in boxes.iter().enumerate() {
        let norm = normalize_line(&b.text);
        let upper = norm.to_uppercase();

        if upper.contains("COST") || upper.contains("C0ST") {
            if upper.contains('/') {
                overview_cost_idx = Some(i);
            } else {
                let has_slash_below = boxes.iter().any(|other| {
                    (other.text.contains("12/12") || other.text.contains('/'))
                        && (other.bbox.cx() - b.bbox.cx()).abs() < b.bbox.width().max(40.0) * 2.0
                        && other.bbox.y0 >= b.bbox.y0
                        && other.bbox.y0 <= b.bbox.y1 + b.bbox.height() * 2.8
                });
                if has_slash_below {
                    overview_cost_idx = Some(i);
                } else if cost_anchor_idx.is_none() {
                    cost_anchor_idx = Some(i);
                }
            }
        }
        if norm.contains("声骸技能") && skill_anchor_idx.is_none() {
            skill_anchor_idx = Some(i);
        }
        if norm.contains("合鸣效果") && sonata_anchor_idx.is_none() {
            sonata_anchor_idx = Some(i);
        }
        if (norm.contains("装配中") || norm.contains("已装备") || norm.contains("装备中"))
            && equipped_anchor_idx.is_none()
        {
            equipped_anchor_idx = Some(i);
        }
        if norm.contains("属性详情") || norm.contains("战斗风格") {
            profile_title_idx = Some(i);
        }
        if norm == "替换" || norm.contains("声骸推荐") {
            has_replace_or_recommend = true;
        }
        if norm == "卸下" || norm == "培养" || norm == "装备" || norm == "强化" {
            has_unequip_or_upgrade = true;
        }
    }

    let screen_type = if cost_anchor_idx.is_some()
        || equipped_anchor_idx.is_some()
        || (skill_anchor_idx.is_some() && has_unequip_or_upgrade)
    {
        ScreenType::EchoDetail
    } else if profile_title_idx.is_some() && skill_anchor_idx.is_none() {
        ScreenType::CharacterProfile
    } else if overview_cost_idx.is_some()
        || (skill_anchor_idx.is_some() && has_replace_or_recommend)
    {
        ScreenType::EchoOverview
    } else if skill_anchor_idx.is_some() || sonata_anchor_idx.is_some() {
        ScreenType::EchoDetail
    } else {
        ScreenType::Unknown
    };

    if screen_type == ScreenType::CharacterProfile {
        return parse_character_profile(db, boxes, profile_title_idx);
    }
    if screen_type == ScreenType::EchoOverview {
        return parse_echo_overview(
            db,
            boxes,
            overview_cost_idx,
            skill_anchor_idx,
            sonata_anchor_idx,
        );
    }

    let mut anchor_heights: Vec<f32> = Vec::new();
    for idx in [
        cost_anchor_idx,
        skill_anchor_idx,
        sonata_anchor_idx,
        equipped_anchor_idx,
    ]
    .into_iter()
    .flatten()
    {
        anchor_heights.push(boxes[idx].bbox.height());
    }
    let line_h = if !anchor_heights.is_empty() {
        anchor_heights.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        anchor_heights[anchor_heights.len() / 2].max(12.0)
    } else {
        let mut hs: Vec<f32> = boxes.iter().map(|b| b.bbox.height()).collect();
        hs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        hs.get(hs.len() / 2).copied().unwrap_or(24.0).max(12.0)
    };

    let left_anchor_xs: Vec<f32> = [cost_anchor_idx, skill_anchor_idx, sonata_anchor_idx]
        .into_iter()
        .flatten()
        .map(|i| boxes[i].bbox.x0)
        .collect();

    let card_left = if !left_anchor_xs.is_empty() {
        let min_x = left_anchor_xs.iter().copied().fold(f32::INFINITY, f32::min);
        (min_x - line_h * 2.2).max(0.0)
    } else {
        0.0
    };

    let card_top = if let Some(ci) = cost_anchor_idx {
        (boxes[ci].bbox.y0 - line_h * 4.5).max(0.0)
    } else if let Some(si) = skill_anchor_idx {
        (boxes[si].bbox.y0 - line_h * 20.0).max(0.0)
    } else {
        0.0
    };

    let card_bottom = if let Some(ei) = equipped_anchor_idx {
        (boxes[ei].bbox.y1 + line_h * 2.0).min(h_f)
    } else if let Some(si) = sonata_anchor_idx {
        (boxes[si].bbox.y1 + line_h * 11.0).min(h_f)
    } else {
        h_f
    };

    let max_expected_card_w = (line_h * 25.0).max(260.0);
    let mut detected_right = card_left + line_h * 18.0;
    for b in &boxes {
        if b.bbox.x0 >= card_left
            && b.bbox.x1 <= card_left + max_expected_card_w
            && b.bbox.cy() >= card_top
            && b.bbox.cy() <= card_bottom
            && b.bbox.x1 > detected_right
        {
            detected_right = b.bbox.x1;
        }
    }
    let card_right = (detected_right + line_h * 1.2).min(w_f);

    let card_bbox = BBox {
        x0: card_left,
        y0: card_top,
        x1: card_right,
        y1: card_bottom,
    };

    if let Some(ci) = cost_anchor_idx {
        boxes[ci].role = TextRole::CostBadge;
    }
    if let Some(si) = skill_anchor_idx {
        boxes[si].role = TextRole::AnchorSkill;
    }
    if let Some(so) = sonata_anchor_idx {
        boxes[so].role = TextRole::AnchorSonata;
    }

    let card_indices: Vec<usize> = boxes
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            b.bbox.cx() >= card_bbox.x0
                && b.bbox.cx() <= card_bbox.x1
                && b.bbox.cy() >= card_bbox.y0
                && b.bbox.cy() <= card_bbox.y1
        })
        .map(|(i, _)| i)
        .collect();

    let cost_y0 = cost_anchor_idx.map(|i| boxes[i].bbox.y0);
    let cost_y1 = cost_anchor_idx.map(|i| boxes[i].bbox.y1);
    let skill_y0 = skill_anchor_idx.map(|i| boxes[i].bbox.y0);
    let sonata_y0 = sonata_anchor_idx.map(|i| boxes[i].bbox.y0);

    let stats_top_y = cost_y1.map(|y| y + line_h * 0.25).unwrap_or(card_bbox.y0);
    let stats_bottom_y = skill_y0
        .or(sonata_y0)
        .map(|y| y - line_h * 0.25)
        .unwrap_or(card_bbox.y1);

    let header_indices: Vec<usize> = card_indices
        .iter()
        .copied()
        .filter(|&i| {
            let cy = boxes[i].bbox.cy();
            match cost_y1 {
                Some(cy1) => cy <= cy1 + line_h * 0.35,
                None => cy <= card_bbox.y0 + line_h * 4.5,
            }
        })
        .collect();

    let header_rows = group_indices_into_rows(&boxes, &header_indices, line_h);
    let mut detected_cost: Option<u8> = None;
    let mut detected_level: Option<u8> = None;
    let mut echo_name: Option<String> = None;

    for row in &header_rows {
        if let Some(c) = extract_cost_from_text(&row.text) {
            detected_cost = Some(c);
            for &i in &row.box_indices {
                boxes[i].role = TextRole::CostBadge;
            }
        }
        if let Some(lv) = extract_level_from_text(&row.text) {
            detected_level = Some(lv);
        }
        let is_above_cost = cost_y0
            .map(|cy0| row.bbox.cy() < cy0 - line_h * 0.2)
            .unwrap_or(!row.text.to_uppercase().contains("COST"));
        if is_above_cost && echo_name.is_none() {
            if let Some(name) = match_echo_name(db, &row.text) {
                echo_name = Some(name);
                for &i in &row.box_indices {
                    boxes[i].role = TextRole::EchoName;
                }
            }
        }
    }

    let stats_indices: Vec<usize> = card_indices
        .iter()
        .copied()
        .filter(|&i| {
            let cy = boxes[i].bbox.cy();
            cy > stats_top_y && cy < stats_bottom_y
        })
        .collect();

    let stats_rows = group_indices_into_rows(&boxes, &stats_indices, line_h);
    let mut main_stat: Option<DetectedMainStat> = None;
    let mut fixed_secondary: Option<String> = None;
    let mut substats: Vec<DetectedSubstat> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut correction_logs: Vec<String> = Vec::new();

    for row in &stats_rows {
        let Some((label, value, has_pct)) = split_label_and_value(&row.text) else {
            continue;
        };

        match classify_stat_row(&label, has_pct, value) {
            MainStatClassification::PrimaryMain { key, inferred_cost } => {
                if main_stat.is_none() {
                    main_stat = Some(build_main_stat(
                        key,
                        value,
                        has_pct,
                        row.text.clone(),
                        row.bbox,
                    ));
                }
                if detected_cost.is_none() {
                    detected_cost = inferred_cost;
                }
                for &i in &row.box_indices {
                    boxes[i].role = TextRole::MainStat;
                }
            }
            MainStatClassification::FixedSecondary {
                inferred_cost,
                summary,
            } => {
                if fixed_secondary.is_none() {
                    fixed_secondary = Some(summary);
                }
                if detected_cost.is_none() {
                    detected_cost = Some(inferred_cost);
                }
                for &i in &row.box_indices {
                    boxes[i].role = TextRole::FixedSecondary;
                }
            }
            MainStatClassification::SubstatCandidate => {
                if substats.len() >= 5 {
                    continue;
                }
                if let Some(sub_key) = resolve_substat_key(&label, has_pct, value) {
                    if !seen_keys.contains(sub_key) {
                        if let Some(snapped) =
                            snap_substat(db, sub_key, value, row.text.clone(), row.bbox)
                        {
                            seen_keys.insert(sub_key.to_string());
                            if let Some(note) = &snapped.correction_note {
                                correction_logs.push(format!("{} → {}", row.text, note));
                            }
                            substats.push(snapped);
                            for &i in &row.box_indices {
                                boxes[i].role = TextRole::Substat;
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(sy0) = skill_y0 {
        let skill_end = sonata_y0.unwrap_or(card_bbox.y1);
        for &i in &card_indices {
            if Some(i) == skill_anchor_idx {
                continue;
            }
            let cy = boxes[i].bbox.cy();
            if cy > sy0 && cy < skill_end {
                boxes[i].role = TextRole::SkillIgnored;
            }
        }
    }

    let mut sonata_set: Option<String> = None;
    let sonata_start_y = sonata_y0.unwrap_or(stats_bottom_y);
    for &i in &card_indices {
        if boxes[i].bbox.cy() >= sonata_start_y {
            if let Some(set_name) = match_sonata_set(db, &boxes[i].text) {
                sonata_set = Some(set_name.to_string());
                boxes[i].role = TextRole::SonataSet;
                break;
            }
        }
    }

    let mut character_id: Option<String> = None;
    let mut character_name: Option<String> = None;
    let mut character_source: Option<String> = None;
    let mut character_bbox: Option<BBox> = None;

    if let Some(ei) = equipped_anchor_idx {
        boxes[ei].role = TextRole::CharacterName;
        character_bbox = Some(boxes[ei].bbox);
        if let Some(ch) = match_character(db, &boxes[ei].text) {
            character_id = Some(ch.id.clone());
            character_name = Some(ch.name.clone());
            character_source = Some(format!("装配标签「{}」", boxes[ei].text));
        } else {
            let raw_name = normalize_line(&boxes[ei].text)
                .replace("装配中", "")
                .replace("已装备", "")
                .trim()
                .to_string();
            if !raw_name.is_empty() {
                character_name = Some(raw_name);
                character_source = Some(format!("装配标签「{}」", boxes[ei].text));
            }
        }
    }

    let final_level = detected_level.or_else(|| {
        if !substats.is_empty() {
            Some((substats.len() * 5) as u8)
        } else {
            None
        }
    });

    LayoutParseResult {
        screen_type,
        echo_name,
        cost: detected_cost,
        level: final_level,
        main_stat,
        fixed_secondary,
        substats,
        sonata_set,
        character_id,
        character_name,
        character_source,
        character_profile: None,
        anchors: LayoutAnchors {
            card_bbox: Some(card_bbox),
            cost_bbox: cost_anchor_idx.map(|i| boxes[i].bbox),
            skill_fence_bbox: skill_anchor_idx.map(|i| boxes[i].bbox),
            sonata_fence_bbox: sonata_anchor_idx.map(|i| boxes[i].bbox),
            character_bbox,
        },
        boxes,
        correction_logs,
    }
}

fn parse_character_profile(
    db: &GameDatabase,
    mut boxes: Vec<DetectedTextBox>,
    _profile_title_idx: Option<usize>,
) -> LayoutParseResult {
    let mut character_id: Option<String> = None;
    let mut character_name: Option<String> = None;
    let mut element: Option<String> = None;
    let mut level_text: Option<String> = None;
    let mut character_bbox: Option<BBox> = None;

    let lv_box = boxes
        .iter()
        .find(|b| {
            let n = normalize_line(&b.text);
            n.starts_with("Lv") || n.contains("/90") || n.contains("/80")
        })
        .map(|b| b.bbox);

    for b in boxes.iter_mut() {
        let norm = normalize_line(&b.text);
        if norm.starts_with("Lv")
            || norm.contains("Lv ")
            || norm.contains("/90")
            || norm.contains("/80")
        {
            level_text = Some(norm.clone());
        }
        for elem in ["冷凝", "热熔", "导电", "气动", "衍射", "湮灭"] {
            if norm.contains(elem) && norm.chars().count() <= 5 {
                element = Some(elem.to_string());
            }
        }
        if character_name.is_none() {
            let near_lv = lv_box
                .map(|lv| {
                    b.bbox.y1 <= lv.y0 + 10.0
                        && b.bbox.y0 >= lv.y0 - lv.height() * 6.0
                        && (b.bbox.x0 - lv.x0).abs() < lv.width() * 1.5
                })
                .unwrap_or(true);
            let not_ui_label = !norm.contains("属性")
                && !norm.contains("详情")
                && !norm.contains("培养")
                && !norm.contains("风格")
                && !norm.contains("冷却")
                && !norm.contains("冷凝")
                && !norm.contains("热熔")
                && !norm.contains("导电")
                && !norm.contains("气动")
                && !norm.contains("衍射")
                && !norm.contains("湮灭");
            if near_lv && not_ui_label && norm.chars().count() <= 5 {
                if let Some(ch) = match_character(db, &norm) {
                    character_id = Some(ch.id.clone());
                    character_name = Some(ch.name.clone());
                    element = element.or_else(|| Some(ch.element.clone()));
                    character_bbox = Some(b.bbox);
                    b.role = TextRole::CharacterName;
                }
            }
        }
    }

    let mut summary_stats: Vec<(String, String)> = Vec::new();
    let stat_indices: Vec<usize> = boxes
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            let n = normalize_line(&b.text);
            matches!(
                n.as_str(),
                "生命" | "攻击" | "防御" | "共鸣效率" | "暴击" | "暴击伤害"
            )
        })
        .map(|(i, _)| i)
        .collect();

    for idx in stat_indices {
        let label_box = &boxes[idx];
        let cy = label_box.bbox.cy();
        let lh = label_box.bbox.height().max(14.0);
        if let Some((val_idx, val_box)) = boxes
            .iter()
            .enumerate()
            .filter(|(j, other)| {
                *j != idx
                    && other.bbox.x0 > label_box.bbox.x1
                    && other.bbox.x0 < label_box.bbox.x1 + lh * 18.0
                    && (other.bbox.cy() - cy).abs() < lh * 0.85
                    && other.text.chars().any(|c| c.is_ascii_digit())
            })
            .min_by(|a, b| {
                a.1.bbox
                    .x0
                    .partial_cmp(&b.1.bbox.x0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            summary_stats.push((
                normalize_line(&label_box.text),
                normalize_line(&val_box.text),
            ));
            boxes[idx].role = TextRole::Substat;
            boxes[val_idx].role = TextRole::Substat;
        }
    }

    let profile = character_name.as_ref().map(|name| CharacterProfileInfo {
        character_id: character_id.clone(),
        character_name: name.clone(),
        element: element.clone(),
        level_text: level_text.clone(),
        summary_stats,
    });

    LayoutParseResult {
        screen_type: ScreenType::CharacterProfile,
        echo_name: None,
        cost: None,
        level: None,
        main_stat: None,
        fixed_secondary: None,
        substats: Vec::new(),
        sonata_set: None,
        character_id,
        character_name: character_name.clone(),
        character_source: character_name
            .as_ref()
            .map(|n| format!("角色属性页「{}」", n)),
        character_profile: profile,
        anchors: LayoutAnchors {
            card_bbox: None,
            cost_bbox: None,
            skill_fence_bbox: None,
            sonata_fence_bbox: None,
            character_bbox,
        },
        boxes,
        correction_logs: Vec::new(),
    }
}

fn parse_echo_overview(
    db: &GameDatabase,
    mut boxes: Vec<DetectedTextBox>,
    overview_cost_idx: Option<usize>,
    skill_anchor_idx: Option<usize>,
    sonata_anchor_idx: Option<usize>,
) -> LayoutParseResult {
    if let Some(ci) = overview_cost_idx {
        boxes[ci].role = TextRole::CostBadge;
    }
    if let Some(si) = skill_anchor_idx {
        boxes[si].role = TextRole::AnchorSkill;
    }
    if let Some(so) = sonata_anchor_idx {
        boxes[so].role = TextRole::AnchorSonata;
    }

    let mut sonata_set: Option<String> = None;
    for b in boxes.iter_mut() {
        if let Some(set_name) = match_sonata_set(db, &b.text) {
            if sonata_set.is_none() {
                sonata_set = Some(set_name.to_string());
            }
            b.role = TextRole::SonataSet;
        }
    }

    LayoutParseResult {
        screen_type: ScreenType::EchoOverview,
        echo_name: None,
        cost: None,
        level: None,
        main_stat: None,
        fixed_secondary: None,
        substats: Vec::new(),
        sonata_set,
        character_id: None,
        character_name: None,
        character_source: None,
        character_profile: None,
        anchors: LayoutAnchors {
            card_bbox: None,
            cost_bbox: overview_cost_idx.map(|i| boxes[i].bbox),
            skill_fence_bbox: skill_anchor_idx.map(|i| boxes[i].bbox),
            sonata_fence_bbox: sonata_anchor_idx.map(|i| boxes[i].bbox),
            character_bbox: None,
        },
        boxes,
        correction_logs: Vec::new(),
    }
}
