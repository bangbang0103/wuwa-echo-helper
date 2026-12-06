use std::env;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Result};
use serde::Deserialize;
use wuwa_echo_helper::{
    collect_sorted_images, evaluate_echo, recommend_characters_for_echo,
    replay_screenshot_sequence, EchoOcrEngine, EngineConfig, FullAnalysisResponse, GameDatabase,
    LocalArchive, OcrMode, ScoreRequest, ScreenType,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StdioRequest {
    image_path: String,
    character: Option<String>,
    #[serde(default)]
    sequence: u8,
    weapon: Option<String>,
    #[serde(default)]
    dynamic: bool,
}

fn print_usage() {
    eprintln!(
        "Usage: wuwa-echo-scorer [OPTIONS] <image_path>\n\
         \n\
         Options:\n\
           --models <dir>         PP-OCRv4 models dir (default: models/ppocrv4)\n\
           --data <dir>           Game database dir (default: data)\n\
           --roi <path>           ROI presets TOML (default: config/roi_presets.toml)\n\
           --mode <auto|roi|dbnet> OCR pipeline mode (default: auto = ROI+SVTR primary, DBNet fallback)\n\
           --character <name|id>  Override target character for scoring (e.g. 绯雪 / feixue)\n\
           --sequence <0..6>      Character resonance chain / sequence level (default: 0)\n\
           --weapon <name|id>     Weapon name/id for dynamic weight derivation\n\
           --dynamic              Use PRD §5 P_base marginal perturbation dynamic weights\n\
           --recommend            Show Top-3 cross-character fit recommendations\n\
           --archive <sqlite>     Sync recognized echo/weapon/sequence to local SQLite DB\n\
           --slot <1..5>          Echo slot index when syncing equipped echo to SQLite\n\
           --replay <dir>         Debug mode: replay ordered screenshots through SyncStateMachine\n\
           --debug-crops <dir>    Save cropped ROI images for coordinate calibration\n\
           --json                 Output raw JSON instead of human-readable report\n\
           --serve-stdio          Run as JSON-lines stdio server\n\
           -h, --help             Show this help"
    );
}

fn print_pretty_report(resp: &FullAnalysisResponse) {
    let det = &resp.detection;
    println!("============================================================");
    println!(" 鸣潮声骸助手 · 识别与评分报告");
    println!("============================================================");
    println!(
        " 引擎流水线 : {} | 画面: {:?} ({}x{})",
        det.pipeline_used, det.screen_type, det.image_width, det.image_height
    );
    println!(
        " 耗时       : 总计 {}ms (解码 {}ms / Det {}ms / SVTR {}ms / 解析 {}ms)",
        det.timing.total_ms,
        det.timing.decode_ms,
        det.timing.det_ms,
        det.timing.rec_ms,
        det.timing.layout_parse_ms
    );

    if let Some(wp) = &det.weapon_info {
        println!("------------------------------------------------------------");
        println!(" 武器名称   : {} (ID: {})", wp.weapon_name, wp.weapon_id.as_deref().unwrap_or("未匹配"));
        println!(" 武器等级   : {}", wp.level_text.as_deref().unwrap_or("未知"));
        println!(" 谐振阶数   : {} 阶", wp.refinement_rank.map(|r| r.to_string()).unwrap_or_else(|| "?".into()));
        println!("============================================================");
        return;
    }

    if let Some(rc) = &det.resonance_chain {
        println!("------------------------------------------------------------");
        println!(" 共鸣链激活 : {} 链 (S{})", rc.activated_nodes, rc.activated_nodes);
        println!(" 节点金光值 : {:?}", rc.node_gold_scores);
        println!("============================================================");
        return;
    }

    println!("------------------------------------------------------------");
    println!(" 声骸名称   : {}", det.echo_name.as_deref().unwrap_or("未识别"));
    println!(
        " COST / 等级: {}C / +{}",
        det.cost.map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
        det.level.map(|l| l.to_string()).unwrap_or_else(|| "?".into())
    );
    println!(" 合鸣套装   : {}", det.sonata_set.as_deref().unwrap_or("未识别"));
    if let Some(ms) = &det.main_stat {
        let suffix = if ms.is_percent { "%" } else { "" };
        println!(" 主词条     : {} {:.1}{}", ms.label, ms.value, suffix);
    } else {
        println!(" 主词条     : 未识别");
    }
    if let Some(sec) = &det.fixed_secondary {
        println!(" 固定副主   : {}", sec);
    }
    println!(
        " 识别角色   : {}",
        det.character_name.as_deref().unwrap_or("未识别（可用 --character 指定）")
    );

    println!("------------------------------------------------------------");
    println!(" 已解锁副词条 ({}/5):", det.substats.len());
    if det.substats.is_empty() {
        println!("   (无)");
    } else if let Some(score) = &resp.score {
        for s in &score.substat_details {
            let val_str = if s.is_percent {
                format!("{:.1}%", s.snapped_value)
            } else {
                format!("{}", s.snapped_value.round() as i64)
            };
            println!(
                "   - {:<12} {:>6}  [{}/{}档 · {}]  权重 {:.2}  贡献 +{:.1}分",
                s.label, val_str, s.tier_index, s.total_tiers, s.tier_grade, s.weight, s.contribution_pct
            );
        }
    } else {
        for s in &det.substats {
            let val_str = if s.is_percent {
                format!("{:.1}%", s.snapped_value)
            } else {
                format!("{}", s.snapped_value.round() as i64)
            };
            println!("   - {:<12} {:>6}  [{}/{}档]", s.label, val_str, s.tier_index, s.total_tiers);
        }
    }

    if let Some(score) = &resp.score {
        println!("============================================================");
        println!(" 评分角色   : {}（{} · S{} 命）", score.character_name, score.element, score.sequence);
        println!(" 主词条门控 : {}", score.main_stat_note);
        if let Some(sonata_ok) = score.sonata_recommended {
            println!(" 套装契合   : {}", if sonata_ok { "推荐套装" } else { "非核心推荐套装" });
        }
        println!(" 综合评分   : {:.2} / 100   评级: 【{}】", score.final_score, score.grade);

        if let Some(adv) = &score.unmaxed_advice {
            println!("------------------------------------------------------------");
            println!(" 未满级建议 : {}（{}）", adv.verdict, adv.reason);
        }
    }

    if !resp.cross_character_matches.is_empty() {
        println!("------------------------------------------------------------");
        println!(" 跨角色防误融推荐 Top-{}:", resp.cross_character_matches.len());
        for m in &resp.cross_character_matches {
            println!("   * {}（{}） -> {:.2} 分 【{}】", m.character_name, m.element, m.score, m.grade);
        }
    }
    println!("============================================================");
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    let mut models_dir = PathBuf::from("models/ppocrv4");
    let mut data_dir = PathBuf::from("data");
    let mut roi_config_path = PathBuf::from("config/roi_presets.toml");
    let mut mode = OcrMode::Auto;
    let mut character_override: Option<String> = None;
    let mut weapon_override: Option<String> = None;
    let mut sequence: u8 = 0;
    let mut use_dynamic = false;
    let mut show_recommend = false;
    let mut archive_path: Option<PathBuf> = None;
    let mut replay_dir: Option<PathBuf> = None;
    let mut echo_slot: u8 = 1;
    let mut debug_crops_dir: Option<PathBuf> = None;
    let mut json_output = false;
    let mut serve_stdio = false;
    let mut image_path: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_usage();
                return Ok(());
            }
            "--models" => { i += 1; if i < args.len() { models_dir = PathBuf::from(&args[i]); } }
            "--data" => { i += 1; if i < args.len() { data_dir = PathBuf::from(&args[i]); } }
            "--roi" => { i += 1; if i < args.len() { roi_config_path = PathBuf::from(&args[i]); } }
            "--mode" => {
                i += 1;
                if i < args.len() {
                    mode = match args[i].as_str() {
                        "auto" => OcrMode::Auto,
                        "roi" => OcrMode::RoiOnly,
                        "dbnet" => OcrMode::DbNetFallback,
                        other => bail!("invalid --mode '{}', expected auto|roi|dbnet", other),
                    };
                }
            }
            "--character" => { i += 1; if i < args.len() { character_override = Some(args[i].clone()); } }
            "--weapon" => { i += 1; if i < args.len() { weapon_override = Some(args[i].clone()); } }
            "--sequence" => { i += 1; if i < args.len() { sequence = args[i].parse::<u8>().unwrap_or(0).min(6); } }
            "--dynamic" => { use_dynamic = true; }
            "--recommend" => { show_recommend = true; }
            "--archive" => { i += 1; if i < args.len() { archive_path = Some(PathBuf::from(&args[i])); } }
            "--replay" => { i += 1; if i < args.len() { replay_dir = Some(PathBuf::from(&args[i])); } }
            "--slot" => { i += 1; if i < args.len() { echo_slot = args[i].parse::<u8>().unwrap_or(1).clamp(1, 5); } }
            "--debug-crops" => { i += 1; if i < args.len() { debug_crops_dir = Some(PathBuf::from(&args[i])); } }
            "--json" => { json_output = true; }
            "--serve-stdio" => { serve_stdio = true; }
            other if !other.starts_with("--") => { image_path = Some(PathBuf::from(other)); }
            unknown => bail!("unknown argument: {}", unknown),
        }
        i += 1;
    }

    let db = Arc::new(GameDatabase::load_from_dir(&data_dir)?);
    let mut engine = EchoOcrEngine::load(
        Arc::clone(&db),
        EngineConfig {
            models_dir: models_dir.clone(),
            roi_config_path,
            mode,
            intra_threads: 4,
            debug_crops_dir,
        },
    )?;

    if serve_stdio {
        let stdin = io::stdin();
        let mut stdout = io::stdout();
        eprintln!("[wuwa-echo-scorer] ready (models={})", models_dir.display());
        for line_res in stdin.lock().lines() {
            let line = match line_res {
                Ok(l) => l,
                Err(_) => break,
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let response_json = match serde_json::from_str::<StdioRequest>(trimmed) {
                Ok(req) => match engine.detect_image_file(Path::new(&req.image_path)) {
                    Ok(detection) => {
                        let score = evaluate_echo(
                            &db,
                            &detection,
                            &ScoreRequest {
                                character_override: req.character.as_deref(),
                                sequence: req.sequence,
                                weapon_override: req.weapon.as_deref(),
                                use_dynamic_weights: req.dynamic,
                            },
                        )
                        .ok();
                        let cross = if matches!(detection.screen_type, ScreenType::BackpackEcho) {
                            recommend_characters_for_echo(&db, &detection, 3)
                        } else {
                            Vec::new()
                        };
                        serde_json::to_string(&FullAnalysisResponse {
                            detection,
                            score,
                            cross_character_matches: cross,
                        })?
                    }
                    Err(err) => serde_json::json!({ "ok": false, "error": format!("{:#}", err) }).to_string(),
                },
                Err(err) => serde_json::json!({ "ok": false, "error": format!("invalid request JSON: {}", err) }).to_string(),
            };
            writeln!(stdout, "{}", response_json)?;
            stdout.flush()?;
        }
        return Ok(());
    }

    if let Some(dir) = &replay_dir {
        let images = collect_sorted_images(dir)?;
        let archive = match &archive_path {
            Some(p) => LocalArchive::open(p)?,
            None => LocalArchive::open_in_memory()?,
        };
        let summary = replay_screenshot_sequence(
            &mut engine,
            &db,
            &archive,
            &images,
            character_override.as_deref(),
        )?;
        if json_output {
            println!("{}", serde_json::to_string_pretty(&summary)?);
        } else {
            println!("============================================================");
            println!(
                " 序列截图回放 Debug 报告（共 {} 帧，触发入库 {} 帧，建档角色 {} 名）",
                summary.total_frames, summary.mutated_frames, summary.final_roster_count
            );
            println!("============================================================");
            for fr in &summary.frames {
                println!(
                    " [{:02}] {:<32} | {:<18?} | {:>4}ms | {:<24} | {}",
                    fr.frame_index,
                    fr.image_file,
                    fr.sync_result.screen_type,
                    fr.elapsed_ms,
                    fr.sync_result.action,
                    fr.sync_result.detail
                );
            }
            println!("------------------------------------------------------------");
            for r in archive.list_character_roster()? {
                println!(
                    " 建档结果: {} | S{} | 武器: {} ({}阶) | 已录声骸: {}/5",
                    r.character_id,
                    r.sequence,
                    r.weapon_name.as_deref().unwrap_or("未录"),
                    r.weapon_rank,
                    r.equipped_echo_count
                );
            }
            println!("============================================================");
        }
        return Ok(());
    }

    let Some(path) = image_path else {
        print_usage();
        bail!("missing <image_path>");
    };

    let detection = engine.detect_image_file(&path)?;
    let score = if matches!(
        detection.screen_type,
        ScreenType::EchoDetail | ScreenType::BackpackEcho | ScreenType::EchoEnhance
    ) {
        evaluate_echo(
            &db,
            &detection,
            &ScoreRequest {
                character_override: character_override.as_deref(),
                sequence,
                weapon_override: weapon_override.as_deref(),
                use_dynamic_weights: use_dynamic,
            },
        )
        .ok()
    } else {
        None
    };

    let cross_character_matches = if show_recommend || detection.screen_type == ScreenType::BackpackEcho {
        recommend_characters_for_echo(&db, &detection, 3)
    } else {
        Vec::new()
    };

    // Optional SQLite archive sync
    if let Some(db_path) = &archive_path {
        let archive = LocalArchive::open(db_path)?;
        let char_id = character_override
            .as_deref()
            .and_then(|q| db.find_character(q).map(|c| c.id.as_str()))
            .or(detection.character_id.as_deref());

        if let (Some(cid), Some(rc)) = (char_id, &detection.resonance_chain) {
            archive.upsert_character_sequence(cid, rc.activated_nodes)?;
        } else if let (Some(cid), Some(wp)) = (char_id, &detection.weapon_info) {
            archive.upsert_character_weapon(
                cid,
                wp.weapon_id.as_deref(),
                &wp.weapon_name,
                wp.level_text.as_deref(),
                wp.refinement_rank.unwrap_or(1),
            )?;
        } else if let Some(cid) = char_id {
            if matches!(detection.screen_type, ScreenType::EchoDetail | ScreenType::BackpackEcho) {
                archive.sync_equipped_echo(cid, echo_slot, &detection)?;
            }
        }
    }

    let full = FullAnalysisResponse {
        detection,
        score,
        cross_character_matches,
    };
    if json_output {
        println!("{}", serde_json::to_string_pretty(&full)?);
    } else {
        print_pretty_report(&full);
    }
    Ok(())
}
