//! Unified visual design tokens — Matte Obsidian + Warm Champagne Gold.
//!
//! Design principles:
//! - Neutral warm-charcoal surface ladder (no blue-tinted "AI navy")
//! - Single signature accent: muted champagne gold (`#D6B46C`), echoing WuWa 5★ UI
//! - Quiet 1px hairlines instead of glowing neon borders
//! - Desaturated semantic & tier colors for calm, scannable density

use gpui::{rgb, rgba, Hsla};

// Surface Ladder (Matte Charcoal / Obsidian)
pub fn bg_lowest() -> Hsla { rgb(0x0C0D0F).into() }   // Sidebar rail / status bar
pub fn bg_base() -> Hsla { rgb(0x111214).into() }     // Main canvas
pub fn surface_low() -> Hsla { rgb(0x16181B).into() } // Primary cards
pub fn surface() -> Hsla { rgb(0x1C1F23).into() }     // Hover / nested strips
pub fn surface_high() -> Hsla { rgb(0x23272D).into() } // Active controls
pub fn surface_highest() -> Hsla { rgb(0x2B3038).into() }

// Translucent HUD Glass
pub fn hud_glass() -> Hsla { rgba(0x111214F0).into() }
pub fn hud_card() -> Hsla { rgba(0x181A1EE6).into() }

// Hairlines & Borders (Restrained, never neon)
pub fn border_subtle() -> Hsla { rgb(0x24272E).into() }
pub fn border_strong() -> Hsla { rgb(0x343942).into() }
pub fn border_active() -> Hsla { rgba(0xD6B46C88).into() }

// Text Hierarchy
pub fn text_primary() -> Hsla { rgb(0xECEEF2).into() }
pub fn text_secondary() -> Hsla { rgb(0xA4ACB8).into() }
pub fn text_muted() -> Hsla { rgb(0x6B727E).into() }

// Single Signature Accent (Warm Champagne Gold)
pub fn accent_gold() -> Hsla { rgb(0xD6B46C).into() }
pub fn accent_gold_soft() -> Hsla { rgba(0xD6B46C1E).into() }

// Substat Tier Scale (Desaturated & scannable)
pub fn tier_gold() -> Hsla { rgb(0xD6B46C).into() }   // 7-8 档 / 4/4
pub fn tier_purple() -> Hsla { rgb(0x9E8CC8).into() } // 5-6 档 / 3/4
pub fn tier_blue() -> Hsla { rgb(0x6B9AC4).into() }   // 4 档 / 2/4
pub fn tier_slate() -> Hsla { rgb(0x525864).into() }  // 1-3 档 / 1/4
pub fn tier_empty() -> Hsla { rgb(0x22252B).into() }  // 未点亮格

// Quiet Semantic Accents
pub fn success() -> Hsla { rgb(0x52A882).into() }
pub fn success_soft() -> Hsla { rgba(0x52A8821A).into() }
pub fn warning() -> Hsla { rgb(0xCFA055).into() }
pub fn warning_soft() -> Hsla { rgba(0xCFA0551A).into() }
pub fn danger() -> Hsla { rgb(0xC96A6A).into() }
pub fn danger_soft() -> Hsla { rgba(0xC96A6A1A).into() }

/// Returns restrained element color for WuWa attributes (冷凝 / 热熔 / 导电 / 气动 / 衍射 / 湮灭).
pub fn color_for_element(element: &str) -> Hsla {
    match element.trim() {
        "冷凝" | "Glacio" => rgb(0x6EC6E8).into(),
        "热熔" | "Fusion" => rgb(0xE57357).into(),
        "导电" | "Electro" => rgb(0xA77BE8).into(),
        "气动" | "Aero" => rgb(0x5ECFA8).into(),
        "衍射" | "Spectro" => rgb(0xE6C667).into(),
        "湮灭" | "Havoc" => rgb(0xD66491).into(),
        _ => accent_gold(),
    }
}

/// Returns pip bar color based on substat WEIGHT (higher weight = richer/stronger color).
pub fn color_for_weight(weight: f64) -> Hsla {
    if weight >= 0.85 {
        tier_gold()
    } else if weight >= 0.55 {
        tier_purple()
    } else if weight >= 0.25 {
        tier_blue()
    } else {
        tier_slate()
    }
}

/// Returns the tier bar color based on `(tier_index, total_tiers)`.
pub fn color_for_tier(tier_index: usize, total_tiers: usize) -> Hsla {
    if total_tiers <= 4 {
        match tier_index {
            4 => tier_gold(),
            3 => tier_purple(),
            2 => tier_blue(),
            _ => tier_slate(),
        }
    } else {
        match tier_index {
            7..=8 => tier_gold(),
            5..=6 => tier_purple(),
            4 => tier_blue(),
            _ => tier_slate(),
        }
    }
}

/// Returns restrained grade color (`ACE` / `SSS` / `SS` / `S` / `A` / `B` / `C`).
pub fn color_for_grade(grade: &str) -> Hsla {
    if grade.starts_with("ACE") || grade.starts_with("SSS") {
        tier_gold()
    } else if grade.starts_with("SS") || grade.starts_with('S') {
        tier_purple()
    } else if grade.starts_with('A') {
        tier_blue()
    } else if grade.starts_with('B') {
        warning()
    } else {
        danger()
    }
}
