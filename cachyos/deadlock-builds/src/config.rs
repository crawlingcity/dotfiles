use crate::parser::TriggerMode;
use anyhow::{Context, Result};
use clap::ValueEnum;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEADLOCK_APP_ID: &str = "1422450";
pub const DEFAULT_DEVTOOLS_PORT: u16 = 6000;
pub const STATLOCKER_TEMPLATE: &str =
    "https://statlocker.gg/heroes/hero-library/{statlocker_slug}";
pub const BUILDLOCKER_TEMPLATE: &str = "https://buildlocker.gg/builds/hero/{slug}";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SitePreset {
    /// https://statlocker.gg/heroes/hero-library/{statlocker_slug}
    Statlocker,
    /// https://buildlocker.gg/builds/hero/{slug}
    Buildlocker,
}

impl SitePreset {
    pub fn url_template(self) -> &'static str {
        match self {
            SitePreset::Statlocker => STATLOCKER_TEMPLATE,
            SitePreset::Buildlocker => BUILDLOCKER_TEMPLATE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TriggerSetting {
    /// Open once per match when your hero locks in (plus sandbox swaps).
    Match,
    /// Also open when changing heroes in the Hideout.
    All,
}

impl From<TriggerSetting> for TriggerMode {
    fn from(value: TriggerSetting) -> Self {
        match value {
            TriggerSetting::Match => TriggerMode::Match,
            TriggerSetting::All => TriggerMode::All,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FileConfig {
    pub site: Option<SitePreset>,
    pub url_template: Option<String>,
    pub browser: Option<PathBuf>,
    pub browser_args: Option<Vec<String>>,
    pub log_path: Option<PathBuf>,
    pub trigger: Option<TriggerSetting>,
    pub poll_interval_ms: Option<u64>,
    pub cooldown_secs: Option<u64>,
    pub copy_build_id: Option<bool>,
    pub open_build_page: Option<bool>,
    pub reuse_tab: Option<bool>,
    pub devtools_port: Option<u16>,
    pub build_language: Option<String>,
    pub statlocker_api_key: Option<String>,
    pub hero_overrides: HashMap<String, String>,
    pub hero_build_ids: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct EffectiveConfig {
    pub url_template: String,
    pub browser: PathBuf,
    pub browser_args: Vec<String>,
    pub log_path: PathBuf,
    pub trigger: TriggerMode,
    pub poll_interval_ms: u64,
    pub cooldown_secs: u64,
    pub copy_build_id: bool,
    pub open_build_page: bool,
    pub reuse_tab: bool,
    pub devtools_port: u16,
    pub build_language: String,
    pub statlocker_api_key: Option<String>,
    pub hero_overrides: HashMap<String, String>,
    pub hero_build_ids: HashMap<String, String>,
}

pub fn default_config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("deadlock-builds")
        .join("config.toml")
}

pub fn load_file_config(path: &Path) -> Result<FileConfig> {
    if !path.exists() {
        return Ok(FileConfig::default());
    }
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read config at {}", path.display()))?;
    let cfg: FileConfig = toml::from_str(&raw)
        .with_context(|| format!("failed to parse TOML config at {}", path.display()))?;
    Ok(cfg)
}

pub fn default_config_toml() -> String {
    let detected_log = detect_console_log_path();
    let detected_browser = detect_browser_path();
    format!(
        r#"# deadlock-builds configuration
#
# Launch Deadlock in Steam with:
#   -condebug -conclearlog

# Built-in preset: "buildlocker" (default) or "statlocker"
site = "buildlocker"

# Optional custom URL template (overrides `site`).
# Placeholders: {{slug}}, {{statlocker_slug}}, {{slug_and}}, {{name}}, {{key}}, {{id}}
# url_template = "https://buildlocker.gg/builds/hero/{{slug}}"

# Copy the resolved Deadlock build ID to clipboard so you can paste it in-game
copy_build_id = true

# If true, open https://buildlocker.gg/builds/build/<id> instead of the hero overview page
open_build_page = false

# Reuse the existing Buildlocker tab in Ladybird instead of opening a new tab every match
# (requires Ladybird running with `--devtools=6000`)
reuse_tab = true
devtools_port = 6000

# Language filter for public deadlock-api.com build lookup (e.g. "English")
build_language = "English"

# Optional Statlocker/Buildlocker API key (or set STATLOCKER_API_KEY env var).
# When set, fetches Buildlocker's exact "Open build page" recommended build ID from
# https://buildlocker.gg/api/build/hero-page/<slug>. Without it, falls back to the
# public unauthenticated deadlock-api.com top favorited build ID for that hero.
# statlocker_api_key = ""

# Trigger mode:
#   "match" = open once per match when your assigned hero loads (plus sandbox swaps)
#   "all"   = also open when switching heroes in the Hideout
trigger = "match"

# Browser executable (defaults to Ladybird AppImage or `ladybird` in PATH)
browser = "{browser}"
browser_args = []

# Path to Deadlock's console.log (auto-detected from Steam libraryfolders.vdf if omitted)
log_path = "{log}"

poll_interval_ms = 250
cooldown_secs = 2

# Optional pinned build IDs per hero (copied directly without an API call):
# [hero_build_ids]
# paige = "700254"

# Optional per-hero slug or full URL overrides:
# [hero_overrides]
# hero_krill = "https://buildlocker.gg/builds/hero/mo-krill"
"#,
        browser = detected_browser.display(),
        log = detected_log.display(),
    )
}

/// Auto-detect Deadlock's `console.log` by reading Steam's `libraryfolders.vdf`.
pub fn detect_console_log_path() -> PathBuf {
    let mut vdf_candidates = Vec::new();
    if let Some(home) = dirs::home_dir() {
        vdf_candidates.push(home.join(".local/share/Steam/steamapps/libraryfolders.vdf"));
        vdf_candidates.push(home.join(".steam/steam/steamapps/libraryfolders.vdf"));
        vdf_candidates.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/libraryfolders.vdf"));
    }

    for vdf in &vdf_candidates {
        if let Ok(content) = fs::read_to_string(vdf)
            && let Some(library) = find_deadlock_library_in_vdf(&content)
        {
            return library.join("steamapps/common/Deadlock/game/citadel/console.log");
        }
    }

    // Fallback: probe common Steam library paths directly.
    if let Some(home) = dirs::home_dir() {
        for base in [
            home.join("Games/steamapps/common/Deadlock/game/citadel"),
            home.join(".local/share/Steam/steamapps/common/Deadlock/game/citadel"),
            home.join(".steam/steam/steamapps/common/Deadlock/game/citadel"),
        ] {
            if base.exists() {
                return base.join("console.log");
            }
        }
        return home.join(".local/share/Steam/steamapps/common/Deadlock/game/citadel/console.log");
    }

    PathBuf::from("console.log")
}

/// Parse Steam's `libraryfolders.vdf` and return the library path that contains Deadlock
/// (app ID 1422450), or the first library where `Deadlock/game/citadel` exists on disk.
pub fn find_deadlock_library_in_vdf(vdf_content: &str) -> Option<PathBuf> {
    let path_re = Regex::new(r#""path"\s+"([^"]+)""#).unwrap();
    let app_re = Regex::new(&format!(r#""{DEADLOCK_APP_ID}"\s+"[^"]+""#)).unwrap();

    let mut current_path: Option<PathBuf> = None;
    let mut fallback_paths: Vec<PathBuf> = Vec::new();

    for line in vdf_content.lines() {
        if let Some(caps) = path_re.captures(line) {
            let unescaped = caps[1].replace("\\\\", "\\");
            let p = PathBuf::from(unescaped);
            fallback_paths.push(p.clone());
            current_path = Some(p);
            continue;
        }
        if app_re.is_match(line)
            && let Some(ref lib) = current_path
        {
            return Some(lib.clone());
        }
    }

    fallback_paths
        .into_iter()
        .find(|lib| lib.join("steamapps/common/Deadlock/game/citadel").exists())
}

/// Auto-detect Ladybird (AppImage or PATH) with fallback to `xdg-open`.
pub fn detect_browser_path() -> PathBuf {
    if let Some(home) = dirs::home_dir() {
        for candidate in [
            home.join(".local/opt/ladybird/Ladybird.AppImage"),
            home.join(".local/bin/ladybird"),
            home.join(".local/bin/Ladybird"),
        ] {
            if candidate.exists() {
                return candidate;
            }
        }
    }

    if let Some(found) = find_in_path("ladybird").or_else(|| find_in_path("Ladybird")) {
        return found;
    }

    PathBuf::from("xdg-open")
}

fn find_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let full = dir.join(binary);
        if full.is_file() {
            return Some(full);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_libraryfolders_vdf_for_deadlock() {
        let sample = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/home/user/.local/share/Steam"
		"apps"
		{
			"228980"		"123"
		}
	}
	"1"
	{
		"path"		"/home/user/Games"
		"apps"
		{
			"1422450"		"38985199008"
		}
	}
}
"#;
        let lib = find_deadlock_library_in_vdf(sample).expect("should find Deadlock library");
        assert_eq!(lib, PathBuf::from("/home/user/Games"));
    }
}
