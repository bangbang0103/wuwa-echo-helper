//! KuroBBS credential management with Windows DPAPI encryption and redacted Debug output.

use std::fmt;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DEFAULT_CRED_PATH: &str = "data/kurobbs_cred.bin";
pub const KURO_LOGIN_URL: &str = "https://www.kurobbs.com/mc/home/9";
pub const KURO_EXTRACT_SNIPPET: &str = r#"(()=>{let t='',d='';const scan=(s)=>{if(!s)return;for(let i=0;i<s.length;i++){const k=s.key(i),v=s.getItem(k)||'';if(!t&&(k==='user_token'||k==='token'||k==='kuro_token'))t=v;if(!d&&(k==='devCode'||k==='did'||k==='dev_code'))d=v;if(v.startsWith('{')){try{const o=JSON.parse(v);if(!t&&(o.token||o.user_token))t=o.token||o.user_token;if(!d&&(o.devCode||o.did))d=o.devCode||o.did;}catch(_){}}}};scan(localStorage);scan(sessionStorage);if(!t){const m=document.cookie.match(/(?:^|;\s*)(?:user_token|token)=([^;]+)/);if(m)t=decodeURIComponent(m[1]);}if(!d){const m=document.cookie.match(/(?:^|;\s*)(?:devCode|did)=([^;]+)/);if(m)d=decodeURIComponent(m[1]);}if(t){copy(JSON.stringify({token:t,devCode:d}));return '✅ 已复制库街区凭证（长度 '+t.length+'），请切回声骸助手点「从剪贴板导入」';}return '⚠️ 未在本地存储找到 token（可能为 HttpOnly Cookie），请切到 Network 面板找任意 api.kurobbs.com 请求 -> 右键 Copy as cURL -> 回助手点「从剪贴板导入」';})()"#;

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KuroCredentials {
    pub token: String,
    #[serde(default)]
    pub dev_code: Option<String>,
    #[serde(default)]
    pub role_id: Option<String>,
    #[serde(default)]
    pub server_id: Option<String>,
}

impl fmt::Debug for KuroCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KuroCredentials")
            .field("token", &"***")
            .field("dev_code", &self.dev_code.as_ref().map(|_| "***"))
            .field("role_id", &self.role_id)
            .field("server_id", &self.server_id)
            .finish()
    }
}

#[cfg(target_os = "windows")]
fn dpapi_encrypt(plain: &[u8]) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut in_blob = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &mut in_blob,
            null(),
            null(),
            null_mut(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        anyhow::bail!("DPAPI CryptProtectData failed");
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let encrypted = slice.to_vec();
    unsafe { LocalFree(out_blob.pbData as _) };
    Ok(encrypted)
}

#[cfg(target_os = "windows")]
fn dpapi_decrypt(cipher: &[u8]) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut in_blob = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &mut in_blob,
            null_mut(),
            null(),
            null_mut(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        anyhow::bail!("DPAPI CryptUnprotectData failed");
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let plain = slice.to_vec();
    unsafe { LocalFree(out_blob.pbData as _) };
    Ok(plain)
}

#[cfg(not(target_os = "windows"))]
fn dpapi_encrypt(plain: &[u8]) -> Result<Vec<u8>> {
    Ok(plain.to_vec())
}

#[cfg(not(target_os = "windows"))]
fn dpapi_decrypt(cipher: &[u8]) -> Result<Vec<u8>> {
    Ok(cipher.to_vec())
}

/// Encrypts (DPAPI on Windows) and saves KuroBBS credentials to `path`.
pub fn save_credentials(path: &Path, creds: &KuroCredentials) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_vec(creds)?;
    let encrypted = dpapi_encrypt(&json)?;
    fs::write(path, encrypted).with_context(|| format!("failed to write {}", path.display()))?;
    crate::logging::log_info(
        "kurobbs",
        &format!("saved encrypted credentials -> {}", path.display()),
    );
    Ok(())
}

/// Loads and decrypts KuroBBS credentials from `path`. Returns `Ok(None)` if not saved.
pub fn load_credentials(path: &Path) -> Result<Option<KuroCredentials>> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    let plain = dpapi_decrypt(&bytes)?;
    let creds: KuroCredentials = serde_json::from_slice(&plain)
        .context("failed to deserialize decrypted KuroCredentials")?;
    Ok(Some(creds))
}

/// Deletes stored KuroBBS credentials without touching the SQLite archive.
pub fn clear_credentials(path: &Path) -> Result<bool> {
    if path.exists() {
        fs::remove_file(path)?;
        crate::logging::log_info(
            "kurobbs",
            &format!("cleared credentials -> {}", path.display()),
        );
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Generates a stable 32-char uppercase hex device ID (`devCode` / `did`).
pub fn generate_dev_code() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let seed = format!("wuwa-echo-helper-{}-{}", now, pid);
    let digest = Sha256::digest(seed.as_bytes());
    let mut hex = String::with_capacity(32);
    for b in &digest[..16] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02X}", b);
    }
    hex
}

/// Parses `"13800138000 123456"` or `"13800138000,123456"` or two lines into `(mobile, sms_code)`.
pub fn parse_mobile_and_code(raw: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = raw
        .split(|c: char| c.is_whitespace() || c == ',' || c == '，' || c == ':' || c == '：')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() < 2 {
        return None;
    }
    let mobile = parts[0].trim_start_matches("+86");
    let code = parts[1];
    if mobile.len() >= 11
        && mobile.chars().all(|c| c.is_ascii_digit())
        && (4..=8).contains(&code.len())
        && code.chars().all(|c| c.is_ascii_digit())
    {
        Some((mobile.to_string(), code.to_string()))
    } else {
        None
    }
}

/// Opens the official KuroBBS Wuthering Waves page in the default system browser.
pub fn open_kurobbs_in_browser() {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", KURO_LOGIN_URL])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg(KURO_LOGIN_URL)
            .spawn();
    }
}

fn extract_header_from_curl(raw: &str, header_name: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let needle = format!("{}:", header_name.to_ascii_lowercase());
    let pos = lower.find(&needle)?;
    let after = raw[pos + needle.len()..].trim_start();
    let end = after
        .find(|c: char| c == '\'' || c == '"' || c == '\r' || c == '\n')
        .unwrap_or(after.len());
    let val = after[..end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

fn extract_cookie_value(raw: &str, key: &str) -> Option<String> {
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some(rest) = trimmed.strip_prefix(&format!("{}=", key)) {
            let val = rest.trim().trim_matches('"').trim_matches('\'');
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Parses KuroBBS credentials from JSON (`{token, devCode}`), Chrome `Copy as cURL`,
/// `document.cookie` (`user_token=...`), or a raw token string.
pub fn parse_credentials_from_text(raw: &str) -> Option<KuroCredentials> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 1. JSON object
    if trimmed.starts_with('{') {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let tok = val
                .get("token")
                .or_else(|| val.get("user_token"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| s.len() >= 12);
            if let Some(t) = tok {
                let dev = val
                    .get("devCode")
                    .or_else(|| val.get("dev_code"))
                    .or_else(|| val.get("did"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                return Some(KuroCredentials {
                    token: t.to_string(),
                    dev_code: dev,
                    role_id: None,
                    server_id: None,
                });
            }
        }
    }

    // 2. Chrome DevTools "Copy as cURL"
    if trimmed.contains("curl ") || trimmed.to_ascii_lowercase().contains("-h ") {
        if let Some(tok) = extract_header_from_curl(trimmed, "token") {
            if tok.len() >= 12 {
                let dev = extract_header_from_curl(trimmed, "devCode")
                    .or_else(|| extract_header_from_curl(trimmed, "did"));
                return Some(KuroCredentials {
                    token: tok,
                    dev_code: dev,
                    role_id: None,
                    server_id: None,
                });
            }
        }
    }

    // 3. document.cookie string (`user_token=...; ...`)
    if trimmed.contains("user_token=") || trimmed.contains("token=") {
        if let Some(tok) = extract_cookie_value(trimmed, "user_token")
            .or_else(|| extract_cookie_value(trimmed, "token"))
        {
            if tok.len() >= 12 {
                let dev = extract_cookie_value(trimmed, "devCode")
                    .or_else(|| extract_cookie_value(trimmed, "did"));
                return Some(KuroCredentials {
                    token: tok,
                    dev_code: dev,
                    role_id: None,
                    server_id: None,
                });
            }
        }
    }

    // 4. Raw token line
    let single = trimmed
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches("user_token=")
        .trim_start_matches("token=")
        .trim_matches('"')
        .trim_matches('\'')
        .to_string();
    if single.len() >= 12 && !single.contains(' ') {
        Some(KuroCredentials {
            token: single,
            dev_code: None,
            role_id: None,
            server_id: None,
        })
    } else {
        None
    }
}

/// Reads plain text from the OS clipboard (used by CLI fallback).
pub fn read_clipboard_text() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Clipboard"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_secrets() {
        let creds = KuroCredentials {
            token: "super_secret_token_12345".into(),
            dev_code: Some("dev_999".into()),
            role_id: Some("100012345".into()),
            server_id: Some("76402e5b20be2c39f095a152090afddc".into()),
        };
        let dbg = format!("{:?}", creds);
        assert!(!dbg.contains("super_secret_token_12345"));
        assert!(!dbg.contains("dev_999"));
        assert!(dbg.contains("***"));
        assert!(dbg.contains("100012345"));
    }

    #[test]
    fn dpapi_roundtrip_temp_file() {
        let dir = std::env::temp_dir().join("wuwa_echo_dpapi_test");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("cred.bin");
        let creds = KuroCredentials {
            token: "tok_abc_123".into(),
            dev_code: Some("dev_xyz".into()),
            role_id: Some("10086".into()),
            server_id: None,
        };
        save_credentials(&path, &creds).unwrap();
        let loaded = load_credentials(&path).unwrap().unwrap();
        assert_eq!(loaded, creds);
        assert!(clear_credentials(&path).unwrap());
        assert!(load_credentials(&path).unwrap().is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_credentials_supports_json_curl_cookie_and_raw() {
        let j = parse_credentials_from_text(
            r#"{"token":"eyJhbGciOiJIUzI1NiJ9.abc","devCode":"dev123"}"#,
        )
        .unwrap();
        assert_eq!(j.token, "eyJhbGciOiJIUzI1NiJ9.abc");
        assert_eq!(j.dev_code.as_deref(), Some("dev123"));

        let curl = "curl 'https://api.kurobbs.com/aki/roleBox/akiBox/roleData' -H 'token: tok_from_curl_12345' -H 'devCode: dc_999'";
        let c = parse_credentials_from_text(curl).unwrap();
        assert_eq!(c.token, "tok_from_curl_12345");
        assert_eq!(c.dev_code.as_deref(), Some("dc_999"));

        let cookie = "foo=1; user_token=cookie_tok_987654; bar=2";
        let ck = parse_credentials_from_text(cookie).unwrap();
        assert_eq!(ck.token, "cookie_tok_987654");

        let raw = parse_credentials_from_text("raw_token_abcdef123456").unwrap();
        assert_eq!(raw.token, "raw_token_abcdef123456");
    }

    #[test]
    fn parse_mobile_and_code_formats() {
        assert_eq!(
            parse_mobile_and_code("13800138000 123456"),
            Some(("13800138000".into(), "123456".into()))
        );
        assert_eq!(
            parse_mobile_and_code("13800138000,654321"),
            Some(("13800138000".into(), "654321".into()))
        );
        assert_eq!(
            parse_mobile_and_code("13800138000\n888999"),
            Some(("13800138000".into(), "888999".into()))
        );
        assert_eq!(parse_mobile_and_code("invalid"), None);
    }
}
