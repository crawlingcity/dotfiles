use crate::heroes::{HeroInfo, normalize_hero_key, resolve_hero};
use regex::Regex;

const HIDEOUT_MAPS: &[&str] = &["dl_hideout"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    NotRunning,
    Hideout,
    InQueue,
    MatchIntro,
    InMatch,
    PostMatch,
    Spectating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    Unknown,
    Standard,
    TrainingRange,
    Explore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerMode {
    /// Open once per match when your assigned hero loads (plus Sandbox/Training hero swaps).
    Match,
    /// Open whenever your hero changes in Hideout, Sandbox, or Match.
    All,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeroTrigger {
    pub hero: HeroInfo,
    pub phase: GamePhase,
    pub source: &'static str,
}

struct Patterns {
    map_info: Regex,
    map_created_physics: Regex,
    host_activate: Regex,
    loop_mode_menu: Regex,
    change_game_state: Regex,
    lobby_created: Regex,
    lobby_destroyed: Regex,
    spectate_broadcast: Regex,
    server_connect: Regex,
    server_disconnect: Regex,
    server_shutdown: Regex,
    loaded_hero: Regex,
    client_hero_vmdl: Regex,
}

impl Patterns {
    fn new() -> Self {
        Self {
            map_info: Regex::new(r#"\[Client\] Map:\s+"([^"]+)""#).unwrap(),
            map_created_physics: Regex::new(r"\[Client\] Created physics for\s+([^\s]+)").unwrap(),
            host_activate: Regex::new(r"\[HostStateManager\] Host activate:.*\(([^)]+)\)").unwrap(),
            loop_mode_menu: Regex::new(r"LoopMode:\s*menu").unwrap(),
            change_game_state: Regex::new(r"ChangeGameState:\s+(\w+)\s+\((\d+)\)").unwrap(),
            lobby_created: Regex::new(r"Lobby\s+\d+\s+for\s+Match\s+\d+\s+created").unwrap(),
            lobby_destroyed: Regex::new(r"Lobby\s+\d+\s+for\s+Match\s+\d+\s+destroyed").unwrap(),
            spectate_broadcast: Regex::new(r"Playing Broadcast").unwrap(),
            server_connect: Regex::new(r"\[Client\] CL:\s+Connected to '([^']+)'").unwrap(),
            server_disconnect: Regex::new(r"\[Client\] Disconnecting from server:\s+(\S+)")
                .unwrap(),
            server_shutdown: Regex::new(r"\[Server\] SV:\s+Server shutting down:\s+(\S+)").unwrap(),
            loaded_hero: Regex::new(r"\[Server\] Loaded hero \d+/(hero_\w+)").unwrap(),
            client_hero_vmdl: Regex::new(
                r"VMDL Camera Pose Success!.*models/heroes(?:_wip|_staging)?/(\w+)/",
            )
            .unwrap(),
        }
    }
}

pub struct LogParser {
    patterns: Patterns,
    trigger_mode: TriggerMode,
    pub phase: GamePhase,
    pub match_mode: MatchMode,
    pub hero_key: Option<String>,
    pub map_name: Option<String>,
    hero_window_open: bool,
    hideout_loaded: bool,
    local_server: bool,
}

impl LogParser {
    pub fn new(trigger_mode: TriggerMode) -> Self {
        Self {
            patterns: Patterns::new(),
            trigger_mode,
            phase: GamePhase::NotRunning,
            match_mode: MatchMode::Unknown,
            hero_key: None,
            map_name: None,
            hero_window_open: true,
            hideout_loaded: false,
            local_server: false,
        }
    }

    pub fn reset(&mut self) {
        self.phase = GamePhase::NotRunning;
        self.match_mode = MatchMode::Unknown;
        self.hero_key = None;
        self.map_name = None;
        self.hero_window_open = true;
        self.hideout_loaded = false;
        self.local_server = false;
    }

    /// Process a single trimmed `console.log` line.
    /// Returns `Some(HeroTrigger)` when a hero selection should trigger opening the browser.
    pub fn process_line(&mut self, raw_line: &str) -> Option<HeroTrigger> {
        let line = raw_line.trim();
        if line.is_empty() {
            return None;
        }

        if let Some(m) = self.patterns.map_created_physics.captures(line) {
            self.apply_map(&m[1]);
            return None;
        }
        if let Some(m) = self.patterns.map_info.captures(line) {
            let map = &m[1];
            if map != "start" {
                self.apply_map(map);
            }
            return None;
        }
        if line.contains("k_EMsgClientToGCStartMatchmaking") {
            if matches!(self.phase, GamePhase::Hideout | GamePhase::PostMatch | GamePhase::NotRunning) {
                self.phase = GamePhase::InQueue;
            }
            return None;
        }
        if line.contains("k_EMsgClientToGCStopMatchmaking") {
            if self.phase == GamePhase::InQueue {
                self.phase = GamePhase::Hideout;
            }
            return None;
        }
        if self.patterns.lobby_created.is_match(line) {
            self.prepare_match_hero_tracking();
            if matches!(
                self.phase,
                GamePhase::NotRunning
                    | GamePhase::Hideout
                    | GamePhase::InQueue
                    | GamePhase::MatchIntro
                    | GamePhase::PostMatch
            ) {
                self.enter_match_intro();
            }
            return None;
        }
        if self.patterns.lobby_destroyed.is_match(line) {
            self.end_match();
            return None;
        }
        if self.patterns.spectate_broadcast.is_match(line) {
            self.phase = GamePhase::Spectating;
            self.hideout_loaded = false;
            return None;
        }
        if let Some(m) = self.patterns.server_connect.captures(line) {
            let addr = m[1].to_ascii_lowercase();
            if !addr.contains("loopback") {
                self.local_server = addr.starts_with("127.0.0.1");
                self.prepare_match_hero_tracking();
                if matches!(
                    self.phase,
                    GamePhase::NotRunning
                        | GamePhase::Hideout
                        | GamePhase::InQueue
                        | GamePhase::MatchIntro
                        | GamePhase::PostMatch
                ) {
                    self.enter_match_intro();
                }
            }
            return None;
        }
        if let Some(m) = self.patterns.loaded_hero.captures(line) {
            let hero = normalize_hero_key(&m[1]);
            let is_hideout = self.phase == GamePhase::Hideout;
            if !is_hideout || self.hideout_loaded {
                return self.apply_hero_signal(&hero, "server_loaded_hero");
            }
            return None;
        }
        if let Some(m) = self.patterns.client_hero_vmdl.captures(line) {
            let hero = normalize_hero_key(&m[1]);
            return self.apply_hero_signal(&hero, "client_hero_vmdl");
        }
        if let Some(m) = self.patterns.server_disconnect.captures(line) {
            let reason = m[1].to_ascii_uppercase();
            if reason.contains("EXITING") {
                self.reset();
            } else if !reason.contains("LOOPDEACTIVATE")
                && matches!(
                    self.phase,
                    GamePhase::InMatch | GamePhase::MatchIntro | GamePhase::Spectating
                )
            {
                self.end_match();
            }
            return None;
        }
        if self.patterns.loop_mode_menu.is_match(line) {
            if matches!(
                self.phase,
                GamePhase::InMatch | GamePhase::MatchIntro | GamePhase::Spectating
            ) {
                self.end_match();
            }
            return None;
        }
        if let Some(m) = self.patterns.change_game_state.captures(line) {
            let name = m[1].to_ascii_lowercase();
            let id: u32 = m[2].parse().unwrap_or(0);
            let is_hideout_map = self
                .map_name
                .as_deref()
                .is_some_and(|map| HIDEOUT_MAPS.contains(&map));
            if self.phase != GamePhase::Spectating && !is_hideout_map && !self.hideout_loaded {
                if name == "matchintro" || id == 4 {
                    self.enter_match_intro();
                } else if name == "gameinprogress" || name == "inprogress" || id == 7 {
                    self.phase = GamePhase::InMatch;
                } else if name == "postgame" || id == 6 {
                    self.end_match();
                }
            }
            return None;
        }
        if let Some(m) = self.patterns.host_activate.captures(line) {
            let map = m[1].to_ascii_lowercase();
            if HIDEOUT_MAPS.contains(&map.as_str()) {
                self.hideout_loaded = true;
            }
            return None;
        }
        if let Some(m) = self.patterns.server_shutdown.captures(line) {
            let reason = m[1].to_ascii_uppercase();
            if reason.contains("EXITING") {
                self.reset();
            }
            return None;
        }
        if line.contains("Dispatching EventAppShutdown_t") || line.contains("Source2Shutdown") {
            self.reset();
        }

        None
    }

    fn apply_map(&mut self, map_name: &str) {
        if self.phase == GamePhase::Spectating {
            return;
        }
        let map_lower = map_name.to_ascii_lowercase();
        if map_lower.is_empty() || map_lower == "<empty>" {
            return;
        }

        if HIDEOUT_MAPS.contains(&map_lower.as_str()) {
            self.phase = GamePhase::Hideout;
            self.hero_key = None;
            self.hero_window_open = true;
            self.hideout_loaded = false;
            self.map_name = Some(map_lower);
            return;
        }

        self.map_name = Some(map_lower.clone());
        self.match_mode = match map_lower.as_str() {
            "new_player_basics" => MatchMode::TrainingRange,
            "street_test" | "street_test_bridge" => MatchMode::Standard,
            "dl_midtown" if self.local_server => MatchMode::Explore,
            _ => MatchMode::Unknown,
        };

        if matches!(
            self.phase,
            GamePhase::NotRunning
                | GamePhase::Hideout
                | GamePhase::InQueue
                | GamePhase::MatchIntro
                | GamePhase::InMatch
                | GamePhase::PostMatch
        ) {
            self.phase = GamePhase::InMatch;
            self.prepare_match_hero_tracking();
            self.hideout_loaded = false;
        }
    }

    fn enter_match_intro(&mut self) {
        self.phase = GamePhase::MatchIntro;
        self.match_mode = MatchMode::Unknown;
        self.prepare_match_hero_tracking();
    }

    fn end_match(&mut self) {
        self.phase = GamePhase::PostMatch;
        self.hero_key = None;
        self.hero_window_open = true;
    }

    fn prepare_match_hero_tracking(&mut self) {
        self.hero_key = None;
        self.hero_window_open = true;
    }

    fn apply_hero_signal(&mut self, hero_key: &str, source: &'static str) -> Option<HeroTrigger> {
        if matches!(self.phase, GamePhase::Spectating | GamePhase::PostMatch) {
            return None;
        }

        // If watcher started mid-session before a map line was observed, allow tracking.
        let effective_phase = if self.phase == GamePhase::NotRunning {
            GamePhase::InMatch
        } else {
            self.phase
        };

        let changed = match effective_phase {
            GamePhase::MatchIntro | GamePhase::InMatch => {
                let free_swap = matches!(self.match_mode, MatchMode::TrainingRange);
                if !free_swap {
                    if let Some(ref current) = self.hero_key {
                        if hero_key != current.as_str() {
                            return None; // Locked in for this match; ignore other models.
                        }
                        return None; // Same hero already triggered for this match.
                    } else if !self.hero_window_open {
                        return None;
                    }
                } else if self.hero_key.as_deref() == Some(hero_key) {
                    return None;
                }

                self.hero_key = Some(hero_key.to_string());
                self.hero_window_open = false;
                true
            }
            GamePhase::Hideout | GamePhase::InQueue => {
                if self.hero_key.as_deref() == Some(hero_key) {
                    return None;
                }
                self.hero_key = Some(hero_key.to_string());
                self.trigger_mode == TriggerMode::All
            }
            GamePhase::NotRunning | GamePhase::PostMatch | GamePhase::Spectating => false,
        };

        if changed {
            Some(HeroTrigger {
                hero: resolve_hero(hero_key),
                phase: effective_phase,
                source,
            })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_mode_triggers_once_for_local_hero_and_ignores_other_heroes() {
        let mut parser = LogParser::new(TriggerMode::Match);

        // Enter hideout and change hero — should NOT open in Match trigger mode.
        assert!(parser
            .process_line(r#"[Client] Map: "dl_hideout""#)
            .is_none());
        assert!(parser
            .process_line("[HostStateManager] Host activate: Loading (dl_hideout)")
            .is_none());
        assert!(parser
            .process_line("[Server] Loaded hero 1/hero_inferno")
            .is_none());

        // Enter a real match -> first hero locks in and fires once.
        assert!(parser
            .process_line("[Client] CL:  Connected to '162.254.192.10:27015'")
            .is_none());
        assert!(parser
            .process_line(r#"[Client] Map: "dl_midtown""#)
            .is_none());

        let trig = parser
            .process_line(
                "VMDL Camera Pose Success! models/heroes/digger/digger.vmdl",
            )
            .expect("should trigger on first match hero");
        assert_eq!(trig.hero.name, "Mo & Krill");
        assert_eq!(trig.hero.statlocker_slug, "mo-%26-krill");

        // Subsequent hero camera/model lines during the same match must be ignored.
        assert!(parser
            .process_line("VMDL Camera Pose Success! models/heroes/haze/haze.vmdl")
            .is_none());
        assert!(parser
            .process_line("VMDL Camera Pose Success! models/heroes/digger/digger.vmdl")
            .is_none());

        // Next match resets the lock and triggers again.
        assert!(parser
            .process_line("[Client] Disconnecting from server: NETWORK_DISCONNECT_DISCONNECT_BY_USER")
            .is_none());
        assert!(parser
            .process_line("Lobby 12345 for Match 67890 created")
            .is_none());
        let trig2 = parser
            .process_line("VMDL Camera Pose Success! models/heroes_wip/archer_v2/archer.vmdl")
            .expect("should trigger for next match");
        assert_eq!(trig2.hero.name, "Grey Talon");
    }

    #[test]
    fn all_mode_triggers_in_hideout_too() {
        let mut parser = LogParser::new(TriggerMode::All);

        assert!(parser
            .process_line(r#"[Client] Map: "dl_hideout""#)
            .is_none());
        assert!(parser
            .process_line("[HostStateManager] Host activate: Loading (dl_hideout)")
            .is_none());

        let t1 = parser
            .process_line("[Server] Loaded hero 1/hero_inferno")
            .expect("should trigger in hideout under TriggerMode::All");
        assert_eq!(t1.hero.name, "Infernus");

        // Duplicate same hero doesn't re-trigger.
        assert!(parser
            .process_line("[Server] Loaded hero 1/hero_inferno")
            .is_none());

        // Switching hero in hideout triggers again.
        let t2 = parser
            .process_line("[Server] Loaded hero 1/hero_doorman")
            .expect("should trigger on hideout hero swap");
        assert_eq!(t2.hero.name, "The Doorman");
    }

    #[test]
    fn training_range_allows_hero_swaps() {
        let mut parser = LogParser::new(TriggerMode::Match);

        assert!(parser
            .process_line("[Client] CL:  Connected to '127.0.0.1:27015'")
            .is_none());
        assert!(parser
            .process_line(r#"[Client] Map: "new_player_basics""#)
            .is_none());

        let t1 = parser
            .process_line("[Server] Loaded hero 1/hero_haze")
            .expect("first sandbox hero");
        assert_eq!(t1.hero.name, "Haze");

        let t2 = parser
            .process_line("[Server] Loaded hero 1/hero_lash")
            .expect("swapped sandbox hero");
        assert_eq!(t2.hero.name, "Lash");
    }

    #[test]
    fn spectating_never_triggers() {
        let mut parser = LogParser::new(TriggerMode::All);
        assert!(parser.process_line("Playing Broadcast 999").is_none());
        assert!(parser
            .process_line("VMDL Camera Pose Success! models/heroes/haze/haze.vmdl")
            .is_none());
    }
}
