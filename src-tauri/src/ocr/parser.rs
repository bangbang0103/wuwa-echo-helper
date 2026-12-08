use crate::db::{main_stat_label, CharacterEntry, GameDatabase};
use crate::types::{BBox, DetectedMainStat, DetectedSubstat};

pub fn normalize_line(raw: &str) -> String {
    let mut s = raw
        .replace('％', "%")
        .replace('：', ":")
        .replace('，', ",")
        .replace('。', ".")
        .replace(['｜', '|', '◆', '◇', '★', '☆', '●', '○', '✦', '✧'], " ");

    let parts: Vec<&str> = s.split_whitespace().collect();
    s = parts.join(" ");

    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for i in 0..chars.len() {
        let ch = chars[i];
        if ch == ' ' && i > 0 && i + 1 < chars.len() && is_cjk(chars[i - 1]) && is_cjk(chars[i + 1])
        {
            continue;
        }
        out.push(ch);
    }

    out = out.replace(" %", "%");
    out.trim().to_string()
}

fn is_cjk(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

pub fn strip_echo_punctuation(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !matches!(
                c,
                '·' | '•'
                    | '・'
                    | '.'
                    | ','
                    | '，'
                    | '。'
                    | '、'
                    | ' '
                    | '\t'
                    | '-'
                    | '_'
                    | ':'
                    | '：'
            )
        })
        .collect()
}

pub fn split_label_and_value(line: &str) -> Option<(String, f64, bool)> {
    let normalized = normalize_line(line);
    if normalized.is_empty() {
        return None;
    }

    let bytes = normalized.as_bytes();
    let mut end = bytes.len();
    while end > 0 && !bytes[end - 1].is_ascii_digit() {
        end -= 1;
    }
    if end == 0 {
        return None;
    }

    let mut start = end;
    let mut seen_dot = false;
    while start > 0 {
        let b = bytes[start - 1];
        if b.is_ascii_digit() {
            start -= 1;
        } else if (b == b'.' || b == b',')
            && !seen_dot
            && start >= 2
            && bytes[start - 2].is_ascii_digit()
        {
            seen_dot = true;
            start -= 1;
        } else {
            break;
        }
    }

    let num_str = normalized[start..end].replace(',', ".");
    let value: f64 = num_str.parse().ok()?;
    let rest = normalized[end..].trim();
    let has_percent = rest.starts_with('%');

    let raw_label = normalized[..start].trim();
    let label = raw_label
        .trim_start_matches(|c: char| !is_cjk(c) && !c.is_ascii_alphabetic())
        .trim()
        .to_string();

    if label.is_empty() {
        return None;
    }

    Some((label, value, has_percent))
}

pub fn resolve_substat_key(label: &str, has_percent: bool, value: f64) -> Option<&'static str> {
    let clean = strip_echo_punctuation(label).to_lowercase();
    if clean.is_empty() {
        return None;
    }

    for forbidden in ["冷凝", "热熔", "导电", "气动", "衍射", "湮灭", "治疗"] {
        if clean.contains(forbidden) {
            return None;
        }
    }

    if clean.contains("暴击伤害")
        || clean.contains("爆击伤害")
        || clean.contains("暴伤")
        || clean.contains("爆伤")
    {
        return Some("crit_dmg");
    }
    if clean.contains("暴击") || clean.contains("爆击") {
        return Some("crit_rate");
    }
    if clean.contains("普攻") || clean.contains("普通攻击") {
        return Some("basic_dmg");
    }
    if clean.contains("重击") {
        return Some("heavy_dmg");
    }
    if clean.contains("共鸣技能") || clean.contains("技能伤害") || clean.contains("技能加成")
    {
        return Some("skill_dmg");
    }
    if clean.contains("共鸣解放") || clean.contains("解放伤害") || clean.contains("解放加成")
    {
        return Some("liberation_dmg");
    }
    if clean.contains("共鸣效率") || clean.contains("充能") {
        return Some("energy_regen");
    }

    if clean.contains("攻击") {
        if clean.contains("小攻击") || clean.contains("固定攻击") {
            return Some("atk_flat");
        }
        if has_percent || clean.contains("大攻击") || value < 20.0 {
            return Some("atk_pct");
        }
        return Some("atk_flat");
    }

    if clean.contains("生命") {
        if clean.contains("小生命") || clean.contains("固定生命") {
            return Some("hp_flat");
        }
        if has_percent || clean.contains("大生命") || value < 150.0 {
            return Some("hp_pct");
        }
        return Some("hp_flat");
    }

    if clean.contains("防御") {
        if clean.contains("小防御") || clean.contains("固定防御") {
            return Some("def_flat");
        }
        if has_percent || clean.contains("大防御") || value < 25.0 {
            return Some("def_pct");
        }
        return Some("def_flat");
    }

    None
}

pub enum MainStatClassification {
    PrimaryMain {
        key: &'static str,
        inferred_cost: Option<u8>,
    },
    FixedSecondary {
        inferred_cost: u8,
        summary: String,
    },
    SubstatCandidate,
}

pub fn classify_stat_row(label: &str, has_percent: bool, value: f64) -> MainStatClassification {
    let clean = strip_echo_punctuation(label);

    if clean.contains("冷凝") {
        return MainStatClassification::PrimaryMain {
            key: "glacio_dmg",
            inferred_cost: Some(3),
        };
    }
    if clean.contains("热熔") {
        return MainStatClassification::PrimaryMain {
            key: "fusion_dmg",
            inferred_cost: Some(3),
        };
    }
    if clean.contains("导电") {
        return MainStatClassification::PrimaryMain {
            key: "electro_dmg",
            inferred_cost: Some(3),
        };
    }
    if clean.contains("气动") {
        return MainStatClassification::PrimaryMain {
            key: "aero_dmg",
            inferred_cost: Some(3),
        };
    }
    if clean.contains("衍射") {
        return MainStatClassification::PrimaryMain {
            key: "spectro_dmg",
            inferred_cost: Some(3),
        };
    }
    if clean.contains("湮灭") {
        return MainStatClassification::PrimaryMain {
            key: "havoc_dmg",
            inferred_cost: Some(3),
        };
    }
    if clean.contains("治疗") {
        return MainStatClassification::PrimaryMain {
            key: "healing_bonus",
            inferred_cost: Some(4),
        };
    }

    if !has_percent && clean.contains("生命") && value >= 700.0 {
        return MainStatClassification::FixedSecondary {
            inferred_cost: 1,
            summary: format!("生命 {}", value.round() as i64),
        };
    }
    if !has_percent && clean.contains("攻击") && (80.0..=200.0).contains(&value) {
        let inferred = if value >= 125.0 { 4 } else { 3 };
        return MainStatClassification::FixedSecondary {
            inferred_cost: inferred,
            summary: format!("攻击 {}", value.round() as i64),
        };
    }

    if has_percent {
        if (clean.contains("暴击伤害") || clean.contains("暴伤")) && (22.0..=50.0).contains(&value)
        {
            return MainStatClassification::PrimaryMain {
                key: "crit_dmg",
                inferred_cost: Some(4),
            };
        }
        if clean.contains("暴击") && !clean.contains("伤害") && (11.5..=26.0).contains(&value) {
            return MainStatClassification::PrimaryMain {
                key: "crit_rate",
                inferred_cost: Some(4),
            };
        }
        if clean.contains("共鸣效率") && (14.0..=36.0).contains(&value) {
            return MainStatClassification::PrimaryMain {
                key: "energy_regen",
                inferred_cost: Some(3),
            };
        }
        if clean.contains("攻击") && (13.0..=38.0).contains(&value) {
            let inferred = if value >= 31.5 {
                Some(4)
            } else if value >= 24.0 {
                Some(3)
            } else {
                Some(1)
            };
            return MainStatClassification::PrimaryMain {
                key: "atk_pct",
                inferred_cost: inferred,
            };
        }
        if clean.contains("生命") && (13.0..=38.0).contains(&value) {
            let inferred = if value >= 31.5 {
                Some(4)
            } else if value >= 26.0 {
                Some(3)
            } else {
                Some(1)
            };
            return MainStatClassification::PrimaryMain {
                key: "hp_pct",
                inferred_cost: inferred,
            };
        }
        if clean.contains("防御") && (15.5..=46.0).contains(&value) {
            let inferred = if value >= 39.5 {
                Some(4)
            } else if value >= 26.0 {
                Some(3)
            } else {
                Some(1)
            };
            return MainStatClassification::PrimaryMain {
                key: "def_pct",
                inferred_cost: inferred,
            };
        }
    }

    MainStatClassification::SubstatCandidate
}

pub fn snap_substat(
    db: &GameDatabase,
    key: &str,
    raw_value: f64,
    raw_text: String,
    bbox: BBox,
) -> Option<DetectedSubstat> {
    let def = db.find_substat_def(key)?;
    let max_val = *def.tiers.last()?;

    let mut normalized = raw_value;
    let mut decimal_rescued = false;

    if def.is_percent
        && raw_value > max_val * 1.45
        && raw_value / 10.0 >= def.tiers[0] * 0.7
        && raw_value / 10.0 <= max_val * 1.35
    {
        normalized = raw_value / 10.0;
        decimal_rescued = true;
    }

    let mut best_idx = 0usize;
    let mut best_diff = (def.tiers[0] - normalized).abs();
    for (idx, &t) in def.tiers.iter().enumerate().skip(1) {
        let diff = (t - normalized).abs();
        if diff < best_diff {
            best_diff = diff;
            best_idx = idx;
        }
    }

    let snapped = def.tiers[best_idx];
    let exact = (snapped - raw_value).abs() < 1e-6;
    let correction_note = if decimal_rescued {
        Some(format!("小数点补全 {}% → {:.1}%", raw_value, snapped))
    } else if !exact {
        if def.is_percent {
            Some(format!("近邻档位纠错 {}% → {:.1}%", raw_value, snapped))
        } else {
            Some(format!(
                "近邻档位纠错 {} → {}",
                raw_value,
                snapped.round() as i64
            ))
        }
    } else {
        None
    };

    Some(DetectedSubstat {
        key: def.key.clone(),
        label: def.label.clone(),
        raw_value,
        snapped_value: snapped,
        is_percent: def.is_percent,
        tier_index: best_idx + 1,
        total_tiers: def.tiers.len(),
        was_corrected: !exact,
        correction_note,
        raw_text,
        bbox,
    })
}

pub fn build_main_stat(
    key: &'static str,
    value: f64,
    is_percent: bool,
    raw_text: String,
    bbox: BBox,
) -> DetectedMainStat {
    DetectedMainStat {
        key: key.to_string(),
        label: main_stat_label(key).to_string(),
        value,
        is_percent,
        raw_text,
        bbox,
    }
}

pub fn extract_cost_from_text(text: &str) -> Option<u8> {
    let upper = text.to_uppercase();
    if upper.contains('/') {
        return None;
    }
    if upper.contains("COST") || upper.contains("C0ST") {
        for ch in upper.chars() {
            if matches!(ch, '1' | '3' | '4') {
                return Some((ch as u8) - b'0');
            }
        }
    }
    None
}

pub fn extract_level_from_text(text: &str) -> Option<u8> {
    let chars: Vec<char> = text.chars().collect();
    for i in 0..chars.len() {
        if chars[i] == '+' {
            let mut digits = String::new();
            let mut j = i + 1;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            while j < chars.len() && chars[j].is_ascii_digit() {
                digits.push(chars[j]);
                j += 1;
            }
            if let Ok(lv) = digits.parse::<u8>() {
                if lv <= 25 {
                    return Some(lv);
                }
            }
        }
    }
    None
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let m = a.len();
    let n = b.len();
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in 0..=m {
        dp[i][0] = i;
    }
    for j in 0..=n {
        dp[0][j] = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }
    dp[m][n]
}

pub fn match_character<'a>(db: &'a GameDatabase, raw: &str) -> Option<&'a CharacterEntry> {
    let cleaned = normalize_line(raw)
        .replace("装配中", "")
        .replace("已装备", "")
        .replace("装备中", "")
        .trim()
        .to_string();
    let clean_no_punct = strip_echo_punctuation(&cleaned);
    if clean_no_punct.is_empty() {
        return None;
    }

    let mut sorted: Vec<&CharacterEntry> = db.characters.iter().collect();
    sorted.sort_by_key(|c| std::cmp::Reverse(c.name.chars().count()));

    for c in &sorted {
        let cname_clean = strip_echo_punctuation(&c.name);
        if clean_no_punct.contains(&cname_clean) || cname_clean == clean_no_punct {
            return Some(c);
        }
    }

    let target_chars: Vec<char> = clean_no_punct.chars().collect();
    let mut best: Option<&'a CharacterEntry> = None;
    let mut best_dist = usize::MAX;
    for c in &sorted {
        let cname: Vec<char> = strip_echo_punctuation(&c.name).chars().collect();
        if cname.len() < 2 {
            continue;
        }
        let d = levenshtein(&target_chars, &cname);
        if d < best_dist && d <= 1 {
            best_dist = d;
            best = Some(c);
        }
    }
    best
}

pub fn match_sonata_set<'a>(db: &'a GameDatabase, text: &str) -> Option<&'a str> {
    let compact = strip_echo_punctuation(&normalize_line(text));
    if compact.is_empty() {
        return None;
    }
    for set in &db.sonata_sets {
        let s_clean = strip_echo_punctuation(&set.name);
        if compact.contains(&s_clean) {
            return Some(set.name.as_str());
        }
    }
    let target: Vec<char> = compact.chars().collect();
    let mut best: Option<&'a str> = None;
    let mut best_dist = usize::MAX;
    for set in &db.sonata_sets {
        let sc: Vec<char> = strip_echo_punctuation(&set.name).chars().collect();
        let d = levenshtein(&target, &sc);
        if d < best_dist && d <= 1 {
            best_dist = d;
            best = Some(set.name.as_str());
        }
    }
    best
}

pub fn match_echo_name(db: &GameDatabase, raw: &str) -> Option<String> {
    let cleaned = normalize_line(raw);
    let without_lv = if let Some(idx) = cleaned.find('+') {
        cleaned[..idx].trim().to_string()
    } else {
        cleaned
    };
    let no_punct = strip_echo_punctuation(&without_lv);
    if no_punct.is_empty() {
        return None;
    }

    let mut sorted: Vec<&str> = db.echoes.iter().map(|e| e.name.as_str()).collect();
    sorted.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));

    for name in &sorted {
        let candidate_clean = strip_echo_punctuation(name);
        if no_punct.contains(&candidate_clean) {
            return Some((*name).to_string());
        }
    }

    let trimmed = without_lv.trim();
    if trimmed.chars().count() >= 1 {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Extracts a 8-10 digit Wuthering Waves player UID from bottom-right watermark text
/// (e.g. `"特征码: 100123456"`, `"特征码：100123456"`, `"UID: 500123456"`).
pub fn extract_uid_from_text(raw: &str) -> Option<String> {
    let cleaned = raw.trim();
    if cleaned.is_empty() {
        return None;
    }
    let mut best: Option<String> = None;
    let mut cur = String::new();
    for ch in cleaned.chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else {
            if (8..=10).contains(&cur.len()) {
                best = Some(cur.clone());
            }
            cur.clear();
        }
    }
    if (8..=10).contains(&cur.len()) {
        best = Some(cur);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_uid_handles_watermark_formats() {
        assert_eq!(
            extract_uid_from_text("特征码: 100123456").as_deref(),
            Some("100123456")
        );
        assert_eq!(
            extract_uid_from_text("特征码：501234567").as_deref(),
            Some("501234567")
        );
        assert_eq!(
            extract_uid_from_text("UID 12345678").as_deref(),
            Some("12345678")
        );
        assert_eq!(extract_uid_from_text("12345"), None);
    }
}
