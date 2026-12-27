//! Mission cooldowns: after a contract is finished, the game keeps it off
//! that player's mission board for a while. The wait is in the game files
//! (gamedata/mission-cooldowns.json, from scripts/extract-mission-cooldowns.py);
//! when it began is the Game.log's completion line. Every finished mission
//! that has one gets a timer, tracked pool or not, kept in `cooldowns.json`
//! in the config folder so it outlives the client and the game. The pool
//! window counts it down and then says it is ready for READY_FOR, after
//! which it is forgotten.
//!
//! Nothing of this is sent to the server.

use crate::fs_atomic;
use crate::game_dir::MISSION_COMPLETED;
use crate::lock::LockExt;
use crate::LogEvent;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// How long a timer that ran out stays, saying the mission is back.
pub(crate) const READY_FOR_MS: u64 = 15 * 60 * 1000;

/// One title and its wait, in minutes: `min` the soonest the mission can be
/// back, `max` the latest.
#[derive(Deserialize)]
struct Entry {
    title: String,
    min: f64,
    max: f64,
}

#[derive(Deserialize)]
struct Table {
    missions: Vec<Entry>,
}

/// The table, each title made a pattern: "…" (a name or place the game
/// fills in) matches anything. Most specific first, as the file is sorted.
static TABLE: LazyLock<Vec<(Regex, Entry)>> = LazyLock::new(|| {
    let table: Table = serde_json::from_str(include_str!("../gamedata/mission-cooldowns.json")).unwrap_or(Table { missions: Vec::new() });
    table
        .missions
        .into_iter()
        .filter_map(|e| {
            let parts: Vec<String> = e.title.split('…').map(|p| regex::escape(p.trim())).collect();
            let re = Regex::new(&format!("(?i)^{}$", parts.join(".+"))).ok()?;
            Some((re, e))
        })
        .collect()
});

/// One running (or just finished) cooldown.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Cooldown {
    /// The title as the game files write it, "…" and all: what the pool
    /// window matches its missions on.
    pub key: String,
    /// The title as the log wrote it, with the name filled in.
    pub title: String,
    pub mission_id: Option<String>,
    /// Unix milliseconds: when it was finished, the soonest it can be back,
    /// and when it surely is.
    pub ended_ms: u64,
    pub ready_from_ms: u64,
    pub ready_ms: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    cooldowns: Vec<Cooldown>,
}

pub struct CooldownState {
    list: Mutex<Vec<Cooldown>>,
    path: Option<PathBuf>,
}

impl CooldownState {
    pub fn load(app: &AppHandle) -> Self {
        let path = app.path().app_config_dir().ok().map(|d| d.join("cooldowns.json"));
        let stored: Stored = path.as_deref().and_then(fs_atomic::read_json).unwrap_or_default();
        Self { list: Mutex::new(stored.cooldowns), path }
    }

    /// The timers still worth showing, dropping the rest.
    fn current(&self, now: u64) -> Vec<Cooldown> {
        let mut list = self.list.lock_or_recover();
        let before = list.len();
        list.retain(|c| c.ready_ms + READY_FOR_MS > now);
        if list.len() != before {
            self.save(&list);
        }
        list.clone()
    }

    fn save(&self, list: &[Cooldown]) {
        let Some(path) = &self.path else { return };
        let stored = Stored { cooldowns: list.to_vec() };
        if let Err(e) = serde_json::to_vec_pretty(&stored).map_err(std::io::Error::other).and_then(|b| fs_atomic::write(path, &b)) {
            log::warn!("cooldowns not saved: {e}");
        }
    }

    /// Start a timer for `c` unless it is known already or long over.
    /// True when it was added.
    fn add(&self, c: Cooldown, now: u64) -> bool {
        if c.ready_ms + READY_FOR_MS <= now {
            return false;
        }
        let mut list = self.list.lock_or_recover();
        let known = list.iter().any(|o| match (&o.mission_id, &c.mission_id) {
            (Some(a), Some(b)) => a == b,
            _ => o.title == c.title && o.ended_ms == c.ended_ms,
        });
        if known {
            return false;
        }
        // A mission taken again and finished: the new timer replaces the old.
        list.retain(|o| o.title != c.title);
        list.push(c);
        list.sort_by_key(|c| c.ready_ms);
        self.save(&list);
        true
    }
}

/// The cooldown a finished mission starts, if its title has one.
pub(crate) fn cooldown_for(event: &LogEvent) -> Option<Cooldown> {
    if event.kind != MISSION_COMPLETED {
        return None;
    }
    let title = event.detail.trim();
    let (_, entry) = TABLE.iter().find(|(re, _)| re.is_match(title))?;
    let ended_ms = iso_ms(&event.timestamp)?;
    let minutes = |m: f64| (m * 60_000.0) as u64;
    Some(Cooldown {
        key: entry.title.clone(),
        title: title.to_string(),
        mission_id: event.mission_id.clone(),
        ended_ms,
        ready_from_ms: ended_ms + minutes(entry.min),
        ready_ms: ended_ms + minutes(entry.max),
    })
}

/// Called for every event the watcher reads, the ones already in the log
/// when it starts included, so a mission finished before the client was
/// opened still gets its timer.
pub(crate) fn record(app: &AppHandle, event: &LogEvent) {
    let Some(c) = cooldown_for(event) else { return };
    let Some(state) = app.try_state::<CooldownState>() else { return };
    let now = now_ms();
    if state.add(c, now) {
        let _ = app.emit("mission-cooldowns", state.current(now));
    }
}

#[tauri::command]
pub fn mission_cooldowns(state: tauri::State<CooldownState>) -> Vec<Cooldown> {
    state.current(now_ms())
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Unix milliseconds of a Game.log time: `2026-12-27T19:04:23.626Z`, always UTC.
pub(crate) fn iso_ms(s: &str) -> Option<u64> {
    let s = s.trim().trim_end_matches('Z');
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':');
    let (hh, mm) = (t.next()?.parse::<i64>().ok()?, t.next()?.parse::<i64>().ok()?);
    let secs: f64 = t.next()?.parse().ok()?;
    // Days from the civil date (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let ms = ((days * 86_400 + hh * 3600 + mm * 60) as f64 + secs) * 1000.0;
    (ms >= 0.0).then_some(ms.round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(title: &str, at: &str) -> LogEvent {
        let mut e = LogEvent::new(MISSION_COMPLETED, at, title.to_string(), "Game.log", "");
        e.mission_id = Some("85aab65a-718e-4d1a-b7a1-4f6dbd1f1c5f".to_string());
        e
    }

    #[test]
    fn log_times_convert() {
        assert_eq!(iso_ms("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(iso_ms("2026-12-27T19:04:23.626Z"), Some(1_798_398_263_626));
        assert_eq!(iso_ms("2024-02-29T12:00:00Z"), Some(1_709_208_000_000));
        assert_eq!(iso_ms("garbage"), None);
    }

    #[test]
    fn a_named_title_matches_its_placeholder() {
        // headhunters_killship_asteroid_rank1_title_001 = "Target at ~mission(Location) "
        let c = cooldown_for(&done("Target at Asteroid Base Exterior", "2026-12-27T19:04:23.626Z")).expect("a cooldown");
        assert_eq!(c.key, "Target at …");
        assert_eq!(c.title, "Target at Asteroid Base Exterior");
        assert_eq!(c.ready_from_ms - c.ended_ms, 35 * 60_000);
        assert_eq!(c.ready_ms - c.ended_ms, 55 * 60_000);
    }

    #[test]
    fn the_most_specific_title_wins() {
        let c = cooldown_for(&done("Verified Bounty: Hop Hamada at QV Breaker Station", "2026-12-27T19:00:00.000Z")).expect("a cooldown");
        assert_eq!(c.key, "Verified Bounty: … at QV Breaker Station");
    }

    #[test]
    fn missions_without_a_cooldown_and_other_events_start_none() {
        assert!(cooldown_for(&done("Stop Vanduul and Shattered Blade Hostilities", "2026-12-27T19:00:00.000Z")).is_none());
        let mut bp = done("Simple Hit", "2026-12-27T19:00:00.000Z");
        bp.kind = "blueprint".to_string();
        assert!(cooldown_for(&bp).is_none());
    }

    #[test]
    fn timers_are_kept_once_and_dropped_when_long_over() {
        let state = CooldownState { list: Mutex::new(Vec::new()), path: None };
        let c = cooldown_for(&done("Simple Hit", "2026-12-27T19:00:00.000Z")).expect("a cooldown");
        let now = c.ended_ms + 60_000;
        assert!(state.add(c.clone(), now));
        assert!(!state.add(c.clone(), now), "the same completion read twice");
        assert_eq!(state.current(now).len(), 1);
        // Shown as ready for a quarter of an hour, then gone.
        assert_eq!(state.current(c.ready_ms + READY_FOR_MS - 1).len(), 1);
        assert!(state.current(c.ready_ms + READY_FOR_MS).is_empty());
        // Read again from an old log once it is over: not brought back.
        assert!(!state.add(c, now + 10 * 3_600_000));
    }
}
