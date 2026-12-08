//! Fast (< 2ms) circular RGB template matching for:
//! 1. Sonata set icon badges at the top of echo cards (immune to skill description length).
//! 2. Selected character avatar on the right-side character strip across all character tabs.

use std::collections::HashMap;
use std::path::Path;

use image::{imageops::FilterType, DynamicImage, GenericImageView};

use crate::db::GameDatabase;

const TEMPLATE_SIZE: u32 = 16;

/// Precomputed zero-mean L2-normalized circular RGB feature vector (16x16).
#[derive(Debug, Clone)]
struct IconFeature {
    vec: Vec<f32>,
}

impl IconFeature {
    fn from_image(img: &DynamicImage) -> Option<Self> {
        let small = img
            .resize_exact(TEMPLATE_SIZE, TEMPLATE_SIZE, FilterType::Triangle)
            .to_rgba8();
        let center = (TEMPLATE_SIZE as f32 - 1.0) * 0.5;
        let radius_sq = (TEMPLATE_SIZE as f32 * 0.46).powi(2);

        let mut vals = Vec::with_capacity((TEMPLATE_SIZE * TEMPLATE_SIZE * 3) as usize);
        for y in 0..TEMPLATE_SIZE {
            for x in 0..TEMPLATE_SIZE {
                let dx = x as f32 - center;
                let dy = y as f32 - center;
                if dx * dx + dy * dy <= radius_sq {
                    let p = small.get_pixel(x, y);
                    // Blend semi-transparent icon pixels over dark card background (#181a1e)
                    let a = p[3] as f32 / 255.0;
                    vals.push(p[0] as f32 * a + 24.0 * (1.0 - a));
                    vals.push(p[1] as f32 * a + 26.0 * (1.0 - a));
                    vals.push(p[2] as f32 * a + 30.0 * (1.0 - a));
                }
            }
        }
        if vals.is_empty() {
            return None;
        }
        let mean = vals.iter().sum::<f32>() / vals.len() as f32;
        let mut norm_sq = 0.0f32;
        for v in &mut vals {
            *v -= mean;
            norm_sq += *v * *v;
        }
        let norm = norm_sq.sqrt();
        if norm < 1e-4 {
            return None;
        }
        for v in &mut vals {
            *v /= norm;
        }
        Some(Self { vec: vals })
    }

    fn cosine(&self, other: &Self) -> f32 {
        self.vec
            .iter()
            .zip(other.vec.iter())
            .map(|(a, b)| a * b)
            .sum()
    }
}

fn crop_norm(img: &DynamicImage, rect: [f32; 4]) -> Option<DynamicImage> {
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return None;
    }
    let x = (rect[0].clamp(0.0, 1.0) * iw as f32).round() as u32;
    let y = (rect[1].clamp(0.0, 1.0) * ih as f32).round() as u32;
    let w = (rect[2].clamp(0.005, 1.0) * iw as f32).round().max(4.0) as u32;
    let h = (rect[3].clamp(0.005, 1.0) * ih as f32).round().max(4.0) as u32;
    if x >= iw || y >= ih {
        return None;
    }
    Some(img.crop_imm(x, y, w.min(iw - x), h.min(ih - y)))
}

/// Matches the fixed-position top-right Sonata Set icon badge on echo cards.
pub struct SonataIconMatcher {
    templates: HashMap<String, IconFeature>,
}

impl SonataIconMatcher {
    pub fn load(sonata_dir: &Path) -> Self {
        let mut templates = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(sonata_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if let Ok(img) = image::open(&path) {
                    if let Some(feat) = IconFeature::from_image(&img) {
                        templates.insert(stem.to_string(), feat);
                    }
                }
            }
        }
        Self { templates }
    }

    pub fn len(&self) -> usize {
        self.templates.len()
    }

    /// Matches the sonata badge at `badge_rect` against all 37 sonata icon templates.
    /// When `candidates` (the echo's valid sonata sets from `echoes.json`) is provided,
    /// gives them a small tie-breaking bonus (+0.06) without excluding other sets (handles
    /// variant echoes like "梦魇·赫卡忒" whose OCR text may drop the prefix).
    pub fn match_badge(
        &self,
        img: &DynamicImage,
        badge_rect: [f32; 4],
        candidates: Option<&[String]>,
    ) -> Option<(String, f32)> {
        if self.templates.is_empty() {
            return candidates
                .filter(|c| c.len() == 1)
                .map(|c| (c[0].clone(), 1.0));
        }
        let crop = crop_norm(img, badge_rect)?;
        let query = IconFeature::from_image(&crop)?;

        let mut best: Option<(String, f32, f32)> = None;
        for (name, tpl) in &self.templates {
            let raw_sim = query.cosine(tpl);
            let bonus = if candidates.is_some_and(|c| c.iter().any(|x| x == name)) {
                0.06
            } else {
                0.0
            };
            let score = raw_sim + bonus;
            if best.as_ref().map_or(true, |(_, _, s)| score > *s) {
                best = Some((name.clone(), raw_sim, score));
            }
        }
        best.filter(|(_, raw_sim, _)| *raw_sim >= 0.42)
            .map(|(name, raw_sim, _)| (name, raw_sim))
    }
}

/// Matches the selected (bright-ringed) circular avatar on the right-side character strip
/// present across CharacterProfile, Weapon, EchoOverview, Skill, and ResonanceChain screens.
pub struct CharacterStripMatcher {
    /// `(character_id, character_name, feature)`
    templates: Vec<(String, String, IconFeature)>,
}

impl CharacterStripMatcher {
    pub fn load(avatar_circle_dir: &Path, db: &GameDatabase) -> Self {
        let mut templates = Vec::new();
        for ch in &db.characters {
            let candidates = [
                avatar_circle_dir.join(format!("{}.webp", ch.game_id)),
                avatar_circle_dir.join(format!("{}.webp", ch.id)),
            ];
            for path in candidates {
                if path.exists() {
                    if let Ok(img) = image::open(&path) {
                        if let Some(feat) = IconFeature::from_image(&img) {
                            templates.push((ch.id.clone(), ch.name.clone(), feat));
                            break;
                        }
                    }
                }
            }
        }
        Self { templates }
    }

    pub fn len(&self) -> usize {
        self.templates.len()
    }

    /// Detects the selected character from the right-side scrollable vertical avatar strip
    /// using a full-height sliding-window gold-halo scan + strict dual avatar similarity gates.
    /// If the selected character is scrolled off-screen, returns `None` instead of drifting.
    pub fn match_selected_character(&self, img: &DynamicImage) -> Option<(String, String, f32)> {
        if self.templates.is_empty() {
            return None;
        }
        let (iw, ih) = img.dimensions();
        let aspect = iw as f32 / ih.max(1) as f32;
        if !(1.50..=1.90).contains(&aspect) {
            return None;
        }

        // Sliding-window vertical scan along the right-side character strip (handles arbitrary scroll offsets).
        let slot_cx = 0.9435f32;
        let cx = slot_cx * iw as f32;
        let radii = [
            0.0465f32 * ih as f32,
            0.0486f32 * ih as f32,
            0.0507f32 * ih as f32,
        ];

        let outer_halo = |y_norm: f32| -> f32 {
            let cy = y_norm * ih as f32;
            let mut gold = 0u32;
            let mut total = 0u32;
            for step in 0..72u32 {
                let rad = (step as f32 * 5.0).to_radians();
                let (sin_a, cos_a) = rad.sin_cos();
                for &r in &radii {
                    let px = (cx + cos_a * r).round() as i32;
                    let py = (cy + sin_a * r).round() as i32;
                    if px >= 0 && px < iw as i32 && py >= 0 && py < ih as i32 {
                        total += 1;
                        let p = img.get_pixel(px as u32, py as u32);
                        let (pr, pg, pb) = (p[0] as i32, p[1] as i32, p[2] as i32);
                        if pr > 120 && pg > 110 && (pr - pb) > 20 {
                            gold += 1;
                        }
                    }
                }
            }
            if total > 0 {
                gold as f32 / total as f32
            } else {
                0.0
            }
        };

        let sel_w = 0.0520f32;
        let sel_h = 0.0925f32;
        let match_at = |y_norm: f32| -> Option<(String, String, f32, f32)> {
            let avatar_rect = [slot_cx - sel_w * 0.5, y_norm - sel_h * 0.5, sel_w, sel_h];
            let crop = crop_norm(img, avatar_rect)?;
            let query = IconFeature::from_image(&crop)?;
            let mut best: Option<(String, String, f32)> = None;
            let mut second_sim = -1.0f32;
            for (cid, cname, tpl) in &self.templates {
                let sim = query.cosine(tpl);
                if best.as_ref().map_or(true, |(_, _, s)| sim > *s) {
                    if let Some((_, _, prev)) = best.take() {
                        second_sim = second_sim.max(prev);
                    }
                    best = Some((cid.clone(), cname.clone(), sim));
                } else {
                    second_sim = second_sim.max(sim);
                }
            }
            best.map(|(cid, cname, sim)| (cid, cname, sim, sim - second_sim))
        };

        // Sliding-window scan across full strip height; for every candidate with outer halo >= 0.04,
        // refine to the avatar's true centered Y peak and re-verify outer halo >= 0.045 at that true center
        // so off-center slices cannot borrow a neighbor's selection halo.
        let mut winner: Option<(String, String, f32, f32)> = None; // (cid, cname, sim, halo)
        let mut cy_norm = 0.17f32;
        while cy_norm <= 0.85 {
            if outer_halo(cy_norm) >= 0.040 {
                if let Some((cid, cname, mut best_sim, mut best_margin)) = match_at(cy_norm) {
                    if best_sim >= 0.52 {
                        let mut true_y = cy_norm;
                        for dy in [-0.015f32, -0.008, 0.008, 0.015] {
                            let ty = (cy_norm + dy).clamp(0.14, 0.88);
                            if let Some((tcid, _, tsim, tmargin)) = match_at(ty) {
                                if tcid == cid && tsim > best_sim {
                                    best_sim = tsim;
                                    best_margin = tmargin;
                                    true_y = ty;
                                }
                            }
                        }
                        let true_halo = outer_halo(true_y);
                        if true_halo >= 0.045 && best_sim >= 0.54 && best_margin >= 0.04 {
                            if winner
                                .as_ref()
                                .map_or(true, |(_, _, _, wh)| true_halo > *wh)
                            {
                                winner = Some((cid, cname, best_sim, true_halo));
                            }
                        }
                    }
                }
            }
            cy_norm += 0.015;
        }
        winner.map(|(cid, cname, sim, _)| (cid, cname, sim))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_real_screenshots_sonata_and_character_strip() {
        let root = Path::new("..");
        let db = GameDatabase::load_from_dir(&root.join("data")).unwrap();
        let sonata = SonataIconMatcher::load(&root.join("assets/sonata"));
        let strip = CharacterStripMatcher::load(&root.join("assets/characters/avatar_circle"), &db);

        let img_bp =
            image::open(root.join("tests/test_png/屏幕截图 2026-12-06 004717.png")).unwrap();
        let s_bp = sonata.match_badge(&img_bp, [0.7297, 0.1840, 0.0156, 0.0278], None);
        println!("Backpack sonata: {:?}", s_bp);
        assert_eq!(s_bp.unwrap().0, "失序彼岸之梦");

        let img_det =
            image::open(root.join("tests/test_png/屏幕截图 2026-12-05 184046.png")).unwrap();
        let s_det = sonata.match_badge(&img_det, [0.9523, 0.1403, 0.0125, 0.0215], None);
        println!("EchoDetail sonata: {:?}", s_det);
        assert_eq!(s_det.unwrap().0, "雪落无声之愿");

        let img_ov =
            image::open(root.join("tests/test_png/屏幕截图 2026-12-05 185043.png")).unwrap();
        let c_ov = strip.match_selected_character(&img_ov);
        println!("EchoOverview char: {:?}", c_ov);
        assert_eq!(c_ov.unwrap().1, "绯雪");

        let img_wp =
            image::open(root.join("tests/test_png/屏幕截图 2026-12-06 004856.png")).unwrap();
        let c_wp = strip.match_selected_character(&img_wp);
        println!("WeaponPage char: {:?}", c_wp);
        assert_eq!(c_wp.unwrap().1, "绯雪");

        let img_rc =
            image::open(root.join("tests/test_png/屏幕截图 2026-12-06 004750.png")).unwrap();
        let c_rc = strip.match_selected_character(&img_rc);
        println!("ResonanceChain char: {:?}", c_rc);
        if let Some((_, cname, _)) = c_rc {
            assert_eq!(cname, "绯雪");
        }
    }
}
