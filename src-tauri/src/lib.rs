pub mod assets;
pub mod capture;
pub mod db;
pub mod export;
pub mod kurobbs;
pub mod logging;
pub mod ocr;
pub mod scorer;
pub mod storage;
pub mod sync;
pub mod types;
pub mod ui;

pub use assets::AssetIndex;
pub use capture::{AnchorProbe, FunnelConfig, FunnelController, FunnelDecision};
pub use db::GameDatabase;
pub use kurobbs::{
    clear_credentials, import_kurobbs_snapshot_json, load_credentials, save_credentials,
    KuroBbsClient, KuroCredentials, KuroSyncReport,
};
pub use ocr::{EchoOcrEngine, EngineConfig, OcrMode};
pub use scorer::{
    compare_echo_replacement, compute_character_combat_panel, derive_dynamic_weights,
    evaluate_echo, recommend_characters_for_echo, AppliedTeamBuffs, CharacterCombatPanel,
    DynamicWeightContext, ScoreRequest,
};
pub use storage::{LocalArchive, SlotSyncOutcome};
pub use sync::{
    collect_sorted_images, replay_screenshot_sequence, replay_screenshot_sequence_with_funnel,
    ReplaySummary, SyncActionResult, SyncStateMachine,
};
pub use types::*;
