//! KuroBBS cold-start account sync module (HTTPS only, zero game-process interaction).

pub mod auth;
pub mod client;
pub mod mapper;

pub use auth::{
    clear_credentials, generate_dev_code, load_credentials, open_kurobbs_in_browser,
    parse_credentials_from_text, parse_mobile_and_code, read_clipboard_text, save_credentials,
    KuroCredentials, DEFAULT_CRED_PATH, KURO_EXTRACT_SNIPPET,
};
pub use client::{KuroBbsClient, KuroBoundRole, SyncProgress};
pub use mapper::{apply_kuro_role_detail, import_kurobbs_snapshot_json, KuroSyncReport};
