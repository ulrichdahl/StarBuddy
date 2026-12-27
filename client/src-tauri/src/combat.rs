//! Kills the Game.log tells of: a ship the player destroyed, the player's
//! own ship destroyed by someone else, and, when the player switched it on,
//! other players' fights nearby. Shown on Home and in the status window;
//! never sent to the server.
//!
//! The game writes one `<Vehicle Destroyed>` line per ship that blows up
//! within streaming range, with the ship's owner (an id, no name) and the
//! killer (a name and an id). The pilot is never named (`driver [0]`), so a
//! borrowed ship counts as its owner's. 5.0 logs no deaths on foot.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

static DESTROYED_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^<([^>]+)>.*<Vehicle Destroyed> Vehicle '[^']*' \[\d+\] class '([^']+)' \(owner player \[(\d+)\], driver \[\d+\]\) destroyed: reason \[(\w+)\] level \[\d+\] -> \[(\d+)\].*? killer '([^']*)' \[(\d+)\]",
    )
    .unwrap()
});
/// Lines that name a player beside their id: `Player RavenMind[204…]`, `'Xyn2b08' [204…]`.
static NAMED_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:Player |')([A-Za-z0-9_-]{3,})'? ?\[(\d{9,})\]").unwrap());
/// An entity rather than a player: names end in their object number
/// (`AIModule_Unmanned_PU_SecurityNetwork_1020822628361`, `RSI_Galaxy_1002302456161`).
static ENTITY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"_\d{6,}$").unwrap());
/// What the game appends to an NPC's ship class: `_PU_AI_CRIM`, `_AI_Super_Crim`, `_PU_AI_CRIM_IK`.
static NPC_SUFFIX_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(_PU)?_AI(_.*)?$").unwrap());

#[derive(Debug, Clone, PartialEq)]
pub enum Kill {
    /// The player destroyed someone's ship: an NPC's, or a player's, named
    /// when the log has named them before.
    Made { at: String, class: String, npc: bool, owner: Option<String>, disabled: bool, raw: String },
    /// Someone destroyed the player's ship. `by` is None for an NPC or a turret.
    Suffered { at: String, class: String, by: Option<String>, disabled: bool, raw: String },
    /// A fight nearby the player had no part in, with a player on at least
    /// one side. Shown only when the player switched that on.
    Seen { at: String, class: String, by: Option<String>, npc: bool, owner: Option<String>, disabled: bool, raw: String },
}

/// Remembers which names go with which ids, since an owner is only an id.
#[derive(Default)]
pub struct Combat {
    names: HashMap<String, String>,
}

impl Combat {
    /// One log line; `me` is the logged-in character's id (geid).
    pub fn feed(&mut self, line: &str, me: Option<&str>) -> Option<Kill> {
        let line = line.trim_end_matches(['\r', '\n']);
        let Some(c) = DESTROYED_RE.captures(line) else {
            if line.contains("Player ") || line.contains("' [") || line.contains("'[") {
                for n in NAMED_ID_RE.captures_iter(line) {
                    if !ENTITY_RE.is_match(&n[1]) {
                        self.names.insert(n[2].to_string(), n[1].to_string());
                    }
                }
            }
            return None;
        };
        let me = me?;
        let (at, class, owner, reason, level, killer, killer_id) = (&c[1], &c[2], &c[3], &c[4], &c[5], &c[6], &c[7]);
        // `killer 'none'`: nobody, as in a crash.
        let nobody = killer.eq_ignore_ascii_case("none");
        let player_killer = killer_id != "0" && !nobody && !ENTITY_RE.is_match(killer);
        if player_killer {
            self.names.insert(killer_id.to_string(), killer.to_string());
        }
        let disabled = level == "1";
        let class = class.to_string();
        let raw = line.to_string();
        if killer_id == me && owner != me {
            let npc = owner == "0";
            let owner = self.names.get(owner).cloned();
            return Some(Kill::Made { at: at.to_string(), class, npc, owner, disabled, raw });
        }
        if owner == me && killer_id != me && reason != "GameRules" {
            // The ship itself as killer, or nobody: it crashed or blew up on its own.
            if !player_killer && (killer.starts_with(class.as_str()) || (nobody && reason == "Collision")) {
                return None;
            }
            let by = player_killer.then(|| killer.to_string());
            return Some(Kill::Suffered { at: at.to_string(), class, by, disabled, raw });
        }
        if killer_id == me || owner == me {
            return None;
        }
        let npc = owner == "0";
        // A ship that crashed on its own, or its owner's own self-destruct or
        // crash: no fight.
        if (!player_killer && killer.starts_with(class.as_str())) || nobody || killer_id == owner || reason == "GameRules" {
            return None;
        }
        // NPCs fighting NPCs: nobody's fight.
        if npc && !player_killer {
            return None;
        }
        let by = player_killer.then(|| killer.to_string());
        let owner = self.names.get(owner).cloned();
        Some(Kill::Seen { at: at.to_string(), class, by, npc, owner, disabled, raw })
    }
}

/// The localization keys to try for a ship class, most specific first:
/// `ANVL_Hornet_F7CS_PU_AI_CRIM` → `vehicle_NameANVL_Hornet_F7CS_PU_AI_CRIM`,
/// `vehicle_NameANVL_Hornet_F7CS`, `vehicle_NameANVL_Hornet`.
pub fn name_keys(class: &str) -> Vec<String> {
    let mut stem = class.to_string();
    let mut keys = vec![format!("vehicle_Name{stem}")];
    if let Some(m) = NPC_SUFFIX_RE.find(class).filter(|m| m.start() > 0) {
        stem = class[..m.start()].to_string();
        keys.push(format!("vehicle_Name{stem}"));
    }
    while let Some((head, _)) = stem.rsplit_once('_') {
        if !head.contains('_') {
            break;
        }
        stem = head.to_string();
        keys.push(format!("vehicle_Name{stem}"));
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "204821589375";

    #[test]
    fn my_ship_destroyed_by_a_player() {
        let mut c = Combat::default();
        let k = c.feed("<2026-12-25T13:00:38.937Z> [Notice] <Vehicle Destroyed> Vehicle 'ANVL_Hornet_F7_Mk2_Collector_Mod_1025041793479' [1025041793479] class 'ANVL_Hornet_F7_Mk2_Collector_Mod' (owner player [204821589375], driver [0]) destroyed: reason [SelfDestruct] level [0] -> [2] flags [2022] killer 'Rans0mWare' [204772567539] authority [0] [Team_VehicleFeatures][Vehicle]", Some(ME));
        assert!(matches!(k, Some(Kill::Suffered { ref by, disabled: false, .. }) if by.as_deref() == Some("Rans0mWare")));
    }

    #[test]
    fn a_ship_i_destroyed_names_its_owner_when_seen() {
        let mut c = Combat::default();
        c.feed("<2026-12-25T13:09:52.618Z> [Notice] <Vehicle Destroyed> Vehicle 'ORIG_325a_PU_AI_CRIM_1025325740479' [1025325740479] class 'ORIG_325a_PU_AI_CRIM' (owner player [0], driver [0]) destroyed: reason [Combat] level [0] -> [2] flags [4066] killer 'CorvinMarus' [204821708186] authority [0]", Some(ME));
        let k = c.feed("<2026-12-25T13:11:10.318Z> [Notice] <Vehicle Destroyed> Vehicle 'ORIG_m80_1024545139838' [1024545139838] class 'ORIG_m80' (owner player [204821708186], driver [0]) destroyed: reason [SelfDestruct] level [0] -> [2] flags [2022] killer 'RavenMind' [204821589375] authority [0]", Some(ME));
        assert!(matches!(k, Some(Kill::Made { ref owner, ref class, .. }) if owner.as_deref() == Some("CorvinMarus") && class == "ORIG_m80"));
    }

    #[test]
    fn an_npc_i_destroyed_has_no_owner() {
        let mut c = Combat::default();
        let k = c.feed("<2026-12-26T18:49:32.258Z> [Notice] <Vehicle Destroyed> Vehicle 'ANVL_Hornet_F7CS_PU_AI_CRIM_1025462742442' [1025462742442] class 'ANVL_Hornet_F7CS_PU_AI_CRIM' (owner player [0], driver [0]) destroyed: reason [Combat] level [0] -> [2] flags [4066] killer 'RavenMind' [204821589375] authority [0]", Some(ME));
        assert!(matches!(k, Some(Kill::Made { npc: true, owner: None, .. })));
    }

    #[test]
    fn others_fights_and_my_own_self_destruct_are_not_mine() {
        let mut c = Combat::default();
        // Someone else's kill nearby: seen, not mine.
        assert!(matches!(c.feed("<2026-12-26T18:49:48.071Z> [Notice] <Vehicle Destroyed> Vehicle 'RSI_Scorpius_Antares_PU_AI_CRIM_1025462742438' [1025462742438] class 'RSI_Scorpius_Antares_PU_AI_CRIM' (owner player [0], driver [0]) destroyed: reason [Combat] level [0] -> [2] flags [4066] killer 'Tini_Warlord' [204100491314] authority [0]", Some(ME)), Some(Kill::Seen { npc: true, ref by, .. }) if by.as_deref() == Some("Tini_Warlord")));
        // Someone crashing their own ship: no fight.
        assert_eq!(c.feed("<2026-12-26T18:43:26.301Z> [Notice] <Vehicle Destroyed> Vehicle 'XIAN_Nox_Collector_Mod_1029544562462' [1029544562462] class 'XIAN_Nox_Collector_Mod' (owner player [204821703204], driver [0]) destroyed: reason [Collision] level [0] -> [2] flags [4066] killer 'Xyn2b08' [204821703204] authority [0]", Some(ME)), None);
        // ...but the ship they crashed into was someone's.
        assert!(matches!(c.feed("<2026-12-26T18:43:26.301Z> [Notice] <Vehicle Destroyed> Vehicle 'DRAK_Dragonfly_1030816987840' [1030816987840] class 'DRAK_Dragonfly' (owner player [204100491314], driver [0]) destroyed: reason [Collision] level [0] -> [2] flags [4066] killer 'Xyn2b08' [204821703204] authority [0]", Some(ME)), Some(Kill::Seen { npc: false, ref owner, .. }) if owner.as_deref() == Some("Tini_Warlord")));
        // My own self-destruct.
        assert_eq!(c.feed("<2026-12-26T19:00:13.833Z> [Notice] <Vehicle Destroyed> Vehicle 'RSI_Galaxy_1026256802730' [1026256802730] class 'RSI_Galaxy' (owner player [204821589375], driver [0]) destroyed: reason [SelfDestruct] level [0] -> [2] flags [2022] killer 'RavenMind' [204821589375] authority [0]", Some(ME)), None);
        // My ship blowing up on its own.
        assert_eq!(c.feed("<2026-12-25T20:17:29.664Z> [Notice] <Vehicle Destroyed> Vehicle 'RSI_Galaxy_1002302456161' [1002302456161] class 'RSI_Galaxy' (owner player [204821589375], driver [0]) destroyed: reason [SelfDestruct] level [0] -> [2] flags [16482] killer 'RSI_Galaxy_1002302456161' [1002302456161] authority [0]", Some(ME)), None);
        // Not logged in yet: nobody to call "me".
        assert_eq!(c.feed("<2026-12-25T13:00:38.937Z> [Notice] <Vehicle Destroyed> Vehicle 'X_1' [1] class 'X' (owner player [204821589375], driver [0]) destroyed: reason [Combat] level [0] -> [2] flags [0] killer 'Rans0mWare' [204772567539] authority [0]", None), None);
    }

    #[test]
    fn a_turret_kill_has_no_player() {
        let mut c = Combat::default();
        let k = c.feed("<2026-12-26T18:09:34.699Z> [Notice] <Vehicle Destroyed> Vehicle 'ANVL_C8_Pisces_1013647320830' [1013647320830] class 'ANVL_C8_Pisces' (owner player [204821589375], driver [0]) destroyed: reason [Combat] level [0] -> [2] flags [4066] killer 'AIModule_Unmanned_PU_SecurityNetwork_1020822628361' [1020822628361] authority [0]", Some(ME));
        assert!(matches!(k, Some(Kill::Suffered { by: None, .. })));
    }

    #[test]
    fn ship_classes_fall_back_to_shorter_keys() {
        assert_eq!(
            name_keys("ANVL_Hornet_F7CS_PU_AI_CRIM"),
            ["vehicle_NameANVL_Hornet_F7CS_PU_AI_CRIM", "vehicle_NameANVL_Hornet_F7CS", "vehicle_NameANVL_Hornet"]
        );
        assert_eq!(name_keys("ORIG_m80"), ["vehicle_NameORIG_m80"]);
        assert_eq!(name_keys("MISC_Fury_AI_Super_Crim")[1], "vehicle_NameMISC_Fury");
        assert_eq!(name_keys("AEGS_Gladius_PU_AI_CRIM_IK")[1], "vehicle_NameAEGS_Gladius");
    }
}

/// `STARBUDDY_LOGS=<logbackups dir> cargo test --lib combat::real -- --ignored --nocapture`
#[cfg(test)]
mod real {
    use super::*;

    #[test]
    #[ignore]
    fn real() {
        let dir = std::env::var("STARBUDDY_LOGS").expect("STARBUDDY_LOGS");
        let login = Regex::new(r"Character: .*?\bgeid (\d+) ").unwrap();
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
        files.sort();
        for f in files {
            let text = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).into_owned();
            let (mut c, mut me) = (Combat::default(), None::<String>);
            for line in text.lines() {
                if let Some(m) = login.captures(line) {
                    me = Some(m[1].to_string());
                }
                if let Some(k) = c.feed(line, me.as_deref()) {
                    match k {
                        Kill::Made { at, class, npc, owner, disabled, .. } => println!("{at} KILL {class} npc={npc} owner={owner:?} disabled={disabled}"),
                        Kill::Suffered { at, class, by, disabled, .. } => println!("{at} KILLED {class} by={by:?} disabled={disabled}"),
                        Kill::Seen { at, class, by, npc, owner, disabled, .. } => println!("{at} SEEN {class} by={by:?} npc={npc} owner={owner:?} disabled={disabled}"),
                    }
                }
            }
        }
    }
}
