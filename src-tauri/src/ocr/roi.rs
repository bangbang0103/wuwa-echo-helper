use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use image::DynamicImage;
use serde::Deserialize;

use crate::types::{BBox, TextRole};

#[derive(Debug, Clone, Deserialize)]
pub struct RoiPreset {
    #[serde(default = "default_priority")]
    pub priority: u32,
    pub aspect_min: f32,
    pub aspect_max: f32,
    #[serde(default)]
    pub description: String,
    pub card_region: [f32; 4],
    pub echo_name: [f32; 4],
    pub cost_and_level: [f32; 4],
    pub main_stat: [f32; 4],
    pub fixed_secondary: [f32; 4],
    pub substat_1: [f32; 4],
    pub substat_2: [f32; 4],
    pub substat_3: [f32; 4],
    pub substat_4: [f32; 4],
    pub substat_5: [f32; 4],
    pub sonata_set: [f32; 4],
    #[serde(default)]
    pub sonata_set_alt: Vec<[f32; 4]>,
    #[serde(default)]
    pub sonata_icon: Option<[f32; 4]>,
    pub equipped_character: [f32; 4],
    #[serde(default)]
    pub uid_region: Option<[f32; 4]>,
}

fn default_priority() -> u32 {
    10
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoiPresetConfig {
    pub presets: BTreeMap<String, RoiPreset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoiSlot {
    EchoName,
    CostAndLevel,
    MainStat,
    FixedSecondary,
    Substat(usize),
    SonataSet,
    EquippedCharacter,
}

impl RoiSlot {
    pub fn file_tag(&self) -> String {
        match self {
            RoiSlot::EchoName => "01_echo_name".to_string(),
            RoiSlot::CostAndLevel => "02_cost_and_level".to_string(),
            RoiSlot::MainStat => "03_main_stat".to_string(),
            RoiSlot::FixedSecondary => "04_fixed_secondary".to_string(),
            RoiSlot::Substat(i) => format!("0{}_substat_{}", 4 + i, i),
            RoiSlot::SonataSet => "10_sonata_set".to_string(),
            RoiSlot::EquippedCharacter => "11_equipped_character".to_string(),
        }
    }

    pub fn text_role(&self) -> TextRole {
        match self {
            RoiSlot::EchoName => TextRole::EchoName,
            RoiSlot::CostAndLevel => TextRole::CostBadge,
            RoiSlot::MainStat => TextRole::MainStat,
            RoiSlot::FixedSecondary => TextRole::FixedSecondary,
            RoiSlot::Substat(_) => TextRole::Substat,
            RoiSlot::SonataSet => TextRole::SonataSet,
            RoiSlot::EquippedCharacter => TextRole::CharacterName,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedRoi {
    pub slot: RoiSlot,
    pub bbox: BBox,
}

impl RoiPresetConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("failed to read ROI preset config {}", path.display()))?;
        let cfg: Self = toml::from_str(&raw)
            .with_context(|| format!("failed to parse ROI preset TOML {}", path.display()))?;
        Ok(cfg)
    }

    /// Selects all presets whose `[aspect_min, aspect_max]` covers the image's aspect ratio,
    /// sorted by `priority` ascending.
    pub fn select_all_for_dimensions(&self, width: u32, height: u32) -> Vec<(&str, &RoiPreset)> {
        if width == 0 || height == 0 {
            return Vec::new();
        }
        let aspect = width as f32 / height as f32;
        let mut matched: Vec<(&str, &RoiPreset)> = self
            .presets
            .iter()
            .filter(|(_, p)| aspect >= p.aspect_min && aspect <= p.aspect_max)
            .map(|(k, v)| (k.as_str(), v))
            .collect();
        matched.sort_by_key(|(_, p)| p.priority);
        matched
    }
}

pub fn norm_to_bbox(norm: [f32; 4], img_w: u32, img_h: u32) -> BBox {
    let wf = img_w as f32;
    let hf = img_h as f32;
    let x0 = (norm[0] * wf).clamp(0.0, wf - 1.0);
    let y0 = (norm[1] * hf).clamp(0.0, hf - 1.0);
    let x1 = ((norm[0] + norm[2]) * wf).clamp(x0 + 1.0, wf);
    let y1 = ((norm[1] + norm[3]) * hf).clamp(y0 + 1.0, hf);
    BBox { x0, y0, x1, y1 }
}

pub fn build_roi_list(preset: &RoiPreset, img_w: u32, img_h: u32) -> Vec<ResolvedRoi> {
    let mut list = vec![
        ResolvedRoi {
            slot: RoiSlot::EchoName,
            bbox: norm_to_bbox(preset.echo_name, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::CostAndLevel,
            bbox: norm_to_bbox(preset.cost_and_level, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::MainStat,
            bbox: norm_to_bbox(preset.main_stat, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::FixedSecondary,
            bbox: norm_to_bbox(preset.fixed_secondary, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::Substat(1),
            bbox: norm_to_bbox(preset.substat_1, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::Substat(2),
            bbox: norm_to_bbox(preset.substat_2, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::Substat(3),
            bbox: norm_to_bbox(preset.substat_3, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::Substat(4),
            bbox: norm_to_bbox(preset.substat_4, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::Substat(5),
            bbox: norm_to_bbox(preset.substat_5, img_w, img_h),
        },
        ResolvedRoi {
            slot: RoiSlot::SonataSet,
            bbox: norm_to_bbox(preset.sonata_set, img_w, img_h),
        },
    ];
    for &alt in &preset.sonata_set_alt {
        list.push(ResolvedRoi {
            slot: RoiSlot::SonataSet,
            bbox: norm_to_bbox(alt, img_w, img_h),
        });
    }
    list.push(ResolvedRoi {
        slot: RoiSlot::EquippedCharacter,
        bbox: norm_to_bbox(preset.equipped_character, img_w, img_h),
    });
    list
}

/// Dumps each cropped ROI as a PNG into `debug_dir` so coordinates can be inspected visually.
pub fn save_debug_crops(
    img: &DynamicImage,
    preset: &RoiPreset,
    rois: &[ResolvedRoi],
    debug_dir: &Path,
) -> Result<()> {
    fs::create_dir_all(debug_dir)
        .with_context(|| format!("failed to create debug crops dir {}", debug_dir.display()))?;

    let w = img.width();
    let h = img.height();

    let card = norm_to_bbox(preset.card_region, w, h);
    save_single_crop(img, card, &debug_dir.join("00_card_region.png"))?;

    for roi in rois {
        let out_path = debug_dir.join(format!("{}.png", roi.slot.file_tag()));
        save_single_crop(img, roi.bbox, &out_path)?;
    }
    Ok(())
}

fn save_single_crop(img: &DynamicImage, bbox: BBox, path: &Path) -> Result<()> {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let x0 = (bbox.x0.floor() as i32).clamp(0, w - 1) as u32;
    let y0 = (bbox.y0.floor() as i32).clamp(0, h - 1) as u32;
    let x1 = (bbox.x1.ceil() as i32).clamp(x0 as i32 + 1, w) as u32;
    let y1 = (bbox.y1.ceil() as i32).clamp(y0 as i32 + 1, h) as u32;
    img.crop_imm(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1))
        .save(path)
        .with_context(|| format!("failed to save debug crop {}", path.display()))?;
    Ok(())
}
