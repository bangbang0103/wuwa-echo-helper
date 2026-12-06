use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::types::DetectionResponse;

const SCHEMA_SQL: &str = include_str!("schema.sql");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredCharacterProfile {
    pub character_id: String,
    pub sequence: u8,
    pub weapon_id: Option<String>,
    pub weapon_name: Option<String>,
    pub weapon_level: Option<String>,
    pub weapon_rank: u8,
    pub equipped_echo_count: usize,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncEventRecord {
    pub id: i64,
    pub event_type: String,
    pub character_id: Option<String>,
    pub summary: String,
    pub created_at: i64,
}

pub struct LocalArchive {
    conn: Connection,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Deterministic fingerprint: `echo_name|cost|main_stat|sorted_substats`
pub fn compute_echo_fingerprint(det: &DetectionResponse) -> String {
    let name = det.echo_name.as_deref().unwrap_or("unknown");
    let cost = det.cost.unwrap_or(0);
    let main = det
        .main_stat
        .as_ref()
        .map(|m| format!("{}:{:.1}", m.key, m.value))
        .unwrap_or_else(|| "none".to_string());
    let mut subs: Vec<String> = det
        .substats
        .iter()
        .map(|s| format!("{}:{:.1}", s.key, s.snapped_value))
        .collect();
    subs.sort();
    format!("{}|{}|{}|{}", name, cost, main, subs.join(","))
}

impl LocalArchive {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("failed to open SQLite archive {}", db_path.display()))?;
        conn.execute_batch(SCHEMA_SQL)
            .context("failed to initialize SQLite schema")?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self { conn })
    }

    pub fn upsert_character_sequence(&self, character_id: &str, sequence: u8) -> Result<()> {
        let ts = now_unix();
        let seq = sequence.min(6) as i64;
        self.conn.execute(
            "INSERT INTO characters_profile (character_id, sequence, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(character_id) DO UPDATE SET
                sequence = excluded.sequence,
                updated_at = excluded.updated_at",
            params![character_id, seq, ts],
        )?;
        self.record_sync_event(
            "sequence",
            Some(character_id),
            &format!("同步共鸣链：S{}", seq),
        )?;
        Ok(())
    }

    pub fn upsert_character_weapon(
        &self,
        character_id: &str,
        weapon_id: Option<&str>,
        weapon_name: &str,
        weapon_level: Option<&str>,
        weapon_rank: u8,
    ) -> Result<()> {
        let ts = now_unix();
        let rank = weapon_rank.clamp(1, 5) as i64;
        self.conn.execute(
            "INSERT INTO characters_profile (character_id, weapon_id, weapon_name, weapon_level, weapon_rank, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(character_id) DO UPDATE SET
                weapon_id = excluded.weapon_id,
                weapon_name = excluded.weapon_name,
                weapon_level = excluded.weapon_level,
                weapon_rank = excluded.weapon_rank,
                updated_at = excluded.updated_at",
            params![character_id, weapon_id, weapon_name, weapon_level, rank, ts],
        )?;
        self.record_sync_event(
            "weapon",
            Some(character_id),
            &format!("同步武器：{}（{}阶）", weapon_name, rank),
        )?;
        Ok(())
    }

    /// PRD §4.2: Slot-bound overwrite for equipped echoes `(character_id, slot_index 1..=5)`.
    /// Any echo previously bound to that slot is automatically demoted to `cached`.
    pub fn sync_equipped_echo(
        &self,
        character_id: &str,
        slot_index: u8,
        det: &DetectionResponse,
    ) -> Result<String> {
        let ts = now_unix();
        let fp = compute_echo_fingerprint(det);
        let slot = slot_index.clamp(1, 5) as i64;

        // Ensure character profile row exists
        self.conn.execute(
            "INSERT OR IGNORE INTO characters_profile (character_id, sequence, updated_at) VALUES (?1, 0, ?2)",
            params![character_id, ts],
        )?;

        // Demote any previous echo occupying this (character_id, slot_index)
        self.conn.execute(
            "UPDATE echoes_inventory
             SET status = 'cached', equipped_character_id = NULL, slot_index = NULL
             WHERE equipped_character_id = ?1 AND slot_index = ?2 AND fingerprint != ?3",
            params![character_id, slot, fp],
        )?;

        let main_json = serde_json::to_string(&det.main_stat)?;
        let subs_json = serde_json::to_string(&det.substats)?;
        let echo_name = det.echo_name.as_deref().unwrap_or("未知声骸");

        self.conn.execute(
            "INSERT INTO echoes_inventory (
                fingerprint, echo_name, cost, level, sonata_set,
                main_stat_json, substats_json, status,
                equipped_character_id, slot_index, first_seen_at, last_seen_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'equipped', ?8, ?9, ?10, ?10)
             ON CONFLICT(fingerprint) DO UPDATE SET
                level = excluded.level,
                sonata_set = excluded.sonata_set,
                main_stat_json = excluded.main_stat_json,
                substats_json = excluded.substats_json,
                status = 'equipped',
                equipped_character_id = excluded.equipped_character_id,
                slot_index = excluded.slot_index,
                last_seen_at = excluded.last_seen_at",
            params![
                fp,
                echo_name,
                det.cost.unwrap_or(0) as i64,
                det.level.unwrap_or(0) as i64,
                det.sonata_set,
                main_json,
                subs_json,
                character_id,
                slot,
                ts,
            ],
        )?;

        self.record_sync_event(
            "echo_equipped",
            Some(character_id),
            &format!("同步 {} 号位声骸：{} ({}C)", slot, echo_name, det.cost.unwrap_or(0)),
        )?;
        Ok(fp)
    }

    /// Manually pin/favorite an unequipped backpack echo.
    pub fn pin_echo(&self, det: &DetectionResponse) -> Result<String> {
        let ts = now_unix();
        let fp = compute_echo_fingerprint(det);
        let main_json = serde_json::to_string(&det.main_stat)?;
        let subs_json = serde_json::to_string(&det.substats)?;
        let echo_name = det.echo_name.as_deref().unwrap_or("未知声骸");

        self.conn.execute(
            "INSERT INTO echoes_inventory (
                fingerprint, echo_name, cost, level, sonata_set,
                main_stat_json, substats_json, status,
                equipped_character_id, slot_index, first_seen_at, last_seen_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pinned', NULL, NULL, ?8, ?8)
             ON CONFLICT(fingerprint) DO UPDATE SET
                status = CASE WHEN status = 'equipped' THEN 'equipped' ELSE 'pinned' END,
                last_seen_at = excluded.last_seen_at",
            params![
                fp,
                echo_name,
                det.cost.unwrap_or(0) as i64,
                det.level.unwrap_or(0) as i64,
                det.sonata_set,
                main_json,
                subs_json,
                ts,
            ],
        )?;
        Ok(fp)
    }

    /// Marks `cached` echoes unseen for more than `stale_days` as `stale`.
    pub fn mark_stale_cached_echoes(&self, stale_days: i64) -> Result<usize> {
        let cutoff = now_unix() - stale_days * 86400;
        let count = self.conn.execute(
            "UPDATE echoes_inventory SET status = 'stale'
             WHERE status = 'cached' AND last_seen_at < ?1",
            params![cutoff],
        )?;
        Ok(count)
    }

    /// Deletes all `cached` and `stale` unequipped echoes.
    pub fn clear_unequipped_cache(&self) -> Result<usize> {
        let count = self.conn.execute(
            "DELETE FROM echoes_inventory WHERE status IN ('cached', 'stale')",
            [],
        )?;
        Ok(count)
    }

    pub fn list_character_roster(&self) -> Result<Vec<StoredCharacterProfile>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.character_id, c.sequence, c.weapon_id, c.weapon_name, c.weapon_level, c.weapon_rank, c.updated_at,
                    (SELECT COUNT(*) FROM echoes_inventory e WHERE e.equipped_character_id = c.character_id AND e.status = 'equipped')
             FROM characters_profile c
             ORDER BY c.updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(StoredCharacterProfile {
                character_id: row.get(0)?,
                sequence: row.get::<_, i64>(1)? as u8,
                weapon_id: row.get(2)?,
                weapon_name: row.get(3)?,
                weapon_level: row.get(4)?,
                weapon_rank: row.get::<_, Option<i64>>(5)?.unwrap_or(1) as u8,
                updated_at: row.get(6)?,
                equipped_echo_count: row.get::<_, i64>(7)? as usize,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_recent_sync_events(&self, limit: usize) -> Result<Vec<SyncEventRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, event_type, character_id, summary, created_at
             FROM sync_events ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(SyncEventRecord {
                id: row.get(0)?,
                event_type: row.get(1)?,
                character_id: row.get(2)?,
                summary: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    fn record_sync_event(
        &self,
        event_type: &str,
        character_id: Option<&str>,
        summary: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sync_events (event_type, character_id, summary, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![event_type, character_id, summary, now_unix()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BBox, DetectedMainStat, LayoutAnchors, ScreenType, TimingBreakdown};

    fn dummy_echo(name: &str, cost: u8) -> DetectionResponse {
        let b = BBox { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 };
        DetectionResponse {
            ok: true,
            engine: "test".into(),
            pipeline_used: "roi".into(),
            image_width: 2560,
            image_height: 1440,
            aspect_ratio: 1.78,
            screen_type: ScreenType::EchoDetail,
            echo_name: Some(name.into()),
            cost: Some(cost),
            level: Some(25),
            main_stat: Some(DetectedMainStat {
                key: "crit_rate".into(),
                label: "暴击率".into(),
                value: 22.0,
                is_percent: true,
                raw_text: "暴击 22.0%".into(),
                bbox: b,
            }),
            fixed_secondary: Some("攻击 150".into()),
            substats: vec![],
            sonata_set: Some("雪落无声之愿".into()),
            character_id: Some("feixue".into()),
            character_name: Some("绯雪".into()),
            character_source: None,
            character_profile: None,
            weapon_info: None,
            resonance_chain: None,
            anchors: LayoutAnchors::default(),
            boxes: vec![],
            correction_logs: vec![],
            timing: TimingBreakdown { decode_ms: 0, det_ms: 0, rec_ms: 0, layout_parse_ms: 0, total_ms: 0 },
        }
    }

    #[test]
    fn slot_bound_overwrite_and_lifecycle() {
        let archive = LocalArchive::open_in_memory().unwrap();
        archive.upsert_character_sequence("feixue", 6).unwrap();
        archive.upsert_character_weapon("feixue", Some("21020015"), "灼霜", Some("Lv 90/90"), 1).unwrap();

        let e1 = dummy_echo("共鸣回响·鸣式·虚造神型", 4);
        let e2 = dummy_echo("赫卡忒", 4);
        archive.sync_equipped_echo("feixue", 1, &e1).unwrap();
        archive.sync_equipped_echo("feixue", 1, &e2).unwrap();

        let roster = archive.list_character_roster().unwrap();
        assert_eq!(roster.len(), 1);
        assert_eq!(roster[0].sequence, 6);
        assert_eq!(roster[0].equipped_echo_count, 1);

        // Old echo demoted to cached -> cleared by clear_unequipped_cache
        let cleared = archive.clear_unequipped_cache().unwrap();
        assert_eq!(cleared, 1);
    }
}
