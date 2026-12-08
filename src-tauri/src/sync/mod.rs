//! Browse-to-Sync passive state machine (PRD §4) & ordered screenshot replay debugger.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::db::GameDatabase;
use crate::logging;
use crate::ocr::EchoOcrEngine;
use crate::storage::{compute_echo_fingerprint, LocalArchive, DEFAULT_UID};
use crate::types::{DetectionResponse, ScreenType};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncActionResult {
    pub screen_type: ScreenType,
    pub active_uid: String,
    pub active_character_id: Option<String>,
    pub action: String,
    pub detail: String,
    pub mutated_db: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayFrameReport {
    pub frame_index: usize,
    pub image_file: String,
    pub pipeline_used: String,
    pub elapsed_ms: u64,
    pub sync_result: SyncActionResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySummary {
    pub total_frames: usize,
    pub mutated_frames: usize,
    #[serde(default)]
    pub skipped_by_dhash: usize,
    pub frames: Vec<ReplayFrameReport>,
    pub final_roster_count: usize,
}

/// Stateful passive Browse-to-Sync controller.
/// Tracks the currently viewed character across CharacterProfile -> ResonanceChain -> Weapon -> EchoDetail
/// and automatically persists updates into `LocalArchive` while deduplicating identical consecutive frames.
pub struct SyncStateMachine {
    active_uid: String,
    active_character_id: Option<String>,
    last_frame_key: Option<String>,
    /// Tracks next auto-assigned slot (1..=5) per `(uid, character_id)` when slot index is not explicitly detected.
    next_slot_by_char: HashMap<(String, String), u8>,
    /// Maps `(uid, character_id, fingerprint) -> slot_index` so revisiting the same echo updates the same slot.
    seen_echo_slot: HashMap<(String, String, String), u8>,
}

impl Default for SyncStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncStateMachine {
    pub fn new() -> Self {
        Self {
            active_uid: DEFAULT_UID.to_string(),
            active_character_id: None,
            last_frame_key: None,
            next_slot_by_char: HashMap::new(),
            seen_echo_slot: HashMap::new(),
        }
    }

    pub fn active_uid(&self) -> &str {
        &self.active_uid
    }

    pub fn active_character(&self) -> Option<&str> {
        self.active_character_id.as_deref()
    }

    pub fn set_active_character(&mut self, character_id: impl Into<String>) {
        self.active_character_id = Some(character_id.into());
    }

    fn resolve_char_id(&self, db: &GameDatabase, det: &DetectionResponse) -> Option<String> {
        det.character_id
            .clone()
            .or_else(|| {
                det.character_name
                    .as_deref()
                    .and_then(|n| db.find_character(n).map(|c| c.id.clone()))
            })
            .or_else(|| self.active_character_id.clone())
    }

    fn allocate_slot(&mut self, char_id: &str, cost: Option<u8>, fp: &str) -> u8 {
        let key = (self.active_uid.clone(), char_id.to_string(), fp.to_string());
        if let Some(&slot) = self.seen_echo_slot.get(&key) {
            return slot;
        }
        let char_key = (self.active_uid.clone(), char_id.to_string());
        let slot = if cost == Some(4)
            && !self
                .seen_echo_slot
                .iter()
                .any(|((u, c, _), &s)| u == &self.active_uid && c == char_id && s == 1)
        {
            1
        } else {
            let entry = self.next_slot_by_char.entry(char_key).or_insert(1);
            let s = *entry;
            *entry = if *entry >= 5 { 1 } else { *entry + 1 };
            s
        };
        self.seen_echo_slot.insert(key, slot);
        slot
    }

    pub fn process_detection(
        &mut self,
        db: &GameDatabase,
        archive: &LocalArchive,
        det: &DetectionResponse,
    ) -> Result<SyncActionResult> {
        // Auto-switch UID when bottom-right watermark UID is detected
        if let Some(detected_uid) = det.uid.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
            if detected_uid != self.active_uid {
                logging::log_info(
                    "sync",
                    &format!(
                        "auto-switching active UID: {} -> {}",
                        self.active_uid, detected_uid
                    ),
                );
                self.active_uid = detected_uid.to_string();
                self.last_frame_key = None;
                let _ = archive.upsert_account(&self.active_uid, None, None);
            }
        }

        let uid = self.active_uid.clone();
        let res = match det.screen_type {
            ScreenType::CharacterProfile => {
                if let Some(cid) = self.resolve_char_id(db, det) {
                    self.active_character_id = Some(cid.clone());
                    Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid.clone(),
                        active_character_id: Some(cid.clone()),
                        action: "SET_ACTIVE_CHARACTER".into(),
                        detail: format!("切换当前浏览角色上下文 -> {} (UID: {})", cid, uid),
                        mutated_db: false,
                    })
                } else {
                    Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: self.active_character_id.clone(),
                        action: "IGNORE_UNKNOWN_PROFILE".into(),
                        detail: "角色属性页未识别出角色名".into(),
                        mutated_db: false,
                    })
                }
            }
            ScreenType::ResonanceChainPage => {
                let Some(rc) = &det.resonance_chain else {
                    return Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: self.active_character_id.clone(),
                        action: "SKIP_NO_CHAIN_DATA".into(),
                        detail: "未检测到共鸣链节点数据".into(),
                        mutated_db: false,
                    });
                };
                let Some(cid) = self.resolve_char_id(db, det) else {
                    return Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: None,
                        action: "SKIP_NO_ACTIVE_CHARACTER".into(),
                        detail: format!(
                            "检测到 S{} 共鸣链，但当前无绑定角色上下文（请先浏览角色属性页）",
                            rc.activated_nodes
                        ),
                        mutated_db: false,
                    });
                };
                let frame_key = format!("chain:{}:{}:S{}", uid, cid, rc.activated_nodes);
                if self.last_frame_key.as_deref() == Some(&frame_key) {
                    return Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: Some(cid),
                        action: "DEDUP_SKIP".into(),
                        detail: "与上一帧共鸣链一致，跳过重复写入".into(),
                        mutated_db: false,
                    });
                }
                archive.upsert_character_sequence(&uid, &cid, rc.activated_nodes)?;
                self.last_frame_key = Some(frame_key);
                Ok(SyncActionResult {
                    screen_type: det.screen_type,
                    active_uid: uid,
                    active_character_id: Some(cid.clone()),
                    action: "UPSERT_SEQUENCE".into(),
                    detail: format!("同步 {} 共鸣链 -> S{}", cid, rc.activated_nodes),
                    mutated_db: true,
                })
            }
            ScreenType::WeaponPage => {
                let Some(wp) = &det.weapon_info else {
                    return Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: self.active_character_id.clone(),
                        action: "SKIP_NO_WEAPON_DATA".into(),
                        detail: "未识别出武器信息".into(),
                        mutated_db: false,
                    });
                };
                let Some(cid) = self.resolve_char_id(db, det) else {
                    return Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: None,
                        action: "SKIP_NO_ACTIVE_CHARACTER".into(),
                        detail: format!("识别到武器「{}」，但当前无绑定角色上下文", wp.weapon_name),
                        mutated_db: false,
                    });
                };
                let rank = wp.refinement_rank.unwrap_or(1);
                let frame_key = format!("weapon:{}:{}:{}:R{}", uid, cid, wp.weapon_name, rank);
                if self.last_frame_key.as_deref() == Some(&frame_key) {
                    return Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: Some(cid),
                        action: "DEDUP_SKIP".into(),
                        detail: "与上一帧武器一致，跳过重复写入".into(),
                        mutated_db: false,
                    });
                }
                archive.upsert_character_weapon(
                    &uid,
                    &cid,
                    wp.weapon_id.as_deref(),
                    &wp.weapon_name,
                    wp.level_text.as_deref(),
                    rank,
                )?;
                self.last_frame_key = Some(frame_key);
                Ok(SyncActionResult {
                    screen_type: det.screen_type,
                    active_uid: uid,
                    active_character_id: Some(cid.clone()),
                    action: "UPSERT_WEAPON".into(),
                    detail: format!("同步 {} 武器 -> {} ({}阶)", cid, wp.weapon_name, rank),
                    mutated_db: true,
                })
            }
            ScreenType::EchoDetail => {
                let Some(cid) = self.resolve_char_id(db, det) else {
                    return Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: None,
                        action: "EPHEMERAL_SCORE_ONLY".into(),
                        detail: "未识别装配角色，仅实时评分不入库".into(),
                        mutated_db: false,
                    });
                };
                self.active_character_id = Some(cid.clone());
                let fp = compute_echo_fingerprint(det);
                let frame_key = format!("echo:{}:{}:{}", uid, cid, fp);
                if self.last_frame_key.as_deref() == Some(&frame_key) {
                    return Ok(SyncActionResult {
                        screen_type: det.screen_type,
                        active_uid: uid,
                        active_character_id: Some(cid),
                        action: "DEDUP_SKIP".into(),
                        detail: "同一声骸帧去重跳过".into(),
                        mutated_db: false,
                    });
                }
                let slot = self.allocate_slot(&cid, det.cost, &fp);
                archive.sync_equipped_echo(&uid, &cid, slot, det)?;
                self.last_frame_key = Some(frame_key);
                Ok(SyncActionResult {
                    screen_type: det.screen_type,
                    active_uid: uid,
                    active_character_id: Some(cid.clone()),
                    action: "SYNC_EQUIPPED_ECHO".into(),
                    detail: format!(
                        "同步 {} #{} 号位声骸 -> {} ({}C, {}条副词条)",
                        cid,
                        slot,
                        det.echo_name.as_deref().unwrap_or("未知"),
                        det.cost.unwrap_or(0),
                        det.substats.len()
                    ),
                    mutated_db: true,
                })
            }
            ScreenType::BackpackEcho => Ok(SyncActionResult {
                screen_type: det.screen_type,
                active_uid: uid,
                active_character_id: self.active_character_id.clone(),
                action: "BACKPACK_EPHEMERAL_SCORE".into(),
                detail: format!(
                    "背包浏览（阅后即焚，不污染已装备槽位）：{} ({}C)",
                    det.echo_name.as_deref().unwrap_or("未知"),
                    det.cost.unwrap_or(0)
                ),
                mutated_db: false,
            }),
            ScreenType::EchoEnhance => Ok(SyncActionResult {
                screen_type: det.screen_type,
                active_uid: uid,
                active_character_id: self.active_character_id.clone(),
                action: "ENHANCE_LIVE_COMPANION".into(),
                detail: format!(
                    "强化陪跑实时评估：{} (+{}, {}条副词条)",
                    det.echo_name.as_deref().unwrap_or("未知"),
                    det.level.unwrap_or(0),
                    det.substats.len()
                ),
                mutated_db: false,
            }),
            ScreenType::EchoOverview | ScreenType::Unknown => Ok(SyncActionResult {
                screen_type: det.screen_type,
                active_uid: uid,
                active_character_id: self.active_character_id.clone(),
                action: "IGNORE_NON_SYNC_PAGE".into(),
                detail: format!("非入库页面 ({:?})，静默忽略", det.screen_type),
                mutated_db: false,
            }),
        };

        if let Ok(ref r) = res {
            logging::log_info(
                "sync",
                &format!(
                    "uid={} action={} char={} mutated={} detail={}",
                    r.active_uid,
                    r.action,
                    r.active_character_id.as_deref().unwrap_or("-"),
                    r.mutated_db,
                    r.detail
                ),
            );
        }
        res
    }
}

/// Ordered screenshot replay debugger (M5 Debug Tool).
/// Feeds a sorted list of screenshot paths through OCR -> `SyncStateMachine` -> `LocalArchive`
/// and returns a full frame-by-frame audit report.
pub fn replay_screenshot_sequence(
    engine: &mut EchoOcrEngine,
    db: &GameDatabase,
    archive: &LocalArchive,
    image_paths: &[PathBuf],
    initial_character: Option<&str>,
) -> Result<ReplaySummary> {
    replay_screenshot_sequence_with_funnel(
        engine,
        db,
        archive,
        image_paths,
        initial_character,
        false,
    )
}

/// Ordered screenshot replay debugger with optional Layer-3 `AnchorProbe` dHash pre-filtering.
pub fn replay_screenshot_sequence_with_funnel(
    engine: &mut EchoOcrEngine,
    db: &GameDatabase,
    archive: &LocalArchive,
    image_paths: &[PathBuf],
    initial_character: Option<&str>,
    enable_dhash_filter: bool,
) -> Result<ReplaySummary> {
    let mut sm = SyncStateMachine::new();
    if let Some(ch_q) = initial_character {
        if let Some(ch) = db.find_character(ch_q) {
            sm.set_active_character(ch.id.clone());
        }
    }

    let mut probe = crate::capture::AnchorProbe::default();
    let mut frames = Vec::with_capacity(image_paths.len());
    let mut mutated_frames = 0usize;
    let mut skipped_by_dhash = 0usize;

    for (idx, path) in image_paths.iter().enumerate() {
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown.png")
            .to_string();

        if enable_dhash_filter {
            if let Ok(img) = image::open(path) {
                if !probe.is_changed(&img) {
                    skipped_by_dhash += 1;
                    frames.push(ReplayFrameReport {
                        frame_index: idx + 1,
                        image_file: fname,
                        pipeline_used: "dhash_skip".into(),
                        elapsed_ms: 1,
                        sync_result: SyncActionResult {
                            screen_type: ScreenType::Unknown,
                            active_uid: sm.active_uid().to_string(),
                            active_character_id: sm.active_character().map(str::to_string),
                            action: "DHASH_SKIP".into(),
                            detail: "三层漏斗 dHash 锚点无变化，跳过 OCR".into(),
                            mutated_db: false,
                        },
                    });
                    continue;
                }
            }
        }

        let det = engine.detect_image_file(path)?;
        let sync_res = sm.process_detection(db, archive, &det)?;
        if sync_res.mutated_db {
            mutated_frames += 1;
        }
        frames.push(ReplayFrameReport {
            frame_index: idx + 1,
            image_file: fname,
            pipeline_used: det.pipeline_used,
            elapsed_ms: det.timing.total_ms,
            sync_result: sync_res,
        });
    }

    let final_roster_count = archive.list_character_roster(sm.active_uid())?.len();
    Ok(ReplaySummary {
        total_frames: frames.len(),
        mutated_frames,
        skipped_by_dhash,
        frames,
        final_roster_count,
    })
}

/// Helper to collect sorted PNG/JPG/WebP paths from a directory for replay debugging.
pub fn collect_sorted_images(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            matches!(
                p.extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .as_deref(),
                Some("png" | "jpg" | "jpeg" | "webp")
            )
        })
        .collect();
    paths.sort();
    Ok(paths)
}
