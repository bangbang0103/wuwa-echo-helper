//! Throttled HTTPS client for KuroBBS (`https://api.kurobbs.com`).
//! Strictly read-only HTTPS; never touches game process/memory/inputs.

use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::db::GameDatabase;
use crate::kurobbs::auth::{generate_dev_code, KuroCredentials};
use crate::kurobbs::mapper::{apply_kuro_role_detail, KuroSyncReport};
use crate::logging;
use crate::storage::LocalArchive;

const KURO_BASE: &str = "https://api.kurobbs.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KuroBoundRole {
    pub role_id: String,
    pub server_id: String,
    pub role_name: String,
    pub user_id: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct KuroPlayerBaseInfo {
    pub name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SyncProgress {
    pub current: usize,
    pub total: usize,
    pub current_char_name: String,
    pub failed: usize,
}

pub struct KuroBbsClient {
    agent: ureq::Agent,
    creds: KuroCredentials,
}

impl KuroBbsClient {
    pub fn new(creds: KuroCredentials) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(15))
            .build();
        Self { agent, creds }
    }

    fn effective_dev_code(&self) -> String {
        if let Some(dev) = &self.creds.dev_code {
            if !dev.trim().is_empty() {
                return dev.trim().to_string();
            }
        }
        let digest = Sha256::digest(self.creds.token.as_bytes());
        let mut hex = String::with_capacity(32);
        for b in &digest[..16] {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{:02x}", b);
        }
        hex
    }

    fn post_form(
        &self,
        path: &str,
        form: &[(&str, &str)],
        b_at: Option<&str>,
        with_h5_origin: bool,
    ) -> Result<Value> {
        let url = format!("{}{}", KURO_BASE, path);
        let dev = self.effective_dev_code();
        let mut req = self
            .agent
            .post(&url)
            .set("source", "ios")
            .set("did", &dev)
            .set("devCode", &dev)
            .set(
                "User-Agent",
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) KuroGameBox/2.2.0",
            );
        if let Some(bat) = b_at.filter(|s| !s.is_empty()) {
            // Data-terminal endpoints (`akiBox/*`) reject requests that also carry community `token`.
            req = req.set("b-at", bat);
        } else if !self.creds.token.is_empty() {
            req = req.set("token", &self.creds.token);
        }
        if with_h5_origin {
            req = req
                .set("Origin", "https://web-static.kurobbs.com")
                .set("Referer", "https://web-static.kurobbs.com/");
        }

        let resp = req
            .send_form(form)
            .with_context(|| format!("KuroBBS request failed: {}", path))?;
        let val: Value = resp
            .into_json()
            .with_context(|| format!("invalid JSON from {}", path))?;

        let code = val.get("code").and_then(|v| v.as_i64()).unwrap_or(0);
        let msg = val.get("msg").and_then(|v| v.as_str()).unwrap_or("");
        logging::log_info(
            "kurobbs",
            &format!("POST {} -> code={} msg={}", path, code, msg),
        );
        if code == 220
            || code == 240
            || (code != 200
                && code != 0
                && code != 10902
                && (msg.contains("登录") || msg.contains("验证")))
        {
            bail!(
                "KuroBBS 凭证失效或触发风控 ({}, code={}): {}",
                path,
                code,
                msg
            );
        }
        let is_refresh_ok = path == "/aki/roleBox/akiBox/refreshData" && code == 10902;
        if code != 200 && code != 0 && !is_refresh_ok {
            bail!("KuroBBS API error ({}, code={}): {}", path, code, msg);
        }
        Ok(unwrap_kuro_data(val.get("data").cloned().unwrap_or(val)))
    }

    /// Community `sdkLogin`: authenticates with phone number + SMS code and binds a consistent `devCode`/`did`.
    pub fn login_with_sms_code(mobile: &str, sms_code: &str) -> Result<KuroCredentials> {
        let dev_code = generate_dev_code();
        let temp = Self::new(KuroCredentials {
            token: String::new(),
            dev_code: Some(dev_code.clone()),
            role_id: None,
            server_id: None,
        });
        let data = temp.post_form(
            "/user/sdkLogin",
            &[
                ("mobile", mobile.trim()),
                ("code", sms_code.trim()),
                ("devCode", &dev_code),
            ],
            None,
            false,
        )?;
        let token = data
            .get("token")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if token.is_empty() {
            bail!("KuroBBS /user/sdkLogin 未返回 token");
        }
        Ok(KuroCredentials {
            token,
            dev_code: Some(dev_code),
            role_id: None,
            server_id: None,
        })
    }

    /// Stage 1: Fetch bound Wuthering Waves role (`gameId=3`).
    pub fn fetch_bound_roles(&self) -> Result<Vec<KuroBoundRole>> {
        let data = self.post_form("/gamer/role/list", &[("gameId", "3")], None, false)?;
        let mut out = Vec::new();
        if let Some(arr) = data.as_array() {
            for item in arr {
                let role_id = item
                    .get("roleId")
                    .and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.as_i64().map(|n| n.to_string()))
                    })
                    .unwrap_or_default();
                let server_id = item
                    .get("serverId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("76402e5b20be2c39f095a152090afddc")
                    .to_string();
                let role_name = item
                    .get("roleName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("漂泊者")
                    .to_string();
                let user_id = item.get("userId").and_then(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| v.as_i64().map(|n| n.to_string()))
                });
                let avatar_url = item
                    .get("headUrl")
                    .or_else(|| item.get("roleHeadUrl"))
                    .or_else(|| item.get("avatarUrl"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                if !role_id.is_empty() {
                    out.push(KuroBoundRole {
                        role_id,
                        server_id,
                        role_name,
                        user_id,
                        avatar_url,
                    });
                }
            }
        }
        Ok(out)
    }

    /// Exchanges user token + roleId/serverId for the `b-at` (accessToken) header required by `akiBox/*`.
    pub fn request_role_box_token(
        &self,
        role_id: &str,
        server_id: &str,
        user_id: Option<&str>,
    ) -> Result<String> {
        let mut form: Vec<(&str, &str)> = vec![("serverId", server_id), ("roleId", role_id)];
        if let Some(uid) = user_id {
            if !uid.is_empty() {
                form.push(("userId", uid));
            }
        }
        let data = self.post_form("/aki/roleBox/requestToken", &form, None, false)?;
        let bat = data
            .get("accessToken")
            .or_else(|| data.get("access_token"))
            .or_else(|| data.get("token"))
            .and_then(|v| v.as_str())
            .or_else(|| data.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if bat.is_empty() {
            let shape = match &data {
                Value::Object(map) => {
                    let keys: Vec<&str> = map.keys().map(String::as_str).collect();
                    format!("object keys={:?}", keys)
                }
                Value::Array(arr) => format!("array len={}", arr.len()),
                Value::String(_) => "string(empty)".to_string(),
                Value::Null => "null".to_string(),
                Value::Bool(_) => "bool".to_string(),
                Value::Number(_) => "number".to_string(),
            };
            logging::log_warn(
                "kurobbs",
                &format!("requestToken missing accessToken; data shape: {}", shape),
            );
            bail!("KuroBBS /aki/roleBox/requestToken 未返回 accessToken");
        }
        Ok(bat)
    }

    /// Fetches player base profile (`name` and `avatar_url`) from `/aki/roleBox/akiBox/baseData`.
    pub fn fetch_base_data(
        &self,
        role_id: &str,
        server_id: &str,
        b_at: &str,
    ) -> Option<KuroPlayerBaseInfo> {
        let data = self
            .post_form(
                "/aki/roleBox/akiBox/baseData",
                &[
                    ("gameId", "3"),
                    ("roleId", role_id),
                    ("serverId", server_id),
                ],
                Some(b_at),
                true,
            )
            .ok()?;

        let role_obj = data.get("role").unwrap_or(&data);
        let name = data
            .get("name")
            .or_else(|| data.get("roleName"))
            .or_else(|| role_obj.get("name"))
            .or_else(|| role_obj.get("roleName"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let avatar_url = data
            .get("headUrl")
            .or_else(|| data.get("roleHeadUrl"))
            .or_else(|| data.get("avatarUrl"))
            .or_else(|| data.get("headIcon"))
            .or_else(|| role_obj.get("headUrl"))
            .or_else(|| role_obj.get("roleHeadUrl"))
            .or_else(|| role_obj.get("avatarUrl"))
            .or_else(|| role_obj.get("headIcon"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        Some(KuroPlayerBaseInfo { name, avatar_url })
    }

    /// Fetches the KuroBBS community user avatar URL from `/user/mineV2` (`data.mine.headUrl`).
    pub fn fetch_user_mine_avatar(&self) -> Option<String> {
        let data = self.post_form("/user/mineV2", &[], None, false).ok()?;
        let mine = data.get("mine").unwrap_or(&data);
        mine.get("headUrl")
            .or_else(|| mine.get("avatarUrl"))
            .or_else(|| data.get("headUrl"))
            .or_else(|| data.get("avatarUrl"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            .map(str::to_string)
    }

    /// Downloads the player's Wuthering Waves avatar to `avatars_dir/uid_<uid>.<ext>` (max 10MB).
    pub fn download_player_avatar(
        &self,
        uid: &str,
        url: &str,
        avatars_dir: &std::path::Path,
    ) -> Result<std::path::PathBuf> {
        use std::io::Read;
        std::fs::create_dir_all(avatars_dir)?;
        let resp = self
            .agent
            .get(url)
            .call()
            .with_context(|| format!("failed to download player avatar from {}", url))?;
        let content_type = resp
            .header("Content-Type")
            .unwrap_or("")
            .to_ascii_lowercase();
        let lower_url = url.to_ascii_lowercase();
        let ext = if content_type.contains("jpeg")
            || content_type.contains("jpg")
            || lower_url.contains(".jpg")
            || lower_url.contains(".jpeg")
        {
            "jpg"
        } else if content_type.contains("webp") || lower_url.contains(".webp") {
            "webp"
        } else {
            "png"
        };
        let mut bytes = Vec::new();
        resp.into_reader()
            .take(10 * 1024 * 1024)
            .read_to_end(&mut bytes)?;
        let out_path = avatars_dir.join(format!("uid_{}.{}", uid.trim(), ext));
        std::fs::write(&out_path, &bytes)?;
        logging::log_info(
            "kurobbs",
            &format!("saved player avatar -> {}", out_path.display()),
        );
        Ok(out_path)
    }

    /// Stage 2: Trigger server-side role box refresh (ignores cooldown errors gracefully).
    pub fn refresh_role_box(&self, role_id: &str, server_id: &str, b_at: &str) {
        let _ = self.post_form(
            "/aki/roleBox/akiBox/refreshData",
            &[
                ("gameId", "3"),
                ("roleId", role_id),
                ("serverId", server_id),
            ],
            Some(b_at),
            true,
        );
    }

    /// Stage 3: Fetch character overview list (`roleId`, `roleName`).
    pub fn fetch_role_data(
        &self,
        role_id: &str,
        server_id: &str,
        b_at: &str,
    ) -> Result<Vec<(String, String)>> {
        let data = self.post_form(
            "/aki/roleBox/akiBox/roleData",
            &[
                ("gameId", "3"),
                ("roleId", role_id),
                ("serverId", server_id),
            ],
            Some(b_at),
            true,
        )?;
        let list = data
            .get("roleList")
            .and_then(|v| v.as_array())
            .or_else(|| data.as_array())
            .cloned()
            .unwrap_or_default();
        let mut chars = Vec::new();
        for c in list {
            let cid = c
                .get("roleId")
                .and_then(|v| {
                    v.as_i64()
                        .map(|n| n.to_string())
                        .or_else(|| v.as_str().map(str::to_string))
                })
                .unwrap_or_default();
            let cname = c
                .get("roleName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !cid.is_empty() {
                chars.push((cid, cname));
            }
        }
        Ok(chars)
    }

    /// Stage 4: Fetch full character detail with up to 2 exponential-backoff retries.
    pub fn fetch_role_detail(
        &self,
        role_id: &str,
        server_id: &str,
        char_id: &str,
        b_at: &str,
    ) -> Result<Value> {
        let mut last_err = None;
        for attempt in 0..3u32 {
            match self.post_form(
                "/aki/roleBox/akiBox/getRoleDetail",
                &[
                    ("gameId", "3"),
                    ("roleId", role_id),
                    ("serverId", server_id),
                    ("id", char_id),
                ],
                Some(b_at),
                true,
            ) {
                Ok(v) => return Ok(v),
                Err(e) => {
                    let msg = e.to_string();
                    if msg.contains("失效") || msg.contains("风控") {
                        return Err(e);
                    }
                    last_err = Some(e);
                    if attempt < 2 {
                        std::thread::sleep(Duration::from_millis(300 * (1 << attempt)));
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("getRoleDetail failed")))
    }

    /// Full cold-start sync pipeline across all owned characters (throttled at 300ms/request).
    pub fn sync_all_characters<F>(
        &self,
        db: &GameDatabase,
        archive: &LocalArchive,
        force_overwrite: bool,
        mut on_progress: F,
    ) -> Result<KuroSyncReport>
    where
        F: FnMut(SyncProgress),
    {
        let roles = self.fetch_bound_roles()?;
        let bound = match (&self.creds.role_id, &self.creds.server_id) {
            (Some(r), Some(s)) if !r.is_empty() && !s.is_empty() => roles
                .into_iter()
                .find(|b| b.role_id == *r)
                .unwrap_or(KuroBoundRole {
                    role_id: r.clone(),
                    server_id: s.clone(),
                    role_name: "漂泊者".to_string(),
                    user_id: None,
                    avatar_url: None,
                }),
            _ => roles
                .into_iter()
                .next()
                .context("该库街区账号未绑定鸣潮角色")?,
        };

        let role_id = bound.role_id;
        let server_id = bound.server_id;
        let b_at = self.request_role_box_token(&role_id, &server_id, bound.user_id.as_deref())?;
        let base_info = self.fetch_base_data(&role_id, &server_id, &b_at);
        let player_name = base_info.as_ref().and_then(|b| b.name.clone()).or_else(|| {
            let n = bound.role_name.trim();
            if n.is_empty() {
                None
            } else {
                Some(n.to_string())
            }
        });

        logging::log_info(
            "kurobbs",
            &format!(
                "starting sync_all_characters uid={} player_name={} force_overwrite={}",
                role_id,
                player_name.as_deref().unwrap_or("-"),
                force_overwrite
            ),
        );

        self.refresh_role_box(&role_id, &server_id, &b_at);
        let char_list = self.fetch_role_data(&role_id, &server_id, &b_at)?;

        archive.upsert_account(&role_id, player_name.as_deref(), Some(&server_id))?;
        let resolved_avatar_url = base_info
            .and_then(|b| b.avatar_url)
            .or(bound.avatar_url)
            .or_else(|| self.fetch_user_mine_avatar());
        if let Some(avatar_url) = resolved_avatar_url {
            match self.download_player_avatar(
                &role_id,
                &avatar_url,
                std::path::Path::new("data/avatars"),
            ) {
                Ok(path) => {
                    let _ = archive.update_account_avatar(&role_id, &path.to_string_lossy());
                }
                Err(e) => {
                    logging::log_warn("kurobbs", &format!("avatar download failed: {}", e));
                }
            }
        } else {
            logging::log_warn(
                "kurobbs",
                "no player avatar URL returned from role/list, baseData, or user/mineV2",
            );
        }
        if force_overwrite && !char_list.is_empty() {
            archive.clear_account_character_data(&role_id)?;
        }

        let total = char_list.len();
        let mut report = KuroSyncReport::default();

        for (idx, (cid, cname)) in char_list.iter().enumerate() {
            on_progress(SyncProgress {
                current: idx + 1,
                total,
                current_char_name: cname.clone(),
                failed: report.failed_characters.len(),
            });

            match self.fetch_role_detail(&role_id, &server_id, cid, &b_at) {
                Ok(detail) => {
                    if let Err(e) = apply_kuro_role_detail(
                        db,
                        archive,
                        &role_id,
                        &detail,
                        force_overwrite,
                        &mut report,
                    ) {
                        logging::log_warn(
                            "kurobbs",
                            &format!("char={} apply failed: {}", cname, e),
                        );
                        report.failed_characters.push(format!("{}: {}", cname, e));
                    }
                }
                Err(e) => {
                    let msg = e.to_string();
                    if msg.contains("失效") || msg.contains("风控") {
                        logging::log_error("kurobbs", &format!("aborted sync: {}", msg));
                        return Err(e);
                    }
                    logging::log_warn("kurobbs", &format!("char={} fetch failed: {}", cname, msg));
                    report.failed_characters.push(format!("{}: {}", cname, e));
                }
            }
            if idx + 1 < total {
                std::thread::sleep(Duration::from_millis(300));
            }
        }

        let _ = archive.update_account_kuro_sync_time(&role_id);
        let ts_str = format!(
            "{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        );
        let _ = archive.set_meta("kurobbs_last_sync_at", &ts_str);
        let _ = archive.set_meta("kurobbs_role_id", &role_id);
        archive.record_sync_event(
            &role_id,
            "kurobbs_coldstart",
            None,
            &format!(
                "库街区冷启动同步：{} 名角色 / {} 件声骸",
                report.characters_synced, report.echoes_synced
            ),
        )?;
        logging::log_info(
            "kurobbs",
            &format!(
                "finished sync uid={} chars={} echoes={} failed={}",
                role_id,
                report.characters_synced,
                report.echoes_synced,
                report.failed_characters.len()
            ),
        );
        Ok(report)
    }

    /// Refreshes a single character by game_id or local character_id.
    pub fn sync_single_character(
        &self,
        db: &GameDatabase,
        archive: &LocalArchive,
        character_query: &str,
        force_overwrite: bool,
    ) -> Result<KuroSyncReport> {
        let ch = db
            .find_character(character_query)
            .with_context(|| format!("unknown character: {}", character_query))?;
        let roles = self.fetch_bound_roles()?;
        let bound = match (&self.creds.role_id, &self.creds.server_id) {
            (Some(r), Some(s)) if !r.is_empty() && !s.is_empty() => roles
                .into_iter()
                .find(|b| b.role_id == *r)
                .unwrap_or(KuroBoundRole {
                    role_id: r.clone(),
                    server_id: s.clone(),
                    role_name: "漂泊者".to_string(),
                    user_id: None,
                    avatar_url: None,
                }),
            _ => roles.into_iter().next().context("未绑定鸣潮角色")?,
        };
        let b_at = self.request_role_box_token(
            &bound.role_id,
            &bound.server_id,
            bound.user_id.as_deref(),
        )?;
        archive.upsert_account(
            &bound.role_id,
            Some(&bound.role_name),
            Some(&bound.server_id),
        )?;
        let detail = self.fetch_role_detail(
            &bound.role_id,
            &bound.server_id,
            &ch.game_id.to_string(),
            &b_at,
        )?;
        let mut report = KuroSyncReport::default();
        apply_kuro_role_detail(
            db,
            archive,
            &bound.role_id,
            &detail,
            force_overwrite,
            &mut report,
        )?;
        logging::log_info(
            "kurobbs",
            &format!(
                "single_char_sync uid={} char={} echoes={}",
                bound.role_id, ch.id, report.echoes_synced
            ),
        );
        Ok(report)
    }
}

fn unwrap_kuro_data(raw: Value) -> Value {
    if let Value::String(ref s) = raw {
        let trimmed = s.trim();
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            if let Ok(parsed) = serde_json::from_str::<Value>(trimmed) {
                return parsed;
            }
        }
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::unwrap_kuro_data;
    use serde_json::{json, Value};

    #[test]
    fn unwrap_kuro_data_handles_double_encoded_json() {
        let obj_str = Value::String(r#"{"accessToken":"tok_123"}"#.to_string());
        let unwrapped_obj = unwrap_kuro_data(obj_str);
        assert_eq!(
            unwrapped_obj.get("accessToken").and_then(|v| v.as_str()),
            Some("tok_123")
        );

        let arr_str = Value::String(r#"[{"roleId":1}]"#.to_string());
        let unwrapped_arr = unwrap_kuro_data(arr_str);
        assert_eq!(unwrapped_arr.as_array().map(|a| a.len()), Some(1));

        let already_obj = json!({"accessToken": "tok_456"});
        assert_eq!(unwrap_kuro_data(already_obj.clone()), already_obj);

        let plain_str = Value::String("raw_token".to_string());
        assert_eq!(
            unwrap_kuro_data(plain_str),
            Value::String("raw_token".to_string())
        );
    }
}
