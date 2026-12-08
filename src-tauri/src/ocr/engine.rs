use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use image::DynamicImage;
use ort::environment::Environment;
use ort::session::Session;

use crate::db::GameDatabase;
use crate::ocr::det::{run_dbnet_detect, DbNetConfig};
use crate::ocr::icon_match::{CharacterStripMatcher, SonataIconMatcher};
use crate::ocr::layout::analyze_semantic_layout;
use crate::ocr::parser::{
    build_main_stat, classify_stat_row, extract_cost_from_text, extract_level_from_text,
    extract_uid_from_text, match_character, match_echo_name, match_sonata_set, normalize_line,
    resolve_substat_key, snap_substat, split_label_and_value, MainStatClassification,
};
use crate::ocr::rec::{load_charset, run_svtr_rec_batch};
use crate::ocr::roi::{build_roi_list, norm_to_bbox, save_debug_crops, RoiPresetConfig, RoiSlot};
use crate::types::{
    DetectedMainStat, DetectedSubstat, DetectedTextBox, DetectionResponse, LayoutAnchors,
    ResonanceChainInfo, ScreenType, TextRole, TimingBreakdown, WeaponPageInfo,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrMode {
    /// Primary: pure ROI crop + SVTR. Automatically falls back to DBNet + SVTR if ROI yields insufficient data.
    Auto,
    /// Pure ROI crop + SVTR only (never loads or runs DBNet).
    RoiOnly,
    /// Full-frame DBNet text detection + SVTR recognition.
    DbNetFallback,
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub models_dir: PathBuf,
    pub roi_config_path: PathBuf,
    pub mode: OcrMode,
    pub intra_threads: usize,
    pub debug_crops_dir: Option<PathBuf>,
}

pub struct EchoOcrEngine {
    db: Arc<GameDatabase>,
    cfg: EngineConfig,
    ort_env: Environment,
    roi_presets: Option<RoiPresetConfig>,
    rec_session: Session,
    det_session: Option<Session>,
    charset: Vec<String>,
    det_cfg: DbNetConfig,
    sonata_matcher: SonataIconMatcher,
    char_strip_matcher: CharacterStripMatcher,
}

impl EchoOcrEngine {
    pub fn load(db: Arc<GameDatabase>, cfg: EngineConfig) -> Result<Self> {
        let rec_path = cfg.models_dir.join("ch_PP-OCRv4_rec_infer.onnx");
        let keys_path = cfg.models_dir.join("ppocr_keys_v1.txt");

        let ort_env = Self::init_ort_env(&cfg.models_dir)?;

        let rec_session = Session::builder(&ort_env)
            .map_err(|e| anyhow::anyhow!("failed to init ort session builder for rec: {e}"))?
            .with_intra_threads(cfg.intra_threads)
            .map_err(|e| anyhow::anyhow!("failed to configure rec intra threads: {e}"))?
            .commit_from_file(&rec_path)
            .map_err(|e| {
                anyhow::anyhow!("failed to load Rec ONNX model {}: {e}", rec_path.display())
            })?;

        let charset = load_charset(&keys_path)?;

        let roi_presets = if cfg.roi_config_path.exists() {
            Some(RoiPresetConfig::load(&cfg.roi_config_path)?)
        } else {
            None
        };

        let det_session = if cfg.mode == OcrMode::DbNetFallback {
            Some(Self::load_det_session(
                &ort_env,
                &cfg.models_dir,
                cfg.intra_threads,
            )?)
        } else {
            None
        };

        let sonata_matcher = SonataIconMatcher::load(Path::new("assets/sonata"));
        let char_strip_matcher =
            CharacterStripMatcher::load(Path::new("assets/characters/avatar_circle"), &db);
        crate::logging::log_info(
            "ocr",
            &format!(
                "loaded icon matchers: sonata_icons={} char_avatars={}",
                sonata_matcher.len(),
                char_strip_matcher.len()
            ),
        );

        Ok(Self {
            db,
            cfg,
            ort_env,
            roi_presets,
            rec_session,
            det_session,
            charset,
            det_cfg: DbNetConfig::default(),
            sonata_matcher,
            char_strip_matcher,
        })
    }

    fn init_ort_env(models_dir: &Path) -> Result<Environment> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(env_path) = std::env::var("ORT_DYLIB_PATH") {
            candidates.push(PathBuf::from(env_path));
        }
        #[cfg(target_os = "macos")]
        {
            candidates.push(models_dir.join("libonnxruntime.dylib"));
            candidates.push(PathBuf::from("/opt/homebrew/lib/libonnxruntime.dylib"));
            candidates.push(PathBuf::from("/usr/local/lib/libonnxruntime.dylib"));
        }
        #[cfg(target_os = "windows")]
        {
            candidates.push(models_dir.join("onnxruntime.dll"));
        }
        #[cfg(target_os = "linux")]
        {
            candidates.push(models_dir.join("libonnxruntime.so"));
            candidates.push(PathBuf::from("/usr/lib/libonnxruntime.so"));
            candidates.push(PathBuf::from("/usr/local/lib/libonnxruntime.so"));
        }

        for path in candidates {
            if path.exists() {
                return ort::init_from(&path)
                    .map_err(|e| anyhow::anyhow!("failed to load {}: {e}", path.display()))?
                    .with_name("wuwa-echo-scorer")
                    .build()
                    .map_err(|e| anyhow::anyhow!("failed to init ort environment: {e}"));
            }
        }

        ort::init()
            .with_name("wuwa-echo-scorer")
            .build()
            .map_err(|e| anyhow::anyhow!("failed to init ort environment: {e}"))
    }

    fn load_det_session(
        ort_env: &Environment,
        models_dir: &Path,
        intra_threads: usize,
    ) -> Result<Session> {
        let det_path = models_dir.join("ch_PP-OCRv4_det_infer.onnx");
        Session::builder(ort_env)
            .map_err(|e| anyhow::anyhow!("failed to init ort session builder for det: {e}"))?
            .with_intra_threads(intra_threads)
            .map_err(|e| anyhow::anyhow!("failed to configure det intra threads: {e}"))?
            .commit_from_file(&det_path)
            .map_err(|e| {
                anyhow::anyhow!("failed to load Det ONNX model {}: {e}", det_path.display())
            })
    }

    pub fn db(&self) -> &GameDatabase {
        &self.db
    }

    pub fn detect_image_file(&mut self, image_path: &Path) -> Result<DetectionResponse> {
        let total_start = Instant::now();
        let decode_start = Instant::now();
        let img = image::open(image_path)
            .with_context(|| format!("failed to open image {}", image_path.display()))?;
        let decode_ms = decode_start.elapsed().as_millis() as u64;

        self.detect_image(&img, decode_ms, total_start)
    }

    pub fn detect_image(
        &mut self,
        img: &DynamicImage,
        decode_ms: u64,
        total_start: Instant,
    ) -> Result<DetectionResponse> {
        let mut res = match self.cfg.mode {
            OcrMode::RoiOnly => self.run_roi_svtr_pipeline(img, decode_ms, total_start)?,
            OcrMode::DbNetFallback => self.run_dbnet_svtr_pipeline(img, decode_ms, total_start)?,
            OcrMode::Auto => {
                // Primary: try pure ROI crop + SVTR (including fast top-left page anchor probe)
                let roi_attempt = self.run_roi_svtr_pipeline(img, decode_ms, total_start);
                if let Ok(roi_res) = roi_attempt {
                    if matches!(
                        roi_res.screen_type,
                        ScreenType::WeaponPage | ScreenType::ResonanceChainPage
                    ) || (roi_res.main_stat.is_some() && roi_res.fixed_secondary.is_some())
                    {
                        roi_res
                    } else {
                        self.run_dbnet_svtr_pipeline(img, decode_ms, total_start)?
                    }
                } else {
                    self.run_dbnet_svtr_pipeline(img, decode_ms, total_start)?
                }
            }
        };

        if res.uid.is_none()
            && (res.screen_type != ScreenType::Unknown || res.character_name.is_some())
        {
            res.uid = self.probe_bottom_right_uid(img, &res);
        }

        let extra_diag = if res.screen_type == ScreenType::Unknown {
            let thumb = img.thumbnail_exact(32, 18).to_luma8();
            let mean_luma = if thumb.is_empty() {
                0.0
            } else {
                thumb.as_raw().iter().map(|&v| v as f32).sum::<f32>() / thumb.len() as f32
            };
            let samples: Vec<&str> = res
                .boxes
                .iter()
                .map(|b| b.text.trim())
                .filter(|t| !t.is_empty())
                .take(6)
                .collect();
            format!(
                " boxes={} luma={:.0} sample={:?}",
                res.boxes.len(),
                mean_luma,
                samples
            )
        } else {
            String::new()
        };

        crate::logging::log_info(
            "ocr",
            &format!(
                "pipeline={} size={}x{} aspect={:.2} screen={:?} uid={} char={} echo={} subs={} total_ms={}{}",
                res.pipeline_used,
                res.image_width,
                res.image_height,
                res.aspect_ratio,
                res.screen_type,
                res.uid.as_deref().unwrap_or("-"),
                res.character_name.as_deref().unwrap_or("-"),
                res.echo_name.as_deref().unwrap_or("-"),
                res.substats.len(),
                res.timing.total_ms,
                extra_diag
            ),
        );

        Ok(res)
    }

    fn probe_bottom_right_uid(
        &mut self,
        img: &DynamicImage,
        res: &DetectionResponse,
    ) -> Option<String> {
        let w = img.width();
        let h = img.height();
        if w == 0 || h == 0 {
            return None;
        }
        // 1. Check existing DBNet boxes in bottom-right corner
        for b in &res.boxes {
            if b.bbox.y0 > h as f32 * 0.90 && b.bbox.x0 > w as f32 * 0.75 {
                if let Some(uid) = extract_uid_from_text(&b.text) {
                    return Some(uid);
                }
            }
        }
        // 2. Fast single-crop SVTR probe on bottom-right UID watermark region
        let norm = self
            .roi_presets
            .as_ref()
            .and_then(|cfg| cfg.select_all_for_dimensions(w, h).into_iter().next())
            .and_then(|(_, p)| p.uid_region)
            .unwrap_or([0.835, 0.955, 0.160, 0.042]);
        let uid_box = norm_to_bbox(norm, w, h);
        if let Ok(recs) =
            run_svtr_rec_batch(&mut self.rec_session, img, &[uid_box], &self.charset, 1)
        {
            if let Some(first) = recs.first() {
                if let Some(uid) = extract_uid_from_text(&first.text) {
                    return Some(uid);
                }
            }
        }
        None
    }

    fn run_roi_svtr_pipeline(
        &mut self,
        img: &DynamicImage,
        decode_ms: u64,
        total_start: Instant,
    ) -> Result<DetectionResponse> {
        let img_w = img.width();
        let img_h = img.height();
        let aspect = img_w as f32 / img_h.max(1) as f32;

        let presets = self
            .roi_presets
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("ROI preset config not loaded"))?;
        let matched_presets: Vec<(String, crate::ocr::roi::RoiPreset)> = presets
            .select_all_for_dimensions(img_w, img_h)
            .into_iter()
            .map(|(n, p)| (n.to_string(), p.clone()))
            .collect();
        if matched_presets.is_empty() {
            anyhow::bail!(
                "no ROI preset matches image {}x{} (aspect {:.2})",
                img_w,
                img_h,
                aspect
            );
        }

        // Stage 1: Single batched pre-probe (top-left title + CharacterProfile name + each preset's main_stat).
        // Avoids running 3x13=39 crops on non-echo screens and detects character switches in ~45-65ms.
        let mut preferred_preset: Option<&'static str> = None;
        let mut probed_char: Option<(String, String)> = None;
        let mut selected_idx: Option<usize> = None;

        if (1.50..=1.90).contains(&aspect) {
            let mut probe_boxes = Vec::with_capacity(4);
            let mut probe_preset_indices = Vec::with_capacity(2);
            probe_boxes.push(norm_to_bbox([0.050, 0.046, 0.115, 0.036], img_w, img_h));
            probe_boxes.push(norm_to_bbox([0.102, 0.180, 0.145, 0.042], img_w, img_h));
            for (idx, (name, p)) in matched_presets.iter().enumerate() {
                if !name.starts_with("echo_enhance_") {
                    probe_boxes.push(norm_to_bbox(p.main_stat, img_w, img_h));
                    probe_preset_indices.push(idx);
                }
            }

            if let Ok(recs) =
                run_svtr_rec_batch(&mut self.rec_session, img, &probe_boxes, &self.charset, 4)
            {
                if let Some(title_rec) = recs.first() {
                    let title = normalize_line(&title_rec.text);
                    if title.contains("共鸣链") {
                        let mut rc = self.run_resonance_chain_probe(img, decode_ms, total_start);
                        if rc.character_name.is_none() {
                            if let Some((cid, cname, _)) =
                                self.char_strip_matcher.match_selected_character(img)
                            {
                                rc.character_id = Some(cid);
                                rc.character_name = Some(cname);
                            }
                        }
                        return Ok(rc);
                    }
                    if title == "武器" || title.starts_with("武器") {
                        let mut wp = self.run_weapon_page_roi(img, decode_ms, total_start)?;
                        if wp.character_name.is_none() {
                            if let Some((cid, cname, _)) =
                                self.char_strip_matcher.match_selected_character(img)
                            {
                                wp.character_id = Some(cid);
                                wp.character_name = Some(cname);
                            }
                        }
                        return Ok(wp);
                    }
                    if title.contains("声骸强化") {
                        preferred_preset = Some("echo_enhance_");
                    } else if title.contains("声骸") && title.contains('/') {
                        preferred_preset = Some("backpack_echo_");
                    }
                }

                if let Some(char_rec) = recs.get(1) {
                    let norm = normalize_line(&char_rec.text);
                    if let Some(ch) = match_character(&self.db, &norm) {
                        probed_char = Some((ch.id.clone(), ch.name.clone()));
                    }
                }

                // Prefer the preset whose title anchor matched, otherwise first non-enhance preset whose main_stat parses cleanly.
                if let Some(pref) = preferred_preset {
                    selected_idx = matched_presets
                        .iter()
                        .position(|(n, _)| n.starts_with(pref));
                }
                if selected_idx.is_none() {
                    for (probe_i, rec) in recs.iter().skip(2).enumerate() {
                        let norm = normalize_line(&rec.text);
                        if let Some((label, value, has_pct)) = split_label_and_value(&norm) {
                            if matches!(
                                classify_stat_row(&label, has_pct, value),
                                MainStatClassification::PrimaryMain { .. }
                            ) {
                                selected_idx = probe_preset_indices.get(probe_i).copied();
                                break;
                            }
                        }
                    }
                }

                // Fast exit for non-echo screens (CharacterProfile, EchoOverview, Skill, Open World)
                if selected_idx.is_none() {
                    if probed_char.is_none() {
                        if let Some((cid, cname, _)) =
                            self.char_strip_matcher.match_selected_character(img)
                        {
                            probed_char = Some((cid, cname));
                        }
                    }
                    let total_ms = total_start.elapsed().as_millis() as u64;
                    let (screen_type, character_id, character_name, character_source) =
                        if let Some((cid, cname)) = probed_char {
                            (
                                ScreenType::CharacterProfile,
                                Some(cid),
                                Some(cname),
                                Some("角色属性页 / 右侧选中头像".to_string()),
                            )
                        } else {
                            (ScreenType::Unknown, None, None, None)
                        };
                    return Ok(DetectionResponse {
                        ok: true,
                        engine: "Rust + ort + PP-OCRv4 (Fast Pre-Probe + SVTR)".to_string(),
                        pipeline_used: "roi+svtr (pre_probe)".to_string(),
                        image_width: img_w,
                        image_height: img_h,
                        aspect_ratio: (img_w as f32 / img_h.max(1) as f32 * 100.0).round() / 100.0,
                        screen_type,
                        uid: None,
                        echo_name: None,
                        cost: None,
                        level: None,
                        main_stat: None,
                        fixed_secondary: None,
                        substats: Vec::new(),
                        sonata_set: None,
                        character_id,
                        character_name,
                        character_source,
                        character_profile: None,
                        weapon_info: None,
                        resonance_chain: None,
                        anchors: LayoutAnchors::default(),
                        boxes: Vec::new(),
                        correction_logs: Vec::new(),
                        timing: TimingBreakdown {
                            decode_ms,
                            det_ms: 0,
                            rec_ms: total_ms.saturating_sub(decode_ms),
                            layout_parse_ms: 0,
                            total_ms,
                        },
                    });
                }
            }
        }

        // Stage 2: Run ONLY the single matched echo preset.
        let mut out = if let Some(idx) = selected_idx {
            let (preset_name, preset) = &matched_presets[idx];
            self.run_single_roi_preset(img, preset_name, preset, decode_ms, total_start)?
        } else {
            let mut last_res: Option<DetectionResponse> = None;
            for (preset_name, preset) in &matched_presets {
                let res =
                    self.run_single_roi_preset(img, preset_name, preset, decode_ms, total_start)?;
                if res.main_stat.is_some() && res.fixed_secondary.is_some() {
                    last_res = Some(res);
                    break;
                }
                last_res = Some(res);
            }
            last_res.expect("at least one matched preset")
        };

        if out.character_name.is_none() {
            if let Some((cid, cname)) = probed_char {
                out.character_id = Some(cid);
                out.character_name = Some(cname);
            }
        }
        Ok(out)
    }

    fn run_resonance_chain_probe(
        &self,
        img: &DynamicImage,
        decode_ms: u64,
        total_start: Instant,
    ) -> DetectionResponse {
        let rgb = img.to_rgb8();
        let w = rgb.width() as i32;
        let h = rgb.height() as i32;
        // Fixed 16:9 normalized centers of the 6 resonance chain nodes (S1 bottom-left -> S6 top-right)
        let nodes: [(f32, f32); 6] = [
            (0.493, 0.896),
            (0.597, 0.858),
            (0.682, 0.761),
            (0.749, 0.625),
            (0.790, 0.466),
            (0.802, 0.258),
        ];
        let rad = ((h as f32) * 0.019).round() as i32;
        let step = (rad / 7).max(2);
        let mut scores = Vec::with_capacity(6);
        let mut activated: u8 = 0;

        for (nx, ny) in nodes {
            let cx = (nx * w as f32) as i32;
            let cy = (ny * h as f32) as i32;
            let mut gold = 0u32;
            let mut total = 0u32;
            let mut dy = -rad;
            while dy <= rad {
                let mut dx = -rad;
                while dx <= rad {
                    let x = (cx + dx).clamp(0, w - 1) as u32;
                    let y = (cy + dy).clamp(0, h - 1) as u32;
                    let p = rgb.get_pixel(x, y);
                    let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
                    total += 1;
                    if r >= 180 && g >= 155 && (r - b) >= 45 && (g - b) >= 25 {
                        gold += 1;
                    }
                    dx += step;
                }
                dy += step;
            }
            let ratio = gold as f32 / total.max(1) as f32;
            scores.push((ratio * 1000.0).round() / 1000.0);
            if ratio >= 0.20 {
                activated += 1;
            }
        }

        let total_ms = total_start.elapsed().as_millis() as u64;
        DetectionResponse {
            ok: true,
            engine: "Rust + Anchor Probe (Resonance Chain Gold-Node Detector)".to_string(),
            pipeline_used: "roi+color_probe (resonance_chain_16_9)".to_string(),
            image_width: img.width(),
            image_height: img.height(),
            aspect_ratio: (img.width() as f32 / img.height().max(1) as f32 * 100.0).round() / 100.0,
            screen_type: ScreenType::ResonanceChainPage,
            uid: None,
            echo_name: None,
            cost: None,
            level: None,
            main_stat: None,
            fixed_secondary: None,
            substats: Vec::new(),
            sonata_set: None,
            character_id: None,
            character_name: None,
            character_source: None,
            character_profile: None,
            weapon_info: None,
            resonance_chain: Some(ResonanceChainInfo {
                activated_nodes: activated,
                node_gold_scores: scores,
            }),
            anchors: LayoutAnchors::default(),
            boxes: Vec::new(),
            correction_logs: Vec::new(),
            timing: TimingBreakdown {
                decode_ms,
                det_ms: 0,
                rec_ms: 0,
                layout_parse_ms: 1,
                total_ms,
            },
        }
    }

    fn run_weapon_page_roi(
        &mut self,
        img: &DynamicImage,
        decode_ms: u64,
        total_start: Instant,
    ) -> Result<DetectionResponse> {
        let w = img.width();
        let h = img.height();
        let name_box = norm_to_bbox([0.105, 0.184, 0.190, 0.036], w, h);
        let lv_box = norm_to_bbox([0.105, 0.242, 0.110, 0.030], w, h);
        let rank_box = norm_to_bbox([0.105, 0.397, 0.180, 0.030], w, h);

        let rec_start = Instant::now();
        let recs = run_svtr_rec_batch(
            &mut self.rec_session,
            img,
            &[name_box, lv_box, rank_box],
            &self.charset,
            3,
        )?;
        let rec_ms = rec_start.elapsed().as_millis() as u64;

        let raw_name = normalize_line(&recs[0].text);
        let raw_lv = normalize_line(&recs[1].text);
        let raw_rank = normalize_line(&recs[2].text);

        let matched_weapon = self
            .db
            .weapons
            .iter()
            .find(|wp| raw_name.contains(&wp.name) || wp.name == raw_name);
        let weapon_name = matched_weapon
            .map(|wp| wp.name.clone())
            .unwrap_or_else(|| raw_name.clone());
        let weapon_id = matched_weapon.map(|wp| wp.id.clone());

        let refinement_rank = raw_rank
            .chars()
            .find(|c| matches!(c, '1'..='5'))
            .map(|c| (c as u8) - b'0');

        let total_ms = total_start.elapsed().as_millis() as u64;
        Ok(DetectionResponse {
            ok: true,
            engine: "Rust + ort + PP-OCRv4 (Pure ROI Crop + SVTR)".to_string(),
            pipeline_used: "roi+svtr (weapon_page_16_9)".to_string(),
            image_width: w,
            image_height: h,
            aspect_ratio: (w as f32 / h.max(1) as f32 * 100.0).round() / 100.0,
            screen_type: ScreenType::WeaponPage,
            uid: None,
            echo_name: None,
            cost: None,
            level: None,
            main_stat: None,
            fixed_secondary: None,
            substats: Vec::new(),
            sonata_set: None,
            character_id: None,
            character_name: None,
            character_source: None,
            character_profile: None,
            weapon_info: Some(WeaponPageInfo {
                weapon_id,
                weapon_name,
                level_text: if raw_lv.is_empty() {
                    None
                } else {
                    Some(raw_lv)
                },
                refinement_rank,
            }),
            resonance_chain: None,
            anchors: LayoutAnchors::default(),
            boxes: Vec::new(),
            correction_logs: Vec::new(),
            timing: TimingBreakdown {
                decode_ms,
                det_ms: 0,
                rec_ms,
                layout_parse_ms: 0,
                total_ms,
            },
        })
    }

    fn run_single_roi_preset(
        &mut self,
        img: &DynamicImage,
        preset_name: &str,
        preset: &crate::ocr::roi::RoiPreset,
        decode_ms: u64,
        total_start: Instant,
    ) -> Result<DetectionResponse> {
        let img_w = img.width();
        let img_h = img.height();

        let rois = build_roi_list(preset, img_w, img_h);
        if let Some(debug_dir) = &self.cfg.debug_crops_dir {
            save_debug_crops(img, preset, &rois, debug_dir)?;
        }

        let rec_start = Instant::now();
        let bboxes: Vec<_> = rois.iter().map(|r| r.bbox).collect();
        let rec_outputs =
            run_svtr_rec_batch(&mut self.rec_session, img, &bboxes, &self.charset, 4)?;
        let rec_ms = rec_start.elapsed().as_millis() as u64;

        let parse_start = Instant::now();
        let mut boxes = Vec::with_capacity(rois.len());
        let mut echo_name: Option<String> = None;
        let mut cost: Option<u8> = None;
        let mut level: Option<u8> = None;
        let mut main_stat: Option<DetectedMainStat> = None;
        let mut fixed_secondary: Option<String> = None;
        let mut substats: Vec<DetectedSubstat> = Vec::new();
        let mut seen_sub_keys: HashSet<String> = HashSet::new();
        let mut sonata_set: Option<String> = None;
        let mut character_id: Option<String> = None;
        let mut character_name: Option<String> = None;
        let mut character_source: Option<String> = None;
        let mut correction_logs: Vec<String> = Vec::new();
        let mut anchors = LayoutAnchors {
            card_bbox: Some(norm_to_bbox(preset.card_region, img_w, img_h)),
            ..LayoutAnchors::default()
        };

        for (id, (roi, rec)) in rois.into_iter().zip(rec_outputs.into_iter()).enumerate() {
            if rec.text.is_empty() || rec.confidence < 0.35 {
                continue;
            }
            let norm = normalize_line(&rec.text);
            boxes.push(DetectedTextBox {
                id,
                bbox: roi.bbox,
                text: norm.clone(),
                det_score: 1.0,
                rec_score: rec.confidence,
                role: roi.slot.text_role(),
            });

            match roi.slot {
                RoiSlot::EchoName => {
                    if let Some(lv) = extract_level_from_text(&norm) {
                        level = Some(lv);
                    }
                    echo_name = match_echo_name(&self.db, &norm);
                }
                RoiSlot::CostAndLevel => {
                    if let Some(c) = extract_cost_from_text(&norm) {
                        cost = Some(c);
                        anchors.cost_bbox = Some(roi.bbox);
                    }
                    if let Some(lv) = extract_level_from_text(&norm) {
                        level = Some(lv);
                    }
                }
                RoiSlot::MainStat => {
                    if let Some((label, value, has_pct)) = split_label_and_value(&norm) {
                        if let MainStatClassification::PrimaryMain { key, inferred_cost } =
                            classify_stat_row(&label, has_pct, value)
                        {
                            main_stat = Some(build_main_stat(key, value, has_pct, norm, roi.bbox));
                            if cost.is_none() {
                                cost = inferred_cost;
                            }
                        }
                    }
                }
                RoiSlot::FixedSecondary => {
                    if let Some((label, value, has_pct)) = split_label_and_value(&norm) {
                        if let MainStatClassification::FixedSecondary {
                            inferred_cost,
                            summary,
                        } = classify_stat_row(&label, has_pct, value)
                        {
                            fixed_secondary = Some(summary);
                            if cost.is_none() {
                                cost = Some(inferred_cost);
                            }
                        }
                    }
                }
                RoiSlot::Substat(_) => {
                    if let Some((label, value, has_pct)) = split_label_and_value(&norm) {
                        if let Some(sub_key) = resolve_substat_key(&label, has_pct, value) {
                            if !seen_sub_keys.contains(sub_key) {
                                if let Some(snapped) =
                                    snap_substat(&self.db, sub_key, value, norm.clone(), roi.bbox)
                                {
                                    seen_sub_keys.insert(sub_key.to_string());
                                    if let Some(note) = &snapped.correction_note {
                                        correction_logs.push(format!("{} → {}", norm, note));
                                    }
                                    substats.push(snapped);
                                }
                            }
                        }
                    }
                }
                RoiSlot::SonataSet => {
                    if sonata_set.is_none() {
                        if let Some(set_name) = match_sonata_set(&self.db, &norm) {
                            sonata_set = Some(set_name.to_string());
                            anchors.sonata_fence_bbox = Some(roi.bbox);
                        }
                    }
                }
                RoiSlot::EquippedCharacter => {
                    if let Some(ch) = match_character(&self.db, &norm) {
                        character_id = Some(ch.id.clone());
                        character_name = Some(ch.name.clone());
                        character_source = Some(format!("ROI 装配标签「{}」", norm));
                        anchors.character_bbox = Some(roi.bbox);
                    }
                }
            }
        }

        // Match Sonata Set via top-right badge icon (immune to long skill descriptions),
        // constrained by the echo's valid sonata sets in echoes.json when known.
        let echo_candidates = echo_name.as_deref().and_then(|n| {
            let trimmed = n
                .trim_start_matches("异相·")
                .trim_start_matches("梦魇·")
                .trim();
            self.db
                .echoes
                .iter()
                .find(|e| e.name == n || e.name == trimmed)
                .map(|e| e.sonata_sets.as_slice())
        });
        if let Some(badge_rect) = preset.sonata_icon {
            if let Some((matched_set, _sim)) =
                self.sonata_matcher
                    .match_badge(img, badge_rect, echo_candidates)
            {
                sonata_set = Some(matched_set);
            }
        } else if sonata_set.is_none() {
            if let Some(cands) = echo_candidates {
                if cands.len() == 1 {
                    sonata_set = Some(cands[0].clone());
                }
            }
        }

        let final_level = level.or_else(|| {
            if !substats.is_empty() {
                Some((substats.len() * 5) as u8)
            } else {
                None
            }
        });

        let layout_parse_ms = parse_start.elapsed().as_millis() as u64;
        let total_ms = total_start.elapsed().as_millis() as u64;

        let screen_type = if main_stat.is_some() && fixed_secondary.is_some() {
            if preset_name.contains("backpack") {
                ScreenType::BackpackEcho
            } else if preset_name.contains("enhance") {
                ScreenType::EchoEnhance
            } else {
                ScreenType::EchoDetail
            }
        } else {
            ScreenType::Unknown
        };

        Ok(DetectionResponse {
            ok: true,
            engine: "Rust + ort + PP-OCRv4 (Pure ROI Crop + SVTR)".to_string(),
            pipeline_used: format!("roi+svtr ({})", preset_name),
            image_width: img_w,
            image_height: img_h,
            aspect_ratio: (img_w as f32 / img_h.max(1) as f32 * 100.0).round() / 100.0,
            screen_type,
            uid: None,
            echo_name,
            cost,
            level: final_level,
            main_stat,
            fixed_secondary,
            substats,
            sonata_set,
            character_id,
            character_name,
            character_source,
            character_profile: None,
            weapon_info: None,
            resonance_chain: None,
            anchors,
            boxes,
            correction_logs,
            timing: TimingBreakdown {
                decode_ms,
                det_ms: 0,
                rec_ms,
                layout_parse_ms,
                total_ms,
            },
        })
    }

    fn run_dbnet_svtr_pipeline(
        &mut self,
        img: &DynamicImage,
        decode_ms: u64,
        total_start: Instant,
    ) -> Result<DetectionResponse> {
        if self.det_session.is_none() {
            self.det_session = Some(Self::load_det_session(
                &self.ort_env,
                &self.cfg.models_dir,
                self.cfg.intra_threads,
            )?);
        }

        let img_w = img.width();
        let img_h = img.height();

        let det_start = Instant::now();
        let det_session = self.det_session.as_mut().expect("det session loaded");
        let proposals = run_dbnet_detect(det_session, img, &self.det_cfg)?;
        let det_ms = det_start.elapsed().as_millis() as u64;

        let rec_start = Instant::now();
        let bboxes: Vec<_> = proposals.iter().map(|p| p.bbox).collect();
        let rec_outputs =
            run_svtr_rec_batch(&mut self.rec_session, img, &bboxes, &self.charset, 4)?;
        let mut boxes = Vec::with_capacity(proposals.len());
        for (id, (prop, rec)) in proposals
            .into_iter()
            .zip(rec_outputs.into_iter())
            .enumerate()
        {
            if rec.text.is_empty() || rec.confidence < 0.35 {
                continue;
            }
            boxes.push(DetectedTextBox {
                id,
                bbox: prop.bbox,
                text: rec.text,
                det_score: prop.score,
                rec_score: rec.confidence,
                role: TextRole::Other,
            });
        }
        let rec_ms = rec_start.elapsed().as_millis() as u64;

        let layout_start = Instant::now();
        let parsed = analyze_semantic_layout(&self.db, boxes, img_w, img_h);
        let layout_parse_ms = layout_start.elapsed().as_millis() as u64;
        let total_ms = total_start.elapsed().as_millis() as u64;

        Ok(DetectionResponse {
            ok: true,
            engine: "Rust + ort + PP-OCRv4 (DBNet Fallback + SVTR)".to_string(),
            pipeline_used: "dbnet_fallback+svtr".to_string(),
            image_width: img_w,
            image_height: img_h,
            aspect_ratio: (img_w as f32 / img_h.max(1) as f32 * 100.0).round() / 100.0,
            screen_type: parsed.screen_type,
            uid: None,
            echo_name: parsed.echo_name,
            cost: parsed.cost,
            level: parsed.level,
            main_stat: parsed.main_stat,
            fixed_secondary: parsed.fixed_secondary,
            substats: parsed.substats,
            sonata_set: parsed.sonata_set,
            character_id: parsed.character_id,
            character_name: parsed.character_name,
            character_source: parsed.character_source,
            character_profile: parsed.character_profile,
            weapon_info: None,
            resonance_chain: None,
            anchors: parsed.anchors,
            boxes: parsed.boxes,
            correction_logs: parsed.correction_logs,
            timing: TimingBreakdown {
                decode_ms,
                det_ms,
                rec_ms,
                layout_parse_ms,
                total_ms,
            },
        })
    }
}
