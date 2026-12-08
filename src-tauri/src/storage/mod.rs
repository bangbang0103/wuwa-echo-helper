use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::logging;
use crate::types::{DetectedMainStat, DetectedSubstat, DetectionResponse};

const SCHEMA_SQL: &str = include_str!("schema.sql");
pub const DEFAULT_UID: &str = "default";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountRecord {
    pub uid: String,
    pub player_name: String,
    pub server_id: Option<String>,
    pub avatar_path: Option<String>,
    pub last_seen_at: i64,
    pub kuro_last_sync_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredCharacterProfile {
    pub uid: String,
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
    pub uid: String,
    pub event_type: String,
    pub character_id: Option<String>,
    pub summary: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotSyncOutcome {
    InsertedOrUpdated(String),
    Unchanged(String),
    PreservedRecentVision(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredEchoRecord {
    pub uid: String,
    pub fingerprint: String,
    pub echo_name: String,
    pub cost: u8,
    pub level: u8,
    pub sonata_set: Option<String>,
    pub main_stat: Option<DetectedMainStat>,
    pub substats: Vec<DetectedSubstat>,
    pub status: String,
    pub equipped_character_id: Option<String>,
    pub slot_index: Option<u8>,
    pub source: String,
    pub needs_metadata_update: bool,
    pub last_seen_at: i64,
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

fn normalize_uid(uid: &str) -> &str {
    let t = uid.trim();
    if t.is_empty() {
        DEFAULT_UID
    } else {
        t
    }
}

/// Deterministic SHA-256 fingerprint over:
/// `echo_name|cost|sonata_set|main_stat|sorted_substats` (cold-start design §4.2).
pub fn compute_echo_fingerprint(det: &DetectionResponse) -> String {
    let name = det.echo_name.as_deref().unwrap_or("unknown");
    let cost = det.cost.unwrap_or(0);
    let sonata = det.sonata_set.as_deref().unwrap_or("none");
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
    let canonical = format!("{}|{}|{}|{}|{}", name, cost, sonata, main, subs.join(","));
    let digest = Sha256::digest(canonical.as_bytes());
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    hex
}

fn ensure_column(conn: &Connection, table: &str, col: &str, ddl_type: &str) {
    let sql = format!("ALTER TABLE {} ADD COLUMN {} {}", table, col, ddl_type);
    let _ = conn.execute(&sql, []);
}

fn run_migrations(conn: &Connection) -> Result<()> {
    ensure_column(conn, "accounts", "avatar_path", "TEXT");
    // Check if characters_profile uses legacy single-column PK (no `uid` in PK)
    let table_sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='characters_profile'",
            [],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(sql) = table_sql {
        if !sql.contains("PRIMARY KEY (uid, character_id)") {
            logging::log_info(
                "storage",
                "migrating legacy SQLite tables to UID-bound schema",
            );
            ensure_column(
                conn,
                "characters_profile",
                "source",
                "TEXT NOT NULL DEFAULT 'vision'",
            );
            ensure_column(
                conn,
                "characters_profile",
                "needs_metadata_update",
                "INTEGER NOT NULL DEFAULT 0",
            );
            ensure_column(
                conn,
                "echoes_inventory",
                "source",
                "TEXT NOT NULL DEFAULT 'vision'",
            );
            ensure_column(
                conn,
                "echoes_inventory",
                "needs_metadata_update",
                "INTEGER NOT NULL DEFAULT 0",
            );

            conn.execute_batch(
                "ALTER TABLE characters_profile RENAME TO _legacy_characters_profile;
                 ALTER TABLE echoes_inventory RENAME TO _legacy_echoes_inventory;
                 ALTER TABLE teams RENAME TO _legacy_teams;
                 ALTER TABLE sync_events RENAME TO _legacy_sync_events;",
            )?;
            conn.execute_batch(SCHEMA_SQL)?;
            conn.execute_batch(
                "INSERT OR IGNORE INTO characters_profile (uid, character_id, sequence, weapon_id, weapon_name, weapon_level, weapon_rank, source, needs_metadata_update, updated_at)
                 SELECT 'default', character_id, sequence, weapon_id, weapon_name, weapon_level, weapon_rank, source, needs_metadata_update, updated_at FROM _legacy_characters_profile;
                 INSERT OR IGNORE INTO echoes_inventory (uid, fingerprint, echo_name, cost, level, sonata_set, main_stat_json, substats_json, status, equipped_character_id, slot_index, source, needs_metadata_update, first_seen_at, last_seen_at)
                 SELECT 'default', fingerprint, echo_name, cost, level, sonata_set, main_stat_json, substats_json, status, equipped_character_id, slot_index, source, needs_metadata_update, first_seen_at, last_seen_at FROM _legacy_echoes_inventory;
                 INSERT OR IGNORE INTO teams (uid, team_id, name, slot1_char_id, slot2_char_id, slot3_char_id, is_template, updated_at)
                 SELECT 'default', team_id, name, slot1_char_id, slot2_char_id, slot3_char_id, is_template, updated_at FROM _legacy_teams;
                 INSERT INTO sync_events (uid, event_type, character_id, summary, created_at)
                 SELECT 'default', event_type, character_id, summary, created_at FROM _legacy_sync_events;
                 DROP TABLE _legacy_characters_profile;
                 DROP TABLE _legacy_echoes_inventory;
                 DROP TABLE _legacy_teams;
                 DROP TABLE _legacy_sync_events;",
            )?;
        }
    }
    Ok(())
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
        run_migrations(&conn)?;
        logging::log_info(
            "storage",
            &format!("opened SQLite archive {}", db_path.display()),
        );
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        run_migrations(&conn)?;
        Ok(Self { conn })
    }

    /// Upserts an account (`uid`, optional `player_name`, optional `server_id`).
    /// Existing non-empty `player_name` is preserved when `player_name` is `None`.
    pub fn upsert_account(
        &self,
        uid: &str,
        player_name: Option<&str>,
        server_id: Option<&str>,
    ) -> Result<()> {
        let uid = normalize_uid(uid);
        let ts = now_unix();
        let pname = player_name.unwrap_or("").trim();
        self.conn.execute(
            "INSERT INTO accounts (uid, player_name, server_id, last_seen_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(uid) DO UPDATE SET
                player_name = CASE WHEN excluded.player_name != '' THEN excluded.player_name ELSE accounts.player_name END,
                server_id = COALESCE(excluded.server_id, accounts.server_id),
                last_seen_at = excluded.last_seen_at",
            params![uid, pname, server_id, ts],
        )?;
        logging::log_info(
            "storage",
            &format!(
                "upsert_account uid={} player_name={}",
                uid,
                if pname.is_empty() { "-" } else { pname }
            ),
        );
        Ok(())
    }

    pub fn update_account_avatar(&self, uid: &str, avatar_path: &str) -> Result<()> {
        let uid = normalize_uid(uid);
        self.upsert_account(uid, None, None)?;
        self.conn.execute(
            "UPDATE accounts SET avatar_path = ?1 WHERE uid = ?2",
            params![avatar_path.trim(), uid],
        )?;
        Ok(())
    }

    pub fn update_account_kuro_sync_time(&self, uid: &str) -> Result<()> {
        let uid = normalize_uid(uid);
        let ts = now_unix();
        self.upsert_account(uid, None, None)?;
        self.conn.execute(
            "UPDATE accounts SET kuro_last_sync_at = ?1 WHERE uid = ?2",
            params![ts, uid],
        )?;
        Ok(())
    }

    pub fn get_account(&self, uid: &str) -> Result<Option<AccountRecord>> {
        let uid = normalize_uid(uid);
        self.conn
            .query_row(
                "SELECT uid, player_name, server_id, avatar_path, last_seen_at, kuro_last_sync_at
                 FROM accounts WHERE uid = ?1",
                params![uid],
                |row| {
                    Ok(AccountRecord {
                        uid: row.get(0)?,
                        player_name: row.get(1)?,
                        server_id: row.get(2)?,
                        avatar_path: row.get(3)?,
                        last_seen_at: row.get(4)?,
                        kuro_last_sync_at: row.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn list_accounts(&self) -> Result<Vec<AccountRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT uid, player_name, server_id, avatar_path, last_seen_at, kuro_last_sync_at
             FROM accounts ORDER BY last_seen_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(AccountRecord {
                uid: row.get(0)?,
                player_name: row.get(1)?,
                server_id: row.get(2)?,
                avatar_path: row.get(3)?,
                last_seen_at: row.get(4)?,
                kuro_last_sync_at: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Clears all character profiles and equipped echoes for `uid` prior to full KuroBBS overwrite sync.
    pub fn clear_account_character_data(&self, uid: &str) -> Result<()> {
        let uid = normalize_uid(uid);
        self.conn.execute(
            "DELETE FROM characters_profile WHERE uid = ?1",
            params![uid],
        )?;
        self.conn.execute(
            "DELETE FROM echoes_inventory WHERE uid = ?1 AND status = 'equipped'",
            params![uid],
        )?;
        logging::log_info(
            "storage",
            &format!(
                "cleared character & equipped echo data for uid={} before overwrite sync",
                uid
            ),
        );
        Ok(())
    }

    pub fn upsert_character_sequence(
        &self,
        uid: &str,
        character_id: &str,
        sequence: u8,
    ) -> Result<()> {
        self.upsert_character_sequence_with_source(uid, character_id, sequence, "vision", false)
    }

    pub fn upsert_character_sequence_with_source(
        &self,
        uid: &str,
        character_id: &str,
        sequence: u8,
        source: &str,
        needs_metadata_update: bool,
    ) -> Result<()> {
        let uid = normalize_uid(uid);
        let ts = now_unix();
        let seq = sequence.min(6) as i64;
        let needs_flag = if needs_metadata_update { 1i64 } else { 0i64 };
        self.upsert_account(uid, None, None)?;
        self.conn.execute(
            "INSERT INTO characters_profile (uid, character_id, sequence, source, needs_metadata_update, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(uid, character_id) DO UPDATE SET
                sequence = excluded.sequence,
                source = excluded.source,
                needs_metadata_update = MAX(characters_profile.needs_metadata_update, excluded.needs_metadata_update),
                updated_at = excluded.updated_at",
            params![uid, character_id, seq, source, needs_flag, ts],
        )?;
        self.record_sync_event(
            uid,
            "sequence",
            Some(character_id),
            &format!("同步共鸣链：S{} ({})", seq, source),
        )?;
        Ok(())
    }

    pub fn upsert_character_weapon(
        &self,
        uid: &str,
        character_id: &str,
        weapon_id: Option<&str>,
        weapon_name: &str,
        weapon_level: Option<&str>,
        weapon_rank: u8,
    ) -> Result<()> {
        self.upsert_character_weapon_with_source(
            uid,
            character_id,
            weapon_id,
            weapon_name,
            weapon_level,
            weapon_rank,
            "vision",
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_character_weapon_with_source(
        &self,
        uid: &str,
        character_id: &str,
        weapon_id: Option<&str>,
        weapon_name: &str,
        weapon_level: Option<&str>,
        weapon_rank: u8,
        source: &str,
        needs_metadata_update: bool,
    ) -> Result<()> {
        let uid = normalize_uid(uid);
        let ts = now_unix();
        let rank = weapon_rank.clamp(1, 5) as i64;
        let needs_flag = if needs_metadata_update { 1i64 } else { 0i64 };
        self.upsert_account(uid, None, None)?;
        self.conn.execute(
            "INSERT INTO characters_profile (uid, character_id, weapon_id, weapon_name, weapon_level, weapon_rank, source, needs_metadata_update, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(uid, character_id) DO UPDATE SET
                weapon_id = excluded.weapon_id,
                weapon_name = excluded.weapon_name,
                weapon_level = excluded.weapon_level,
                weapon_rank = excluded.weapon_rank,
                source = excluded.source,
                needs_metadata_update = MAX(characters_profile.needs_metadata_update, excluded.needs_metadata_update),
                updated_at = excluded.updated_at",
            params![uid, character_id, weapon_id, weapon_name, weapon_level, rank, source, needs_flag, ts],
        )?;
        self.record_sync_event(
            uid,
            "weapon",
            Some(character_id),
            &format!("同步武器：{}（{}阶 · {}）", weapon_name, rank, source),
        )?;
        Ok(())
    }

    /// PRD §4.2: Slot-bound overwrite for equipped echoes `(uid, character_id, slot_index 1..=5)`.
    pub fn sync_equipped_echo(
        &self,
        uid: &str,
        character_id: &str,
        slot_index: u8,
        det: &DetectionResponse,
    ) -> Result<String> {
        match self.sync_equipped_echo_with_source(
            uid,
            character_id,
            slot_index,
            det,
            "vision",
            false,
            true,
        )? {
            SlotSyncOutcome::InsertedOrUpdated(fp)
            | SlotSyncOutcome::Unchanged(fp)
            | SlotSyncOutcome::PreservedRecentVision(fp) => Ok(fp),
        }
    }

    /// Dual-track slot sync scoped to `uid` with 30-min recent vision protection.
    #[allow(clippy::too_many_arguments)]
    pub fn sync_equipped_echo_with_source(
        &self,
        uid: &str,
        character_id: &str,
        slot_index: u8,
        det: &DetectionResponse,
        source: &str,
        needs_metadata_update: bool,
        force_overwrite: bool,
    ) -> Result<SlotSyncOutcome> {
        let uid = normalize_uid(uid);
        let ts = now_unix();
        let fp = compute_echo_fingerprint(det);
        let slot = slot_index.clamp(1, 5) as i64;
        let needs_flag = if needs_metadata_update { 1i64 } else { 0i64 };

        self.upsert_account(uid, None, None)?;
        self.conn.execute(
            "INSERT OR IGNORE INTO characters_profile (uid, character_id, sequence, source, updated_at)
             VALUES (?1, ?2, 0, ?3, ?4)",
            params![uid, character_id, source, ts],
        )?;

        let existing: Option<(String, String, i64)> = self
            .conn
            .query_row(
                "SELECT fingerprint, source, last_seen_at FROM echoes_inventory
                 WHERE uid = ?1 AND equipped_character_id = ?2 AND slot_index = ?3 AND status = 'equipped'
                 LIMIT 1",
                params![uid, character_id, slot],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        if let Some((prev_fp, prev_src, prev_ts)) = existing {
            if prev_fp == fp {
                self.conn.execute(
                    "UPDATE echoes_inventory SET last_seen_at = ?1 WHERE uid = ?2 AND fingerprint = ?3",
                    params![ts, uid, fp],
                )?;
                return Ok(SlotSyncOutcome::Unchanged(fp));
            }
            if source == "kurobbs"
                && prev_src == "vision"
                && !force_overwrite
                && (ts - prev_ts) <= 1800
            {
                return Ok(SlotSyncOutcome::PreservedRecentVision(prev_fp));
            }
        }

        self.conn.execute(
            "UPDATE echoes_inventory
             SET status = 'cached', equipped_character_id = NULL, slot_index = NULL
             WHERE uid = ?1 AND equipped_character_id = ?2 AND slot_index = ?3 AND fingerprint != ?4",
            params![uid, character_id, slot, fp],
        )?;

        let main_json = serde_json::to_string(&det.main_stat)?;
        let subs_json = serde_json::to_string(&det.substats)?;
        let echo_name = det.echo_name.as_deref().unwrap_or("未知声骸");

        self.conn.execute(
            "INSERT INTO echoes_inventory (
                uid, fingerprint, echo_name, cost, level, sonata_set,
                main_stat_json, substats_json, status,
                equipped_character_id, slot_index, source, needs_metadata_update,
                first_seen_at, last_seen_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'equipped', ?9, ?10, ?11, ?12, ?13, ?13)
             ON CONFLICT(uid, fingerprint) DO UPDATE SET
                level = excluded.level,
                sonata_set = excluded.sonata_set,
                main_stat_json = excluded.main_stat_json,
                substats_json = excluded.substats_json,
                status = 'equipped',
                equipped_character_id = excluded.equipped_character_id,
                slot_index = excluded.slot_index,
                source = excluded.source,
                needs_metadata_update = excluded.needs_metadata_update,
                last_seen_at = excluded.last_seen_at",
            params![
                uid,
                fp,
                echo_name,
                det.cost.unwrap_or(0) as i64,
                det.level.unwrap_or(0) as i64,
                det.sonata_set,
                main_json,
                subs_json,
                character_id,
                slot,
                source,
                needs_flag,
                ts,
            ],
        )?;

        self.record_sync_event(
            uid,
            "echo_equipped",
            Some(character_id),
            &format!(
                "同步 {} 号位声骸：{} ({}C · {})",
                slot,
                echo_name,
                det.cost.unwrap_or(0),
                source
            ),
        )?;
        Ok(SlotSyncOutcome::InsertedOrUpdated(fp))
    }

    pub fn clear_character_slot(
        &self,
        uid: &str,
        character_id: &str,
        slot_index: u8,
    ) -> Result<usize> {
        let uid = normalize_uid(uid);
        let slot = slot_index.clamp(1, 5) as i64;
        let count = self.conn.execute(
            "UPDATE echoes_inventory
             SET status = 'cached', equipped_character_id = NULL, slot_index = NULL
             WHERE uid = ?1 AND equipped_character_id = ?2 AND slot_index = ?3 AND status = 'equipped'",
            params![uid, character_id, slot],
        )?;
        Ok(count)
    }

    pub fn list_equipped_echoes(
        &self,
        uid: &str,
        character_id: &str,
    ) -> Result<Vec<StoredEchoRecord>> {
        let uid = normalize_uid(uid);
        let mut stmt = self.conn.prepare(
            "SELECT uid, fingerprint, echo_name, cost, level, sonata_set,
                    main_stat_json, substats_json, status,
                    equipped_character_id, slot_index, source,
                    needs_metadata_update, last_seen_at
             FROM echoes_inventory
             WHERE uid = ?1 AND equipped_character_id = ?2 AND status = 'equipped'
             ORDER BY slot_index ASC",
        )?;
        let out = Self::collect_echo_rows(
            stmt.query_map(params![uid, character_id], Self::map_echo_row)?,
        );
        out
    }

    pub fn list_all_echoes(&self, uid: &str) -> Result<Vec<StoredEchoRecord>> {
        let uid = normalize_uid(uid);
        let mut stmt = self.conn.prepare(
            "SELECT uid, fingerprint, echo_name, cost, level, sonata_set,
                    main_stat_json, substats_json, status,
                    equipped_character_id, slot_index, source,
                    needs_metadata_update, last_seen_at
             FROM echoes_inventory
             WHERE uid = ?1 AND status IN ('equipped', 'pinned')
             ORDER BY last_seen_at DESC",
        )?;
        let out = Self::collect_echo_rows(stmt.query_map(params![uid], Self::map_echo_row)?);
        out
    }

    fn map_echo_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredEchoRecord> {
        let main_json: Option<String> = row.get(6)?;
        let subs_json: String = row.get(7)?;
        let main_stat = main_json
            .as_deref()
            .and_then(|s| serde_json::from_str::<Option<DetectedMainStat>>(s).ok())
            .flatten();
        let substats = serde_json::from_str::<Vec<DetectedSubstat>>(&subs_json).unwrap_or_default();
        Ok(StoredEchoRecord {
            uid: row.get(0)?,
            fingerprint: row.get(1)?,
            echo_name: row.get(2)?,
            cost: row.get::<_, i64>(3)? as u8,
            level: row.get::<_, i64>(4)? as u8,
            sonata_set: row.get(5)?,
            main_stat,
            substats,
            status: row.get(8)?,
            equipped_character_id: row.get(9)?,
            slot_index: row.get::<_, Option<i64>>(10)?.map(|v| v as u8),
            source: row.get(11)?,
            needs_metadata_update: row.get::<_, i64>(12)? != 0,
            last_seen_at: row.get(13)?,
        })
    }

    fn collect_echo_rows<I>(rows: I) -> Result<Vec<StoredEchoRecord>>
    where
        I: Iterator<Item = rusqlite::Result<StoredEchoRecord>>,
    {
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn pin_echo(&self, uid: &str, det: &DetectionResponse) -> Result<String> {
        let uid = normalize_uid(uid);
        let ts = now_unix();
        let fp = compute_echo_fingerprint(det);
        let main_json = serde_json::to_string(&det.main_stat)?;
        let subs_json = serde_json::to_string(&det.substats)?;
        let echo_name = det.echo_name.as_deref().unwrap_or("未知声骸");

        self.conn.execute(
            "INSERT INTO echoes_inventory (
                uid, fingerprint, echo_name, cost, level, sonata_set,
                main_stat_json, substats_json, status,
                equipped_character_id, slot_index, first_seen_at, last_seen_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pinned', NULL, NULL, ?9, ?9)
             ON CONFLICT(uid, fingerprint) DO UPDATE SET
                status = CASE WHEN status = 'equipped' THEN 'equipped' ELSE 'pinned' END,
                last_seen_at = excluded.last_seen_at",
            params![
                uid,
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

    pub fn mark_stale_cached_echoes(&self, uid: &str, stale_days: i64) -> Result<usize> {
        let uid = normalize_uid(uid);
        let cutoff = now_unix() - stale_days * 86400;
        let count = self.conn.execute(
            "UPDATE echoes_inventory SET status = 'stale'
             WHERE uid = ?1 AND status = 'cached' AND last_seen_at < ?2",
            params![uid, cutoff],
        )?;
        Ok(count)
    }

    pub fn clear_unequipped_cache(&self, uid: &str) -> Result<usize> {
        let uid = normalize_uid(uid);
        let count = self.conn.execute(
            "DELETE FROM echoes_inventory WHERE uid = ?1 AND status IN ('cached', 'stale')",
            params![uid],
        )?;
        Ok(count)
    }

    pub fn list_character_roster(&self, uid: &str) -> Result<Vec<StoredCharacterProfile>> {
        let uid = normalize_uid(uid);
        let mut stmt = self.conn.prepare(
            "SELECT c.uid, c.character_id, c.sequence, c.weapon_id, c.weapon_name, c.weapon_level, c.weapon_rank, c.updated_at,
                    (SELECT COUNT(*) FROM echoes_inventory e WHERE e.uid = c.uid AND e.equipped_character_id = c.character_id AND e.status = 'equipped')
             FROM characters_profile c
             WHERE c.uid = ?1
             ORDER BY c.updated_at DESC",
        )?;
        let rows = stmt.query_map(params![uid], |row| {
            Ok(StoredCharacterProfile {
                uid: row.get(0)?,
                character_id: row.get(1)?,
                sequence: row.get::<_, i64>(2)? as u8,
                weapon_id: row.get(3)?,
                weapon_name: row.get(4)?,
                weapon_level: row.get(5)?,
                weapon_rank: row.get::<_, Option<i64>>(6)?.unwrap_or(1) as u8,
                updated_at: row.get(7)?,
                equipped_echo_count: row.get::<_, i64>(8)? as usize,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_recent_sync_events(&self, uid: &str, limit: usize) -> Result<Vec<SyncEventRecord>> {
        let uid = normalize_uid(uid);
        let mut stmt = self.conn.prepare(
            "SELECT id, uid, event_type, character_id, summary, created_at
             FROM sync_events WHERE uid = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![uid, limit as i64], |row| {
            Ok(SyncEventRecord {
                id: row.get(0)?,
                uid: row.get(1)?,
                event_type: row.get(2)?,
                character_id: row.get(3)?,
                summary: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn record_sync_event(
        &self,
        uid: &str,
        event_type: &str,
        character_id: Option<&str>,
        summary: &str,
    ) -> Result<()> {
        let uid = normalize_uid(uid);
        self.conn.execute(
            "INSERT INTO sync_events (uid, event_type, character_id, summary, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![uid, event_type, character_id, summary, now_unix()],
        )?;
        Ok(())
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO app_meta (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now_unix()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BBox, DetectedMainStat, LayoutAnchors, ScreenType, TimingBreakdown};

    fn dummy_echo(name: &str, cost: u8) -> DetectionResponse {
        let b = BBox {
            x0: 0.0,
            y0: 0.0,
            x1: 1.0,
            y1: 1.0,
        };
        DetectionResponse {
            ok: true,
            engine: "test".into(),
            pipeline_used: "roi".into(),
            image_width: 2560,
            image_height: 1440,
            aspect_ratio: 1.78,
            screen_type: ScreenType::EchoDetail,
            uid: Some("100123456".into()),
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
            timing: TimingBreakdown {
                decode_ms: 0,
                det_ms: 0,
                rec_ms: 0,
                layout_parse_ms: 0,
                total_ms: 0,
            },
        }
    }

    #[test]
    fn slot_bound_overwrite_and_lifecycle() {
        let archive = LocalArchive::open_in_memory().unwrap();
        let uid = "100123456";
        archive.upsert_character_sequence(uid, "feixue", 6).unwrap();
        archive
            .upsert_character_weapon(uid, "feixue", Some("21020015"), "灼霜", Some("Lv 90/90"), 1)
            .unwrap();

        let e1 = dummy_echo("共鸣回响·鸣式·虚造神型", 4);
        let e2 = dummy_echo("赫卡忒", 4);
        archive.sync_equipped_echo(uid, "feixue", 1, &e1).unwrap();
        archive.sync_equipped_echo(uid, "feixue", 1, &e2).unwrap();

        let roster = archive.list_character_roster(uid).unwrap();
        assert_eq!(roster.len(), 1);
        assert_eq!(roster[0].sequence, 6);
        assert_eq!(roster[0].equipped_echo_count, 1);

        let cleared = archive.clear_unequipped_cache(uid).unwrap();
        assert_eq!(cleared, 1);
    }

    #[test]
    fn multi_uid_isolation_and_overwrite_clear() {
        let archive = LocalArchive::open_in_memory().unwrap();
        archive
            .upsert_account("100111222", Some("漂泊者A"), None)
            .unwrap();
        archive
            .upsert_account("500333444", Some("漂泊者B"), None)
            .unwrap();

        let e1 = dummy_echo("赫卡忒", 4);
        archive
            .upsert_character_sequence("100111222", "feixue", 6)
            .unwrap();
        archive
            .sync_equipped_echo("100111222", "feixue", 1, &e1)
            .unwrap();

        archive
            .upsert_character_sequence("500333444", "feixue", 2)
            .unwrap();

        assert_eq!(
            archive.list_character_roster("100111222").unwrap()[0].sequence,
            6
        );
        assert_eq!(
            archive.list_character_roster("500333444").unwrap()[0].sequence,
            2
        );
        assert_eq!(
            archive
                .list_equipped_echoes("100111222", "feixue")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            archive
                .list_equipped_echoes("500333444", "feixue")
                .unwrap()
                .len(),
            0
        );

        archive.clear_account_character_data("100111222").unwrap();
        assert!(archive
            .list_character_roster("100111222")
            .unwrap()
            .is_empty());
        assert_eq!(archive.list_character_roster("500333444").unwrap().len(), 1);

        archive
            .update_account_avatar("100111222", "data/avatars/uid_100111222.png")
            .unwrap();
        let acc = archive.get_account("100111222").unwrap().unwrap();
        assert_eq!(
            acc.avatar_path.as_deref(),
            Some("data/avatars/uid_100111222.png")
        );
    }
}
