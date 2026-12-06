pub mod assets;
pub mod db;
pub mod export;
pub mod ocr;
pub mod scorer;
pub mod storage;
pub mod sync;
pub mod types;
pub mod ui;

pub use assets::AssetIndex;
pub use db::GameDatabase;
pub use ocr::{EchoOcrEngine, EngineConfig, OcrMode};
pub use scorer::{
    compare_echo_replacement, compute_character_combat_panel, derive_dynamic_weights,
    evaluate_echo, recommend_characters_for_echo, AppliedTeamBuffs, CharacterCombatPanel,
    DynamicWeightContext, ScoreRequest,
};
pub use storage::LocalArchive;
pub use sync::{
    collect_sorted_images, replay_screenshot_sequence, ReplaySummary, SyncActionResult,
    SyncStateMachine,
};
pub use types::*;
