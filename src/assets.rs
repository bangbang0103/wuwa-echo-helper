//! Local image asset index loaded from `assets/manifest.json`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::db::GameDatabase;

#[derive(Debug, Clone, Deserialize, Default)]
struct CharAssetEntry {
    avatar: Option<String>,
    avatar_circle: Option<String>,
    portrait: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct WeaponAssetEntry {
    icon: Option<String>,
    art: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct EchoAssetEntry {
    icon: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct AssetManifest {
    #[serde(default)]
    characters: HashMap<String, CharAssetEntry>,
    #[serde(default)]
    weapons: HashMap<String, WeaponAssetEntry>,
    #[serde(default)]
    echoes: HashMap<String, EchoAssetEntry>,
    #[serde(default)]
    elements: HashMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct AssetIndex {
    root: PathBuf,
    manifest: AssetManifest,
}

impl AssetIndex {
    pub fn load(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let manifest_path = root.join("assets/manifest.json");
        let manifest = fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|s| serde_json::from_str::<AssetManifest>(&s).ok())
            .unwrap_or_default();
        Self { root, manifest }
    }

    fn resolve(&self, rel: Option<&String>) -> Option<PathBuf> {
        let p = self.root.join(rel?);
        if p.exists() {
            Some(p)
        } else {
            None
        }
    }

    pub fn character_avatar(&self, db: &GameDatabase, char_query: &str) -> Option<PathBuf> {
        let ch = db.find_character(char_query)?;
        let entry = self.manifest.characters.get(&ch.game_id.to_string())?;
        self.resolve(entry.avatar.as_ref())
    }

    pub fn character_circle(&self, db: &GameDatabase, char_query: &str) -> Option<PathBuf> {
        let ch = db.find_character(char_query)?;
        let entry = self.manifest.characters.get(&ch.game_id.to_string())?;
        self.resolve(entry.avatar_circle.as_ref().or(entry.avatar.as_ref()))
    }

    pub fn character_portrait(&self, db: &GameDatabase, char_query: &str) -> Option<PathBuf> {
        let ch = db.find_character(char_query)?;
        let entry = self.manifest.characters.get(&ch.game_id.to_string())?;
        self.resolve(entry.portrait.as_ref().or(entry.avatar.as_ref()))
    }

    pub fn weapon_icon(&self, db: &GameDatabase, weapon_query: &str) -> Option<PathBuf> {
        let wp = db.find_weapon(weapon_query)?;
        let entry = self.manifest.weapons.get(&wp.id)?;
        self.resolve(entry.icon.as_ref())
    }

    pub fn weapon_art(&self, db: &GameDatabase, weapon_query: &str) -> Option<PathBuf> {
        let wp = db.find_weapon(weapon_query)?;
        let entry = self.manifest.weapons.get(&wp.id)?;
        self.resolve(entry.art.as_ref().or(entry.icon.as_ref()))
    }

    pub fn echo_icon(&self, db: &GameDatabase, echo_name: &str) -> Option<PathBuf> {
        let clean = echo_name.trim();
        if clean.is_empty() {
            return None;
        }
        // 1. Exact or substring match
        if let Some(echo) = db
            .echoes
            .iter()
            .find(|e| e.name == clean || clean.contains(&e.name))
        {
            if let Some(entry) = self.manifest.echoes.get(&echo.id.to_string()) {
                if let Some(p) = self.resolve(entry.icon.as_ref()) {
                    return Some(p);
                }
            }
        }
        // 2. Strip common prefix ("异相·" / "梦魇·") and try again
        let stripped = clean
            .trim_start_matches("异相·")
            .trim_start_matches("梦魇·")
            .trim();
        if let Some(echo) = db
            .echoes
            .iter()
            .find(|e| e.name == stripped || e.name.contains(stripped))
        {
            if let Some(entry) = self.manifest.echoes.get(&echo.id.to_string()) {
                if let Some(p) = self.resolve(entry.icon.as_ref()) {
                    return Some(p);
                }
            }
        }
        // 3. Fuzzy edit distance <= 1 fallback (handles 1-char OCR typos like 格洛玛图 -> 格洛犸图)
        let target: Vec<char> = stripped.chars().collect();
        if target.len() >= 2 {
            let mut best: Option<&crate::db::EchoEntry> = None;
            let mut best_d = usize::MAX;
            for e in &db.echoes {
                let ec: Vec<char> = e
                    .name
                    .trim_start_matches("异相·")
                    .trim_start_matches("梦魇·")
                    .chars()
                    .collect();
                if ec.len().abs_diff(target.len()) > 1 {
                    continue;
                }
                let d = simple_levenshtein(&target, &ec);
                if d < best_d && d <= 1 {
                    best_d = d;
                    best = Some(e);
                }
            }
            if let Some(echo) = best {
                if let Some(entry) = self.manifest.echoes.get(&echo.id.to_string()) {
                    return self.resolve(entry.icon.as_ref());
                }
            }
        }
        None
    }

    pub fn element_icon(&self, element_name: &str) -> Option<PathBuf> {
        self.resolve(self.manifest.elements.get(element_name))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

fn simple_levenshtein(a: &[char], b: &[char]) -> usize {
    let m = a.len();
    let n = b.len();
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in 0..=m {
        dp[i][0] = i;
    }
    for j in 0..=n {
        dp[0][j] = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }
    dp[m][n]
}
