//! Shared UI application state bridging `GameDatabase`, `LocalArchive`, and GPUI views.

use std::path::PathBuf;
use std::sync::Arc;

use crate::assets::AssetIndex;
use crate::db::GameDatabase;
use crate::ocr::{EchoOcrEngine, EngineConfig, OcrMode};
use crate::scorer::{
    compute_character_combat_panel, evaluate_echo, recommend_characters_for_echo,
    AppliedTeamBuffs, CharacterCombatPanel, ScoreRequest,
};
use crate::storage::LocalArchive;
use crate::types::{
    BBox, CharacterMatchRecommendation, DetectedMainStat, DetectedSubstat, DetectionResponse,
    LayoutAnchors, ScoreReport, ScreenType, TimingBreakdown,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardTab {
    Roster,
    Backpack,
    Teams,
    TeamDetail(usize),
    SyncHistory,
}

#[derive(Debug, Clone)]
pub struct BackpackEchoItem {
    pub echo_name: String,
    pub cost: u8,
    pub level: u8,
    pub sonata_set: String,
    pub main_stat_text: String,
    pub score: f64,
    pub grade: String,
    pub equipped_by: Option<String>, // character_id if equipped
    /// (label, value_str, tier_index, total_tiers, substat_score, weight)
    pub substats: Vec<(String, String, usize, usize, f64, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffScope {
    /// Only the source character itself can be selected.
    SelfOnly,
    /// Only teammates (excluding the source character itself) can be selected.
    TeammatesOnly,
    /// Any team member can be selected (multi-select).
    AnyMember,
}

#[derive(Debug, Clone)]
pub struct BuffToggle {
    pub id: String,
    pub source_char_id: String,
    pub source_tag: String,
    pub label: String,
    pub stat_key: String,
    pub value_pct: f64,
    pub scope: BuffScope,
    /// Specific character IDs this buff currently applies to (empty = inactive).
    pub target_members: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct EchoSlotPreview {
    pub slot_index: u8,
    pub echo_name: String,
    pub cost: u8,
    pub sonata_set: String,
    pub main_stat_text: String,
    pub score: f64,
    pub grade: String,
    /// (label, value_str, tier_index, total_tiers, substat_score)
    pub substats: Vec<(String, String, usize, usize, f64)>,
}

#[derive(Debug, Clone)]
pub struct RosterCharacterCard {
    pub character_id: String,
    pub name: String,
    pub element: String,
    pub sequence: u8,
    pub weapon_name: String,
    pub weapon_rank: u8,
    pub total_score: f64,
    pub avg_grade: String,
    pub effective_rolls: usize,
    pub crit_rate_pct: f64,
    pub crit_dmg_pct: f64,
    pub er_pct: f64,
    pub target_er_pct: f64,
    pub combat_panel: Option<CharacterCombatPanel>,
    pub self_buff_tags: Vec<String>,
    pub slots: Vec<EchoSlotPreview>,
}

#[derive(Debug, Clone)]
pub struct TeamPreset {
    pub id: String,
    pub name: String,
    pub is_template: bool,
    pub members: Vec<String>, // character_ids
    pub combined_score: f64,
    pub grade: String,
    pub team_combat_power: f64,
    pub member_panels: Vec<CharacterCombatPanel>,
    pub team_buffs: Vec<BuffToggle>,
}

#[derive(Debug, Clone)]
pub struct SyncLogItem {
    pub timestamp: String,
    pub page_type: String,
    pub character_name: String,
    pub summary: String,
    pub status: String, // "已入库" | "阅后即焚" | "已收藏" | "待清理"
    pub fingerprint: Option<String>,
}

pub struct AppState {
    pub db: Arc<GameDatabase>,
    pub assets: AssetIndex,
    pub active_tab: DashboardTab,
    pub selected_roster_idx: usize,
    pub selected_echo_slot: usize,
    pub selected_backpack_idx: usize,
    pub roster_stats_expanded: bool,
    pub team_stats_expanded: bool,
    pub open_buff_dropdown: Option<(usize, usize)>,
    pub hud_interactive: bool,
    pub hud_buffs_expanded: bool,
    pub hud_matches_expanded: bool,
    pub use_dynamic_weights: bool,
    pub current_detection: DetectionResponse,
    pub current_score: Option<ScoreReport>,
    pub cross_matches: Vec<CharacterMatchRecommendation>,
    pub buff_toggles: Vec<BuffToggle>,
    pub roster: Vec<RosterCharacterCard>,
    pub backpack_echoes: Vec<BackpackEchoItem>,
    pub teams: Vec<TeamPreset>,
    pub sync_logs: Vec<SyncLogItem>,
    pub sample_images: Vec<PathBuf>,
    pub active_sample_idx: usize,
    pub status_banner: String,
}

impl AppState {
    pub fn load_default() -> Self {
        let data_dir = PathBuf::from("data");
        let db = Arc::new(
            GameDatabase::load_from_dir(&data_dir)
                .expect("failed to load data/ game database"),
        );

        // Discover real screenshots in tests/test_png/ so the user can click to OCR & score live!
        let mut sample_images: Vec<PathBuf> = std::fs::read_dir("tests/test_png")
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("png"))
            .collect();
        sample_images.sort();

        // Build rich initial demo detection (from real 184054 风鳞蜃甲 3C) so UI opens populated immediately
        let initial_det = sample_echo_detection();
        let initial_score = evaluate_echo(
            &db,
            &initial_det,
            &ScoreRequest {
                character_override: Some("feixue"),
                sequence: 6,
                weapon_override: Some("灼霜"),
                use_dynamic_weights: true,
            },
        )
        .ok();
        let cross_matches = recommend_characters_for_echo(&db, &initial_det, 5);

        let buff_toggles = vec![
            BuffToggle {
                id: "feixue_s6_self".into(),
                source_char_id: "feixue".into(),
                source_tag: "绯雪 S6".into(),
                label: "2层雪锈 · 自身暴伤 +40%".into(),
                stat_key: "crit_dmg".into(),
                value_pct: 40.0,
                scope: BuffScope::SelfOnly,
                target_members: vec!["feixue".into()],
            },
            BuffToggle {
                id: "feixue_s4".into(),
                source_char_id: "feixue".into(),
                source_tag: "绯雪 S4".into(),
                label: "全队造成伤害 +20%".into(),
                stat_key: "all_dmg_bonus".into(),
                value_pct: 20.0,
                scope: BuffScope::AnyMember,
                target_members: vec!["feixue".into(), "sanhua".into(), "shorekeeper".into()],
            },
            BuffToggle {
                id: "shorekeeper_ult".into(),
                source_char_id: "shorekeeper".into(),
                source_tag: "守岸人 · 星域".into(),
                label: "全队暴击 +12.5%".into(),
                stat_key: "crit_rate".into(),
                value_pct: 12.5,
                scope: BuffScope::AnyMember,
                target_members: vec!["feixue".into(), "sanhua".into(), "shorekeeper".into()],
            },
            BuffToggle {
                id: "shorekeeper_cd".into(),
                source_char_id: "shorekeeper".into(),
                source_tag: "守岸人 · 星域".into(),
                label: "全队暴伤 +25.0%".into(),
                stat_key: "crit_dmg".into(),
                value_pct: 25.0,
                scope: BuffScope::AnyMember,
                target_members: vec!["feixue".into(), "sanhua".into(), "shorekeeper".into()],
            },
            BuffToggle {
                id: "sanhua_outro".into(),
                source_char_id: "sanhua".into(),
                source_tag: "散华 · 延奏".into(),
                label: "下位队友普攻加深 +38%".into(),
                stat_key: "deepen".into(),
                value_pct: 38.0,
                scope: BuffScope::TeammatesOnly,
                target_members: vec!["feixue".into()],
            },
            BuffToggle {
                id: "sanhua_s6".into(),
                source_char_id: "sanhua".into(),
                source_tag: "散华 S6".into(),
                label: "全队攻击 +20%".into(),
                stat_key: "atk_pct".into(),
                value_pct: 20.0,
                scope: BuffScope::AnyMember,
                target_members: vec!["feixue".into(), "sanhua".into(), "shorekeeper".into()],
            },
        ];

        let roster = build_initial_roster();
        let backpack_echoes = build_initial_backpack(&roster);
        let teams = build_initial_teams(&buff_toggles);
        let sync_logs = build_initial_sync_logs();

        let _ = LocalArchive::open(&PathBuf::from("data/local_archive.sqlite"));

        let mut app = Self {
            db,
            assets: AssetIndex::load("."),
            active_tab: DashboardTab::Roster,
            selected_roster_idx: 0,
            selected_echo_slot: 0,
            selected_backpack_idx: 0,
            roster_stats_expanded: false,
            team_stats_expanded: false,
            open_buff_dropdown: None,
            hud_interactive: true,
            hud_buffs_expanded: false,
            hud_matches_expanded: false,
            use_dynamic_weights: true,
            current_detection: initial_det,
            current_score: initial_score,
            cross_matches,
            buff_toggles,
            roster,
            backpack_echoes,
            teams,
            sync_logs,
            sample_images,
            active_sample_idx: 0,
            status_banner: "就绪 · 角色战力已接入 Lv.10 逐段技能倍率计算".into(),
        };
        app.recompute_roster_panels();
        for ti in 0..app.teams.len() {
            app.recompute_team_power(ti);
        }
        app
    }

    /// Computes full self-buffed combat panel (character + weapon + sonata + 5 echoes + conversions)
    /// for every character in the roster.
    pub fn recompute_roster_panels(&mut self) {
        for r in &mut self.roster {
            let Some(ch) = self.db.find_character(&r.character_id) else {
                continue;
            };
            let weapon = self.db.find_weapon(&r.weapon_name);
            let echo_cr = (r.crit_rate_pct - 5.0).max(0.0);
            let echo_cd = (r.crit_dmg_pct - 150.0).max(0.0);
            let echo_er = (r.er_pct - 100.0).max(0.0);
            let echo_atk_pct = if ch.scaling_stat == "atk" { 62.0 } else { 18.0 };
            let echo_hp_pct = if ch.scaling_stat == "hp" { 75.0 } else { 0.0 };
            let echo_dmg = 60.0;

            let mut self_tags = Vec::new();
            let mut self_buffs = AppliedTeamBuffs::default();

            // Aggregate damage-type substat bonuses from equipped echo slots
            for sl in &r.slots {
                for (lbl, val_str, _, _, _) in &sl.substats {
                    let v = val_str.trim().trim_end_matches('%').parse::<f64>().unwrap_or(0.0);
                    if lbl.contains("普攻") {
                        self_buffs.basic_dmg_pct += v;
                    } else if lbl.contains("重击") {
                        self_buffs.heavy_dmg_pct += v;
                    } else if lbl.contains("共鸣技能") {
                        self_buffs.skill_dmg_pct += v;
                    } else if lbl.contains("共鸣解放") {
                        self_buffs.liberation_dmg_pct += v;
                    }
                }
            }

            // 1) Weapon passive buffs
            if let Some(w) = weapon {
                if let (Some(lbl), Some(val)) = (&w.sub_stat_label, &w.sub_stat_value) {
                    self_tags.push(format!("武器 {} · {} {}", w.name, lbl, val));
                }
                for wb in &w.provided_buffs {
                    if let Some(v) = wb.value_pct {
                        self_tags.push(format!("武器被动 · {} +{:.0}%", wb.stat, v));
                        match wb.stat.as_str() {
                            "atk_pct" => self_buffs.atk_pct += v,
                            "hp_pct" => self_buffs.hp_pct += v,
                            "crit_rate" => self_buffs.crit_rate_pct += v,
                            "crit_dmg" => self_buffs.crit_dmg_pct += v,
                            "all_dmg_bonus" => self_buffs.dmg_bonus_pct += v,
                            "energy_regen" => self_buffs.er_pct += v,
                            _ => {}
                        }
                    }
                }
            }

            // 2) Sonata 2pc/5pc self bonus
            if let Some(first_slot) = r.slots.first() {
                if !first_slot.sonata_set.is_empty() {
                    self_tags.push(format!("套装 {} · 属伤 +20%", first_slot.sonata_set));
                    self_buffs.dmg_bonus_pct += 20.0;
                }
            }

            // 3) Character sequence self buffs
            for b in self.db.active_provided_buffs(ch, r.sequence) {
                if b.target == "self" || b.target == "team" {
                    if let Some(v) = b.value_pct {
                        if b.stat == "crit_dmg" && v > 150.0 {
                            continue;
                        }
                        self_tags.push(format!("{} · {} +{:.0}%", b.source, b.stat, v));
                        match b.stat.as_str() {
                            "atk_pct" => self_buffs.atk_pct += v,
                            "hp_pct" => self_buffs.hp_pct += v,
                            "crit_rate" => self_buffs.crit_rate_pct += v,
                            "crit_dmg" => self_buffs.crit_dmg_pct += v,
                            "all_dmg_bonus" => self_buffs.dmg_bonus_pct += v,
                            "energy_regen" => self_buffs.er_pct += v,
                            _ => {}
                        }
                    }
                }
            }

            let panel = compute_character_combat_panel(
                ch,
                r.sequence,
                weapon,
                echo_cr,
                echo_cd,
                echo_er,
                echo_atk_pct,
                echo_hp_pct,
                echo_dmg,
                &self_buffs,
            );
            r.combat_panel = Some(panel);
            r.self_buff_tags = self_tags;
        }
    }

    /// Re-evaluates the current echo score using strictly self-only static weights
    /// (character base + self buffs + sequence + weapon base/passive + conversions, NO teammate buffs).
    pub fn recompute_current_score(&mut self) {
        let char_id = self
            .current_detection
            .character_id
            .as_deref()
            .unwrap_or("feixue");
        let Some(ch) = self.db.find_character(char_id) else {
            return;
        };
        let roster_match = self.roster.iter().find(|r| r.character_id == ch.id);
        let seq = roster_match.map(|r| r.sequence).unwrap_or(0);
        let weapon_name = roster_match.map(|r| r.weapon_name.as_str());

        if let Ok(report) = evaluate_echo(
            &self.db,
            &self.current_detection,
            &ScoreRequest {
                character_override: Some(&ch.id),
                sequence: seq,
                weapon_override: weapon_name,
                use_dynamic_weights: true,
            },
        ) {
            self.current_score = Some(report);
        }
    }

    /// Toggles a specific member inside a team buff's target list (multi-select dropdown).
    /// Enforces BuffScope: SelfOnly only allows source_char_id; TeammatesOnly disallows source_char_id.
    pub fn toggle_team_buff_member(&mut self, team_idx: usize, buff_idx: usize, char_id: &str) {
        if let Some(team) = self.teams.get_mut(team_idx) {
            if let Some(buff) = team.team_buffs.get_mut(buff_idx) {
                match buff.scope {
                    BuffScope::SelfOnly if char_id != buff.source_char_id => return,
                    BuffScope::TeammatesOnly if char_id == buff.source_char_id => return,
                    _ => {}
                }
                if let Some(pos) = buff.target_members.iter().position(|m| m == char_id) {
                    buff.target_members.remove(pos);
                } else {
                    buff.target_members.push(char_id.to_string());
                }
            }
        }
        self.recompute_team_power(team_idx);
    }

    /// Recomputes every team member's real combat stats (applying conversions + active targeted buffs)
    /// and updates the team's total combat power.
    pub fn recompute_team_power(&mut self, team_idx: usize) {
        let Some(team) = self.teams.get(team_idx).cloned() else {
            return;
        };
        let mut panels = Vec::with_capacity(team.members.len());
        let mut total_power = 0.0;

        for cid in &team.members {
            let Some(ch) = self.db.find_character(cid) else {
                continue;
            };
            let roster_m = self.roster.iter().find(|r| r.character_id == *cid);
            let seq = roster_m.map(|r| r.sequence).unwrap_or(0);
            let weapon = roster_m.and_then(|r| self.db.find_weapon(&r.weapon_name));

            // Base echo contribution derived from roster card or standard baseline
            let echo_cr = roster_m.map(|r| (r.crit_rate_pct - 5.0).max(0.0)).unwrap_or(45.0);
            let echo_cd = roster_m.map(|r| (r.crit_dmg_pct - 150.0).max(0.0)).unwrap_or(65.0);
            let echo_er = roster_m.map(|r| (r.er_pct - 100.0).max(0.0)).unwrap_or(20.0);
            let echo_atk_pct = if ch.scaling_stat == "atk" { 62.0 } else { 18.0 };
            let echo_hp_pct = if ch.scaling_stat == "hp" { 75.0 } else { 0.0 };
            let echo_dmg = 60.0;

            let mut applied = AppliedTeamBuffs::default();
            if let Some(rm) = roster_m {
                for sl in &rm.slots {
                    for (lbl, val_str, _, _, _) in &sl.substats {
                        let v = val_str.trim().trim_end_matches('%').parse::<f64>().unwrap_or(0.0);
                        if lbl.contains("普攻") {
                            applied.basic_dmg_pct += v;
                        } else if lbl.contains("重击") {
                            applied.heavy_dmg_pct += v;
                        } else if lbl.contains("共鸣技能") {
                            applied.skill_dmg_pct += v;
                        } else if lbl.contains("共鸣解放") {
                            applied.liberation_dmg_pct += v;
                        }
                    }
                }
            }
            for b in &team.team_buffs {
                if !b.target_members.iter().any(|t| t == cid) {
                    continue;
                }
                match b.stat_key.as_str() {
                    "crit_rate" => applied.crit_rate_pct += b.value_pct,
                    "crit_dmg" => applied.crit_dmg_pct += b.value_pct,
                    "atk_pct" => applied.atk_pct += b.value_pct,
                    "hp_pct" => applied.hp_pct += b.value_pct,
                    "def_pct" => applied.def_pct += b.value_pct,
                    "all_dmg_bonus" => applied.dmg_bonus_pct += b.value_pct,
                    "energy_regen" => applied.er_pct += b.value_pct,
                    "deepen" => applied.deepen_pct += b.value_pct,
                    _ => {}
                }
            }

            let panel = compute_character_combat_panel(
                ch,
                seq,
                weapon,
                echo_cr,
                echo_cd,
                echo_er,
                echo_atk_pct,
                echo_hp_pct,
                echo_dmg,
                &applied,
            );
            total_power += panel.combat_power;
            panels.push(panel);
        }

        if let Some(team_mut) = self.teams.get_mut(team_idx) {
            team_mut.member_panels = panels;
            team_mut.team_combat_power = total_power.round();
        }
    }

    /// Runs the real PP-OCRv4 ROI+SVTR engine on the next screenshot in `tests/test_png/`.
    pub fn run_next_sample_ocr(&mut self) {
        if self.sample_images.is_empty() {
            self.status_banner = "未在 tests/test_png/ 找到测试截图".into();
            return;
        }
        let path = self.sample_images[self.active_sample_idx].clone();
        self.active_sample_idx = (self.active_sample_idx + 1) % self.sample_images.len();

        let cfg = EngineConfig {
            models_dir: PathBuf::from("models/ppocrv4"),
            roi_config_path: PathBuf::from("config/roi_presets.toml"),
            mode: OcrMode::Auto,
            intra_threads: 4,
            debug_crops_dir: None,
        };
        match EchoOcrEngine::load(Arc::clone(&self.db), cfg)
            .and_then(|mut eng| eng.detect_image_file(&path))
        {
            Ok(det) => {
                let fname = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("sample.png");
                self.status_banner = format!(
                    "已识别 {} · {} ({}ms)",
                    fname, det.pipeline_used, det.timing.total_ms
                );
                let summary = if let Some(wp) = &det.weapon_info {
                    format!("武器 {} ({}阶)", wp.weapon_name, wp.refinement_rank.unwrap_or(1))
                } else if let Some(rc) = &det.resonance_chain {
                    format!("共鸣链 S{} 激活", rc.activated_nodes)
                } else {
                    format!(
                        "{} {}C · {} 条副词条",
                        det.echo_name.as_deref().unwrap_or("声骸"),
                        det.cost.unwrap_or(0),
                        det.substats.len()
                    )
                };
                self.sync_logs.insert(
                    0,
                    SyncLogItem {
                        timestamp: "刚刚".into(),
                        page_type: format!("{:?}", det.screen_type),
                        character_name: det
                            .character_name
                            .clone()
                            .unwrap_or_else(|| "当前角色".into()),
                        summary,
                        status: "已入库".into(),
                        fingerprint: None,
                    },
                );
                self.cross_matches = recommend_characters_for_echo(&self.db, &det, 5);
                self.current_detection = det;
                self.recompute_current_score();
            }
            Err(e) => {
                self.status_banner = format!("识别失败: {}", e);
            }
        }
    }
}

fn sample_echo_detection() -> DetectionResponse {
    let b = BBox { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 };
    DetectionResponse {
        ok: true,
        engine: "Rust + ort + PP-OCRv4 (Pure ROI Crop + SVTR)".into(),
        pipeline_used: "roi+svtr (standard_16_9)".into(),
        image_width: 2560,
        image_height: 1440,
        aspect_ratio: 1.78,
        screen_type: ScreenType::EchoDetail,
        echo_name: Some("风鳞蜃甲".into()),
        cost: Some(3),
        level: Some(25),
        main_stat: Some(DetectedMainStat {
            key: "glacio_dmg".into(),
            label: "冷凝伤害加成".into(),
            value: 30.0,
            is_percent: true,
            raw_text: "冷凝伤害加成 30.0%".into(),
            bbox: b,
        }),
        fixed_secondary: Some("攻击 100".into()),
        substats: vec![
            DetectedSubstat {
                key: "crit_rate".into(),
                label: "暴击率".into(),
                raw_value: 8.1,
                snapped_value: 8.1,
                is_percent: true,
                tier_index: 4,
                total_tiers: 8,
                was_corrected: false,
                correction_note: None,
                raw_text: "暴击 8.1%".into(),
                bbox: b,
            },
            DetectedSubstat {
                key: "basic_dmg".into(),
                label: "普攻伤害加成".into(),
                raw_value: 11.6,
                snapped_value: 11.6,
                is_percent: true,
                tier_index: 8,
                total_tiers: 8,
                was_corrected: false,
                correction_note: None,
                raw_text: "普攻伤害加成 11.6%".into(),
                bbox: b,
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
                bbox: b,
            },
            DetectedSubstat {
                key: "atk_pct".into(),
                label: "攻击%".into(),
                raw_value: 10.9,
                snapped_value: 10.9,
                is_percent: true,
                tier_index: 7,
                total_tiers: 8,
                was_corrected: false,
                correction_note: None,
                raw_text: "攻击 10.9%".into(),
                bbox: b,
            },
            DetectedSubstat {
                key: "crit_dmg".into(),
                label: "暴击伤害".into(),
                raw_value: 15.0,
                snapped_value: 15.0,
                is_percent: true,
                tier_index: 3,
                total_tiers: 8,
                was_corrected: false,
                correction_note: None,
                raw_text: "暴击伤害 15.0%".into(),
                bbox: b,
            },
        ],
        sonata_set: Some("雪落无声之愿".into()),
        character_id: Some("feixue".into()),
        character_name: Some("绯雪".into()),
        character_source: Some("ROI 装配标签「绯雪装配中」".into()),
        character_profile: None,
        weapon_info: None,
        resonance_chain: None,
        anchors: LayoutAnchors::default(),
        boxes: vec![],
        correction_logs: vec![],
        timing: TimingBreakdown {
            decode_ms: 16,
            det_ms: 0,
            rec_ms: 162,
            layout_parse_ms: 0,
            total_ms: 178,
        },
    }
}

fn build_initial_roster() -> Vec<RosterCharacterCard> {
    vec![
        RosterCharacterCard {
            character_id: "feixue".into(),
            name: "绯雪".into(),
            element: "冷凝".into(),
            sequence: 6,
            weapon_name: "灼霜".into(),
            weapon_rank: 1,
            total_score: 368.4,
            avg_grade: "S+".into(),
            effective_rolls: 21,
            crit_rate_pct: 81.4,
            crit_dmg_pct: 224.8,
            er_pct: 131.6,
            target_er_pct: 125.0,
            combat_panel: None,
            self_buff_tags: Vec::new(),
            slots: vec![
                EchoSlotPreview {
                    slot_index: 1,
                    echo_name: "共鸣回响·鸣式·虚造神型".into(),
                    cost: 4,
                    sonata_set: "雪落无声之愿".into(),
                    main_stat_text: "暴击率 22.0%".into(),
                    score: 76.4,
                    grade: "SS".into(),
                    substats: vec![
                        ("暴击率".into(), "6.9%".into(), 2, 8, 17.8),
                        ("攻击%".into(), "8.6%".into(), 4, 8, 14.0),
                        ("重击伤害加成".into(), "7.9%".into(), 3, 8, 1.8),
                        ("共鸣效率".into(), "10.0%".into(), 5, 8, 8.7),
                        ("普攻伤害加成".into(), "7.1%".into(), 2, 8, 2.5),
                    ],
                },
                EchoSlotPreview {
                    slot_index: 2,
                    echo_name: "风鳞蜃甲".into(),
                    cost: 3,
                    sonata_set: "雪落无声之愿".into(),
                    main_stat_text: "冷凝伤害加成 30.0%".into(),
                    score: 70.9,
                    grade: "S".into(),
                    substats: vec![
                        ("暴击率".into(), "8.1%".into(), 4, 8, 20.8),
                        ("普攻伤害加成".into(), "11.6%".into(), 8, 8, 4.1),
                        ("共鸣效率".into(), "10.0%".into(), 5, 8, 8.7),
                        ("攻击%".into(), "10.9%".into(), 7, 8, 17.8),
                        ("暴击伤害".into(), "15.0%".into(), 3, 8, 19.5),
                    ],
                },
                EchoSlotPreview {
                    slot_index: 3,
                    echo_name: "异相·格洛犸图".into(),
                    cost: 3,
                    sonata_set: "雪落无声之愿".into(),
                    main_stat_text: "冷凝伤害加成 30.0%".into(),
                    score: 70.1,
                    grade: "S".into(),
                    substats: vec![
                        ("攻击%".into(), "10.9%".into(), 7, 8, 17.8),
                        ("暴击率".into(), "8.7%".into(), 5, 8, 22.4),
                        ("共鸣解放伤害加成".into(), "8.6%".into(), 4, 8, 12.1),
                        ("防御%".into(), "9.0%".into(), 2, 8, 0.0),
                        ("共鸣效率".into(), "11.6%".into(), 7, 8, 10.1),
                    ],
                },
                EchoSlotPreview {
                    slot_index: 4,
                    echo_name: "冰盈舞者".into(),
                    cost: 1,
                    sonata_set: "雪落无声之愿".into(),
                    main_stat_text: "攻击% 18.0%".into(),
                    score: 63.7,
                    grade: "A".into(),
                    substats: vec![
                        ("暴击伤害".into(), "19.8%".into(), 7, 8, 25.5),
                        ("共鸣技能伤害加成".into(), "7.1%".into(), 2, 8, 1.5),
                        ("防御（小防御）".into(), "50".into(), 2, 4, 0.0),
                        ("暴击率".into(), "9.9%".into(), 7, 8, 25.5),
                        ("共鸣解放伤害加成".into(), "7.9%".into(), 3, 8, 11.1),
                    ],
                },
                EchoSlotPreview {
                    slot_index: 5,
                    echo_name: "雪鬃狼".into(),
                    cost: 1,
                    sonata_set: "雪落无声之愿".into(),
                    main_stat_text: "攻击% 18.0%".into(),
                    score: 87.3,
                    grade: "SSS".into(),
                    substats: vec![
                        ("暴击率".into(), "9.3%".into(), 6, 8, 23.9),
                        ("暴击伤害".into(), "18.6%".into(), 6, 8, 23.9),
                        ("攻击%".into(), "10.1%".into(), 6, 8, 16.5),
                        ("共鸣解放伤害加成".into(), "9.4%".into(), 5, 8, 13.2),
                        ("共鸣效率".into(), "8.4%".into(), 3, 8, 7.3),
                    ],
                },
            ],
        },
        RosterCharacterCard {
            character_id: "phrolova".into(),
            name: "弗洛洛".into(),
            element: "湮灭".into(),
            sequence: 2,
            weapon_name: "幽夜挽歌".into(),
            weapon_rank: 1,
            total_score: 342.0,
            avg_grade: "S".into(),
            effective_rolls: 18,
            crit_rate_pct: 74.2,
            crit_dmg_pct: 268.5,
            er_pct: 122.0,
            target_er_pct: 120.0,
            combat_panel: None,
            self_buff_tags: Vec::new(),
            slots: vec![],
        },
        RosterCharacterCard {
            character_id: "shorekeeper".into(),
            name: "守岸人".into(),
            element: "衍射".into(),
            sequence: 0,
            weapon_name: "星序协响".into(),
            weapon_rank: 1,
            total_score: 389.5,
            avg_grade: "SS".into(),
            effective_rolls: 20,
            crit_rate_pct: 12.5,
            crit_dmg_pct: 235.0,
            er_pct: 254.2,
            target_er_pct: 250.0,
            combat_panel: None,
            self_buff_tags: Vec::new(),
            slots: vec![],
        },
    ]
}

fn build_initial_teams(default_buffs: &[BuffToggle]) -> Vec<TeamPreset> {
    let havoc_buffs = vec![
        BuffToggle {
            id: "shorekeeper_ult_h".into(),
            source_char_id: "shorekeeper".into(),
            source_tag: "守岸人 · 星域".into(),
            label: "全队暴击 +12.5%".into(),
            stat_key: "crit_rate".into(),
            value_pct: 12.5,
            scope: BuffScope::AnyMember,
            target_members: vec!["phrolova".into(), "cantarella".into(), "shorekeeper".into()],
        },
        BuffToggle {
            id: "cantarella_outro".into(),
            source_char_id: "cantarella".into(),
            source_tag: "坎特蕾拉 · 延奏".into(),
            label: "下位队友湮灭与技能加深 +25%".into(),
            stat_key: "deepen".into(),
            value_pct: 25.0,
            scope: BuffScope::TeammatesOnly,
            target_members: vec!["phrolova".into()],
        },
    ];
    vec![
        TeamPreset {
            id: "team_feixue_glacio".into(),
            name: "绯雪冷凝队".into(),
            is_template: false,
            members: vec!["feixue".into(), "sanhua".into(), "shorekeeper".into()],
            combined_score: 84.6,
            grade: "SS".into(),
            team_combat_power: 0.0,
            member_panels: Vec::new(),
            team_buffs: default_buffs.to_vec(),
        },
        TeamPreset {
            id: "team_phrolova_havoc".into(),
            name: "弗洛洛湮灭队".into(),
            is_template: false,
            members: vec!["phrolova".into(), "cantarella".into(), "shorekeeper".into()],
            combined_score: 79.2,
            grade: "S+".into(),
            team_combat_power: 0.0,
            member_panels: Vec::new(),
            team_buffs: havoc_buffs,
        },
        TeamPreset {
            id: "team_jinhsi_spectro".into(),
            name: "今汐衍射队".into(),
            is_template: true,
            members: vec!["jinhsi".into(), "zhezhi".into(), "verina".into()],
            combined_score: 81.5,
            grade: "SS".into(),
            team_combat_power: 0.0,
            member_panels: Vec::new(),
            team_buffs: vec![
                BuffToggle {
                    id: "zhezhi_outro".into(),
                    source_char_id: "zhezhi".into(),
                    source_tag: "折枝 · 延奏".into(),
                    label: "下位队友共鸣技能加深 +25%".into(),
                    stat_key: "deepen".into(),
                    value_pct: 25.0,
                    scope: BuffScope::TeammatesOnly,
                    target_members: vec!["jinhsi".into()],
                },
                BuffToggle {
                    id: "verina_outro".into(),
                    source_char_id: "verina".into(),
                    source_tag: "维里奈 · 延奏".into(),
                    label: "全队伤害加深 +15%".into(),
                    stat_key: "deepen".into(),
                    value_pct: 15.0,
                    scope: BuffScope::AnyMember,
                    target_members: vec!["jinhsi".into(), "zhezhi".into(), "verina".into()],
                },
            ],
        },
    ]
}

pub fn infer_substat_weight(label: &str) -> f64 {
    if label.contains("暴击") || label.contains("暴伤") {
        1.0
    } else if label.contains("攻击%") {
        0.70
    } else if label.contains("共鸣解放") {
        0.60
    } else if label.contains("共鸣效率") {
        0.40
    } else if label.contains("普攻") || label.contains("重击") || label.contains("共鸣技能") || label.contains("小攻击") {
        0.25
    } else {
        0.0
    }
}

fn build_initial_backpack(roster: &[RosterCharacterCard]) -> Vec<BackpackEchoItem> {
    let mut items = Vec::new();
    for ch in roster {
        for sl in &ch.slots {
            items.push(BackpackEchoItem {
                echo_name: sl.echo_name.clone(),
                cost: sl.cost,
                level: 25,
                sonata_set: sl.sonata_set.clone(),
                main_stat_text: sl.main_stat_text.clone(),
                score: sl.score,
                grade: sl.grade.clone(),
                equipped_by: Some(ch.character_id.clone()),
                substats: sl
                    .substats
                    .iter()
                    .map(|(l, v, t, tot, sc)| {
                        (l.clone(), v.clone(), *t, *tot, *sc, infer_substat_weight(l))
                    })
                    .collect(),
            });
        }
    }
    // Add recorded echoes from real screenshots (equipped by Phrolova & Xin + 1 unequipped spare)
    items.push(BackpackEchoItem {
        echo_name: "梦魇·赫卡忒".into(),
        cost: 4,
        level: 25,
        sonata_set: "幽夜隐匿之帷".into(),
        main_stat_text: "暴击伤害 44.0%".into(),
        score: 68.4,
        grade: "S".into(),
        equipped_by: Some("phrolova".into()),
        substats: vec![
            ("暴击伤害".into(), "18.6%".into(), 6, 8, 23.9, 1.0),
            ("攻击%".into(), "8.6%".into(), 4, 8, 14.0, 0.70),
            ("共鸣解放伤害加成".into(), "7.9%".into(), 3, 8, 6.5, 0.35),
            ("普攻伤害加成".into(), "9.4%".into(), 5, 8, 12.0, 0.55),
            ("防御（小防御）".into(), "50".into(), 2, 4, 0.0, 0.0),
        ],
    });
    items.push(BackpackEchoItem {
        echo_name: "解形煞".into(),
        cost: 3,
        level: 25,
        sonata_set: "衔梦照世之心".into(),
        main_stat_text: "导电伤害加成 30.0%".into(),
        score: 75.6,
        grade: "SS".into(),
        equipped_by: Some("1311".into()),
        substats: vec![
            ("攻击%".into(), "10.9%".into(), 7, 8, 17.8, 0.70),
            ("共鸣效率".into(), "6.8%".into(), 1, 8, 5.8, 0.35),
            ("共鸣技能伤害加成".into(), "9.4%".into(), 5, 8, 13.5, 0.60),
            ("暴击率".into(), "7.5%".into(), 3, 8, 19.3, 1.0),
            ("暴击伤害".into(), "13.8%".into(), 2, 8, 17.8, 1.0),
        ],
    });
    items.push(BackpackEchoItem {
        echo_name: "风鳞蜃甲".into(),
        cost: 3,
        level: 15,
        sonata_set: "雪落无声之愿".into(),
        main_stat_text: "冷凝伤害加成 30.0%".into(),
        score: 48.2,
        grade: "B".into(),
        equipped_by: None,
        substats: vec![
            ("暴击率".into(), "9.3%".into(), 6, 8, 23.9, 1.0),
            ("暴击伤害".into(), "17.4%".into(), 5, 8, 22.4, 1.0),
            ("防御%".into(), "10.0%".into(), 3, 8, 0.0, 0.0),
        ],
    });
    items
}

fn build_initial_sync_logs() -> Vec<SyncLogItem> {
    vec![
        SyncLogItem {
            timestamp: "00:48:56".into(),
            page_type: "WeaponPage".into(),
            character_name: "绯雪".into(),
            summary: "武器 灼霜 Lv 90/90 (1阶)".into(),
            status: "已入库".into(),
            fingerprint: None,
        },
        SyncLogItem {
            timestamp: "00:47:50".into(),
            page_type: "ResonanceChainPage".into(),
            character_name: "绯雪".into(),
            summary: "共鸣链 S6 激活 (6/6 节点金光)".into(),
            status: "已入库".into(),
            fingerprint: None,
        },
        SyncLogItem {
            timestamp: "00:47:17".into(),
            page_type: "BackpackEcho".into(),
            character_name: "弗洛洛".into(),
            summary: "赫卡忒 4C +25 · 暴伤 44.0% · 5 条副词条".into(),
            status: "阅后即焚".into(),
            fingerprint: Some("赫卡忒|4|crit_dmg:44.0".into()),
        },
        SyncLogItem {
            timestamp: "18:40:54".into(),
            page_type: "EchoDetail".into(),
            character_name: "绯雪".into(),
            summary: "风鳞蜃甲 3C +25 · 冷凝 30.0% · 70.9分 (S)".into(),
            status: "已入库".into(),
            fingerprint: Some("风鳞蜃甲|3|glacio_dmg:30.0".into()),
        },
    ]
}
