//! EXPERIMENT: where the player is, read once a second from the game's
//! `r_DisplayInfo` debug text, with one beacon to steer to.
//!
//! The debug text lists the coordinate frames the player is in, innermost
//! first, down to the solar system's and `Root`. A beacon is kept in one
//! frame: the planet's (`OOC_Stanton_4_Microtech`, which turns with the
//! planet, so a point on the ground stays put in it) when set on or near a
//! planet, the solar system's otherwise. Either way it also keeps the exact
//! SolarSystem zone name, whose number is particular to the shard: Nyx and
//! Stanton on one shard were `…370` and `…366`, Nyx on two shards `…073` and
//! `…059`.
//!
//! Runs only while the beacon window is open and screen reading is on.

pub mod glyphs;
pub mod nav;
pub mod parse;
pub mod orient;
pub mod places;
pub mod recorder;
pub mod stable;
pub mod telemetry;

use crate::lock::LockExt;
use nav::Nav;
use parse::{Fix, Zone};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// The overlay window's name.
pub const WINDOW: &str = "beacon";

/// The corner is read once a second, and six times a second within NEAR of
/// the beacon, where one read a second at 120 m/s was one every 130 m. The
/// telemetry's heading and speed come many times a second, so the window is
/// refreshed in between.
const PERIOD: Duration = Duration::from_secs(1);
const NEAR_PERIOD: Duration = Duration::from_millis(166);
const NEAR: f64 = 1000.0;
const TICK: Duration = Duration::from_millis(83);
const TELEMETRY_EVERY: Duration = Duration::from_millis(250);
/// Velocity is taken over about this much history: at six reads a second
/// two reads are too close together for a steady direction.
const HISTORY: f64 = 1.0;
/// Above this the debug text's speed is quantum travel, during which the
/// telemetry's speed freezes at what it was before the jump.
const QUANTUM: f64 = 1000.0;
/// Two fixes further apart than this say nothing about speed.
const SPEED_GAP: f64 = 5.0;

static TEMPLATES: LazyLock<glyphs::Templates> = LazyLock::new(glyphs::Templates::builtin);

/// The beacon being steered to: one of the player's own, an org mate's
/// shared one from the website, or one set here while offline.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Beacon {
    /// The website's id; None for one never saved there.
    #[serde(default)]
    pub id: Option<serde_json::Value>,
    pub name: String,
    /// The SolarSystem zone's exact name: system and shard.
    pub shard: String,
    /// The shard by the id the game joins it with (`pub_euw1b_13459838_050`),
    /// when it was known.
    #[serde(default)]
    pub shard_id: Option<String>,
    /// The name the join screen shows for it (`leveling_galaxy`), when known.
    #[serde(default)]
    pub shard_name: Option<String>,
    /// The star system's name, `Stanton`, when it was known.
    #[serde(default)]
    pub system: Option<String>,
    /// The frame `pos` is in: a planet's (`OOC_Stanton_3_ArcCorp`), which
    /// turns with the planet, or the solar system's.
    pub frame: String,
    pub pos: [f64; 3],
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub server: Option<String>,
    /// Who set it, for an org mate's beacon.
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub mine: bool,
}

/// Where the player is, as a new beacon would be set.
#[derive(Serialize, Clone, Default)]
pub struct Here {
    pub shard: String,
    /// The shard's join id, from the game's telemetry or its log.
    pub shard_id: Option<String>,
    /// Its name, from the telemetry's field for it. The game leaves that empty
    /// (seen on 5.0 LIVE), and neither the log nor r_DisplayInfo has it.
    pub shard_name: Option<String>,
    pub system: Option<String>,
    pub frame: String,
    pub pos: [f64; 3],
    pub location: Option<String>,
    pub server: Option<String>,
    /// A short name for the place, for a new beacon's default name.
    pub area: String,
    /// The frame's name on the star map (`ArcCorp`, `ARC L2`), when the game has one.
    pub place: Option<String>,
}

/// What the window shows.
#[derive(Serialize, Clone, Default)]
pub struct View {
    /// `off` (screen reading off), `waiting` (no frame yet), `no-text`
    /// (nothing readable: r_DisplayInfo off?) or `ok`.
    pub status: &'static str,
    /// Seconds since the position was read.
    pub age: Option<f64>,
    pub speed: Option<f64>,
    pub here: Option<Here>,
    pub beacon: Option<Beacon>,
    pub nav: Option<Nav>,
    /// Why there is no way to the beacon: `system` (it is in another star
    /// system) or `frame` (on a planet you are not near).
    pub beacon_elsewhere: Option<&'static str>,
    /// The beacon's frame by its star map name (`ARC L2`): where to fly.
    pub beacon_place: Option<String>,
    /// Steering to it, with a doubt: `shard` (set on another shard; the
    /// coordinates match, what was left there may not).
    pub beacon_warning: Option<&'static str>,
    /// The last read was held back as a likely misread.
    pub held: bool,
    /// The last read had `CamDir`: which way the player faces is known, and
    /// on a planet the radar waits only for the planet's turn (orient.rs).
    pub cam: bool,
    /// Which way the player faces, in the axes of `here.frame`: right,
    /// forward and up. For mates on the radar, whose positions come in that
    /// frame (the window turns them into the camera's axes).
    pub facing: Option<[[f64; 3]; 3]>,
    /// Up, down or dead, from the game's telemetry: told to mates nearby.
    pub life: Option<telemetry::Life>,
    /// What the reader saw, for the details.
    pub lines: Vec<String>,
}

#[derive(Default)]
struct State {
    last: Option<(Fix, Instant)>,
    vels: Vec<(String, [f64; 3])>,
    stable: stable::Stabilizer,
    /// Star system names seen per SolarSystem zone, for fixes that do not say.
    systems: std::collections::HashMap<String, String>,
    beacon: Option<Beacon>,
    view: View,
    /// Recent fixes' zones, for velocity over HISTORY.
    history: std::collections::VecDeque<(Vec<Zone>, Instant)>,
    /// Planets' centres, to turn the camera into a planet's frame.
    planets: orient::Planets,
    /// `SolarSystem_<n>` zones read per Game.log shard, and how often.
    shard_systems: std::collections::HashMap<String, std::collections::HashMap<String, u32>>,
    /// Game.log's last location: its code and the name players see.
    log_place: Option<(String, String)>,
    /// The shard Game.log last joined.
    log_shard: Option<String>,
}

/// A `SolarSystem_<n>` read with a digit or two wrong, put right. While
/// Game.log names the same shard, a system's zone keeps its number, so the
/// one read most often stands (on snow `926599…` read for `926699…`).
fn settle_system(seen: &mut std::collections::HashMap<String, u32>, zones: &mut [Zone]) {
    for z in zones.iter_mut().filter(|z| z.name.starts_with("SolarSystem_")) {
        let near = seen
            .iter()
            .filter(|(k, n)| **n >= 3 && k.len() == z.name.len() && k.chars().zip(z.name.chars()).filter(|(a, b)| a != b).count() <= 2)
            .max_by_key(|(_, n)| **n)
            .map(|(k, _)| k.clone());
        let key = near.unwrap_or_else(|| z.name.clone());
        *seen.entry(key.clone()).or_default() += 1;
        z.name = key;
    }
}

/// Whether the screen's location line (`Stanton1 Lorv1lle  (LZ : …)`,
/// `RR HdR LEO`) is a misread of Game.log's location code
/// (`Stanton1_Lorville`, `RR_HUR_LEO`): then the log's name is the place's,
/// exact, and the screen says it is still where the player is.
fn same_place(screen: &str, code: &str) -> bool {
    let read = screen.split('(').next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join("_");
    !read.is_empty() && stable::distance(&read.to_ascii_lowercase(), &code.to_ascii_lowercase()) <= (code.len() / 5).max(2)
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn planets_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("planets.json"))
}

fn beacon_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("beacon.json"))
}

fn here(state: &State) -> Option<Here> {
    let (fix, _) = state.last.as_ref()?;
    let system = fix.system()?;
    let frame = fix.planet_zone().unwrap_or(system);
    let place = places::name(&frame.name);
    Some(Here {
        shard: system.name.clone(),
        shard_id: telemetry::info().and_then(|i| i.shard).or_else(|| state.log_shard.clone()),
        shard_name: telemetry::info().filter(|i| i.shard.is_some()).and_then(|i| i.shard_name).filter(|n| !n.is_empty()),
        system: fix.system_name().or_else(|| state.systems.get(&system.name).cloned()),
        frame: frame.name.clone(),
        pos: frame.pos,
        location: fix.location.clone(),
        server: fix.server.clone(),
        // The game's own name for the place, from its telemetry, when it is
        // on; else Game.log's when it agrees with the screen; else the screen's.
        area: match (telemetry::info().as_ref().and_then(|i| i.here().map(str::to_string)), &state.log_place, &fix.location) {
            (Some(name), _, _) => name,
            (None, Some((code, name)), Some(screen)) if same_place(screen, code) => name.clone(),
            _ => fix.area(place.as_deref()),
        },
        place,
    })
}

fn refresh(state: &mut State) {
    let now = Instant::now();
    state.view.age = state.last.as_ref().map(|(_, at)| now.duration_since(*at).as_secs_f64());
    let planet = state.last.as_ref().and_then(|(f, _)| f.planet_zone().map(|z| z.name.clone()));
    let read = nav::ground_speed(&state.vels, planet.as_deref()).map(|(_, v)| v);
    let flight = telemetry::flight();
    // The game's own number while it has one, the debug text's in quantum
    // travel and on foot.
    state.view.speed = match (flight, read) {
        (Some(f), Some(r)) if f.quantum || r > QUANTUM => Some(r),
        (Some(f), _) => Some(f.speed),
        (None, r) => r,
    };
    state.view.here = here(state);
    state.view.cam = state.last.as_ref().is_some_and(|(f, _)| f.cam.is_some());
    state.view.beacon = state.beacon.clone();
    state.view.beacon_elsewhere = None;
    state.view.beacon_place = state.beacon.as_ref().and_then(|b| places::name(&b.frame));
    state.view.beacon_warning = None;
    state.view.nav = None;
    state.view.life = telemetry::life();
    state.view.facing = match (&state.last, &state.view.here) {
        (Some((fix, _)), Some(here)) => fix
            .cam
            .map(orient::Facing::from_camdir)
            .and_then(|f| state.planets.facing_in(&here.frame, f, &fix.zones))
            .map(|f| [f.right, f.forward, f.up]),
        _ => None,
    };
    let (Some((fix, _)), Some(here), Some(b)) = (&state.last, &state.view.here, &state.beacon) else { return };
    let mut frame = b.frame.clone();
    if here.shard != b.shard {
        // Another shard of the same system has the same coordinates (Levski
        // measured 1 km apart across two shards); another system does not.
        // Without both names a space beacon is steered to, with the warning.
        if let (Some(a), Some(c)) = (&here.system, &b.system) {
            if a != c {
                state.view.beacon_elsewhere = Some("system");
                return;
            }
        }
        state.view.beacon_warning = Some("shard");
        if frame == b.shard {
            frame = here.shard.clone();
        }
    }
    let target = [Zone { name: frame, pos: b.pos }];
    let planets = &state.planets;
    let look = fix.cam.map(orient::Facing::from_camdir);
    let facing = |frame: &str| look.and_then(|f| planets.facing_in(frame, f, &fix.zones));
    let nav = nav::to_beacon(&fix.zones, &target, &state.vels, flight.and_then(|f| f.heading), Some(&facing));
    state.view.nav = nav;
    match &mut state.view.nav {
        None => state.view.beacon_elsewhere = Some("frame"),
        // No closing speed from the debug text yet: the game's speed, when
        // the nose is near enough the beacon for it to count.
        Some(n) if n.eta.is_none() => {
            if let (Some(s), Some(t)) = (state.view.speed, n.turn) {
                if s > 1.0 && t.abs() < 20.0 {
                    n.eta = Some(n.distance / s);
                }
            }
        }
        Some(_) => {}
    }
}

fn publish(app: &AppHandle, view: View) {
    crate::overlay::emit_to_overlay(app, WINDOW, "location-view", view);
}

/// One look at the corner.
fn pass(app: &AppHandle) {
    let status;
    let mut read = None;
    if !crate::reading::state(app).on {
        status = "off";
    } else if let Some(frame) = crate::capture::latest() {
        let started = Instant::now();
        let (x, y, w, h) = glyphs::corner(frame.width, frame.height);
        let cut = frame.rect_rgb(x, y, w, h);
        drop(frame);
        match cut {
            Ok(cap) => {
                let ink = glyphs::Ink::new(&cap.rgb, cap.width as usize, cap.height as usize);
                let lines = ink.read_all(&TEMPLATES);
                let fix = parse::parse(&lines);
                status = if fix.zones.is_empty() { "no-text" } else { "ok" };
                read = Some((fix, lines, started.elapsed().as_secs_f64() * 1000.0, cap));
            }
            Err(e) => {
                log::debug!("location: {e}");
                status = "waiting";
            }
        }
    } else {
        status = "waiting";
    }

    let mut record = None;
    let mut learned = None;
    let session = app.try_state::<crate::game_session::SessionState>().map(|s| s.current());
    let view = {
        let mut state = STATE.lock_or_recover();
        state.view.status = status;
        state.log_place = session.as_ref().and_then(|s| s.location_code.clone().zip(s.location.clone()));
        state.log_shard = session.as_ref().and_then(|s| s.shard.clone());
        if let Some((fix, lines, ms, cap)) = read {
            state.view.lines = lines.clone();
            record = Some((cap, fix.clone(), lines, ms));
            if !fix.zones.is_empty() {
                let mut fix = fix;
                let shard = session.as_ref().and_then(|s| s.shard.clone()).unwrap_or_default();
                settle_system(state.shard_systems.entry(shard).or_default(), &mut fix.zones);
                let now = Instant::now();
                let cleaned = state.stable.clean(fix, now);
                state.view.held = cleaned.is_none();
                if let Some(fix) = cleaned {
                    // Velocity against the read about HISTORY ago (or the
                    // oldest there is); a long gap starts over.
                    if state.history.back().is_some_and(|(_, at)| now.duration_since(*at).as_secs_f64() > SPEED_GAP) {
                        state.history.clear();
                    }
                    while state.history.len() > 1 && now.duration_since(state.history[1].1).as_secs_f64() >= HISTORY {
                        state.history.pop_front();
                    }
                    state.vels = match state.history.front() {
                        Some((before, at)) => nav::velocities(before, &fix.zones, now.duration_since(*at).as_secs_f64()),
                        None => Vec::new(),
                    };
                    state.history.push_back((fix.zones.clone(), now));
                    if state.planets.learn(&fix.zones) {
                        learned = Some(state.planets.centres());
                    }
                    if let (Some(sys), Some(name)) = (fix.system(), fix.system_name()) {
                        state.systems.insert(sys.name.clone(), name);
                    }
                    state.last = Some((fix, now));
                }
            }
        }
        refresh(&mut state);
        state.view.clone()
    };
    if let Some((cap, fix, lines, ms)) = record {
        recorder::record(app, &cap, &fix, &lines, ms, view.speed, view.held);
    }
    if let (Some(centres), Some(path)) = (learned, planets_path(app)) {
        log::info!("location: planet centres learned: {centres:?}");
        if let Ok(bytes) = serde_json::to_vec_pretty(&centres) {
            let _ = crate::fs_atomic::write(&path, &bytes);
        }
    }
    publish(app, view);
}

/// Load the saved beacon and start looking, once a second, while the window is open.
pub fn start(app: &AppHandle) {
    {
        let mut state = STATE.lock_or_recover();
        state.beacon = beacon_path(app).and_then(|p| crate::fs_atomic::read_json::<Beacon>(&p));
        let centres = planets_path(app).and_then(|p| crate::fs_atomic::read_json::<std::collections::HashMap<String, [f64; 3]>>(&p));
        state.planets = orient::Planets::load(centres.unwrap_or_default());
    }
    let open = |app: &AppHandle| app.get_webview_window(&format!("overlay-{WINDOW}")).is_some();
    let (a, b) = (app.clone(), app.clone());
    // Presence tells mates when the player is down (telemetry::life), and
    // where (telemetry::info).
    // The log watcher names 5.0's quantum destinations by it (watcher.rs).
    telemetry::start(
        move || open(&a) || crate::prefs::load_client_prefs(&a).share_presence || crate::watcher::running(&a),
        move || telemetry::passphrase(&b).map(|(p, _)| p),
    );
    let app = app.clone();
    std::thread::Builder::new()
        .name("location".into())
        .spawn(move || {
            // global.ini, for the star map's names.
            if let Some(dir) = crate::game_dir::detect_game_log(app.clone()) {
                places::set_game_dir(std::path::Path::new(&dir));
            }
            let mut last = Instant::now();
            let mut shown = Instant::now();
            loop {
                std::thread::sleep(TICK);
                if !open(&app) {
                    continue;
                }
                let near = STATE.lock_or_recover().view.nav.as_ref().is_some_and(|n| n.distance < NEAR);
                if last.elapsed() >= if near { NEAR_PERIOD } else { PERIOD } {
                    last = Instant::now();
                    shown = last;
                    pass(&app);
                } else if shown.elapsed() >= TELEMETRY_EVERY && telemetry::flight().is_some() {
                    shown = Instant::now();
                    let view = {
                        let mut state = STATE.lock_or_recover();
                        refresh(&mut state);
                        state.view.clone()
                    };
                    publish(&app, view);
                }
            }
        })
        .ok();
}

/// Where the player is, while the window reads the screen: the beacon
/// window's short name for it (`ARC L2` in space, `Area18` or a station
/// inside one) and the zone it is in (`OOC_Stanton_3_ArcCorp`,
/// `SolarSystem_…`), which says two players are near enough to share more.
/// None once the last read is older than a minute.
pub fn place() -> Option<(String, String)> {
    let state = STATE.lock_or_recover();
    let (_, at) = state.last.as_ref()?;
    if at.elapsed() > Duration::from_secs(60) {
        return None;
    }
    here(&state).map(|h| (h.area, h.frame))
}

/// The "beacon" hotkey: the window saves one where the player is, with the
/// default name, as its own Set button would.
pub fn set_beacon(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(&format!("overlay-{WINDOW}")).is_none() {
        return Err("the beacon window is not open".into());
    }
    crate::overlay::emit_to_overlay(app, WINDOW, "location-set-request", ());
    Ok(())
}

#[tauri::command]
pub fn location_view() -> View {
    let mut state = STATE.lock_or_recover();
    refresh(&mut state);
    state.view.clone()
}

/// Steer to this beacon, or to none.
#[tauri::command]
pub fn location_track(app: AppHandle, beacon: Option<Beacon>) -> Result<View, String> {
    if let Some(path) = beacon_path(&app) {
        match &beacon {
            Some(b) => {
                let bytes = serde_json::to_vec_pretty(b).map_err(|e| e.to_string())?;
                crate::fs_atomic::write(&path, &bytes).map_err(|e| e.to_string())?;
            }
            None => {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    recorder::note(&app, "beacon-tracked", serde_json::to_value(&beacon).unwrap_or_default());
    let view = {
        let mut state = STATE.lock_or_recover();
        state.beacon = beacon;
        refresh(&mut state);
        state.view.clone()
    };
    publish(&app, view.clone());
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(name: &str) -> Zone {
        Zone { name: name.into(), pos: [0.0; 3] }
    }

    #[test]
    fn a_misread_system_number_takes_the_one_read_most() {
        let mut seen = std::collections::HashMap::new();
        for _ in 0..3 {
            settle_system(&mut seen, &mut [zone("SolarSystem_926699998379")]);
        }
        let mut z = [zone("OOC_Stanton_2c_Yela"), zone("SolarSystem_926599998379")];
        settle_system(&mut seen, &mut z);
        assert_eq!(z[1].name, "SolarSystem_926699998379");
        // Another system on the shard is its own.
        let mut other = [zone("SolarSystem_926420131073")];
        settle_system(&mut seen, &mut other);
        assert_eq!(other[0].name, "SolarSystem_926420131073");
    }

    #[test]
    fn the_screens_location_line_confirms_the_logs() {
        assert!(same_place("Stanton1 Lorv1lle  (iZ : Stahton1 Lorv1lle(", "Stanton1_Lorville"));
        assert!(same_place("RR HdR LEO  (LZ : RR 60R iEO)", "RR_HUR_LEO"));
        assert!(same_place("Stanton4 xew3abbage  (LZ : Stantbn4 Mew3ahbage)", "Stanton4_NewBabbage"));
        assert!(!same_place("Stanton3 4rea10  (LZ : Stanton3 4rea10)", "Stanton4_NewBabbage"));
        assert!(!same_place("RR ARC L1", "RR_HUR_LEO"));
    }
}
