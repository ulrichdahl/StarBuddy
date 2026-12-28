use serde::Serialize;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

use crate::game_dir::{load_localization, LogEvent, LogParser};
use crate::game_session::{self, SessionState};
use crate::prefs::{load_client_prefs, save_client_prefs};
use crate::lock::LockExt;
use crate::combat::{Combat, Kill};
use crate::outbox;
use crate::pairing::{load_settings, post_events};

// ── Live log watcher ────────────────────────────────────────────────────────
// Polls Game.log every 2 s from the end of the file, parses new lines,
// streams events to the UI ("watcher-event") and auto-syncs them to the
// server when paired ("watcher-sync" carries the result). Rotation (the
// game recreates the log on restart) is detected by the file shrinking.

#[derive(Default)]
pub struct WatcherState(Mutex<Option<Arc<AtomicBool>>>);

#[derive(Serialize, Clone)]
struct WatcherStatus {
    running: bool,
    log_path: String,
}

#[tauri::command]
pub fn watcher_status(state: tauri::State<WatcherState>) -> bool {
    state.0.lock_or_recover().as_ref().is_some_and(|f| !f.load(Ordering::Relaxed))
}

#[tauri::command]
pub fn stop_watcher(app: tauri::AppHandle, state: tauri::State<WatcherState>) {
    if let Some(flag) = state.0.lock_or_recover().take() {
        flag.store(true, Ordering::Relaxed);
    }
    // Switched off by the player: it stays off at the next start too.
    set_off(&app, true);
}

#[tauri::command]
pub fn start_watcher(app: tauri::AppHandle, live_dir: String) -> Result<(), String> {
    start(&app, &live_dir)?;
    set_off(&app, false);
    Ok(())
}

fn set_off(app: &tauri::AppHandle, off: bool) {
    let mut prefs = load_client_prefs(app);
    if prefs.log_watch_off != off {
        prefs.log_watch_off = off;
        if let Err(e) = save_client_prefs(app, &prefs) {
            log::warn!("could not keep the log watcher's switch: {e}");
        }
    }
}

/// Whether the watcher is following a log now.
pub(crate) fn running(app: &tauri::AppHandle) -> bool {
    app.try_state::<WatcherState>()
        .is_some_and(|s| s.0.lock_or_recover().as_ref().is_some_and(|f| !f.load(Ordering::Relaxed)))
}

/// Follow Game.log from the start, unless the player switched that off: a
/// found game folder is watched without being asked.
pub fn start_at_launch(app: &tauri::AppHandle) {
    if load_client_prefs(app).log_watch_off {
        log::info!("log watcher left off, as the player switched it");
        return;
    }
    let Some(dir) = crate::game_dir::detect_game_log(app.clone()) else { return };
    match start(app, &dir) {
        Ok(()) => log::info!("watching {dir}/Game.log"),
        Err(e) => log::info!("log watcher not started: {e}"),
    }
}

/// Follow `live_dir`'s Game.log, in place of whatever was followed before.
pub(crate) fn start(app: &tauri::AppHandle, live_dir: &str) -> Result<(), String> {
    let app = app.clone();
    let log_path = PathBuf::from(live_dir).join("Game.log");
    if !log_path.is_file() {
        return Err(format!("No Game.log in {live_dir} — is the game installed there?"));
    }

    let stop = Arc::new(AtomicBool::new(false));
    {
        let state = app.state::<WatcherState>();
        let mut guard = state.0.lock_or_recover();
        if let Some(flag) = guard.replace(stop.clone()) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    // What the log has said so far: the build, where the player was. Read
    // once, whole; from here on only what is added.
    let live = PathBuf::from(live_dir);
    let localization = load_localization(Path::new(live_dir));
    let bytes = fs::read(&log_path).unwrap_or_default();
    let start_offset = bytes.len() as u64;
    let text = String::from_utf8_lossy(&bytes);
    if let Some(sessions) = app.try_state::<SessionState>() {
        game_session::emit(&app, &sessions.reset(&live, &text));
    }
    // What came before is the backlog scan's to send; read here only so the
    // parser knows who is logged in and where their ship was routed.
    let mut parser = LogParser::default();
    // Kills already in the log were told when they happened; read for the
    // names the log gave so far.
    let mut combat = Combat::default();
    crate::helmet::reset();
    for line in text.lines() {
        // A mission finished before the client was opened still starts its
        // cooldown (cooldowns.rs); nothing else from here is told again.
        if let Some(e) = parser.feed(line, &localization, "Game.log") {
            crate::cooldowns::record(&app, &e);
        }
        crate::helmet::feed(line, parser.character().map(|c| c.name.as_str()));
        combat.feed(line, None);
    }
    drop(text);
    drop(bytes);

    tauri::async_runtime::spawn(async move {
        let mut offset = start_offset;
        let mut carry = String::new();
        // Events the server did not take wait in the outbox; these say when
        // to try it again.
        let mut retry_at: Option<std::time::Instant> = None;
        let mut retry_delay: Option<std::time::Duration> = None;
        let mut arrivals: Vec<Arrival> = Vec::new();

        let _ = app.emit("watcher-status", WatcherStatus {
            running: true,
            log_path: log_path.to_string_lossy().into_owned(),
        });

        while !stop.load(Ordering::Relaxed) {
            tokio_sleep().await;

            let waiting = app.try_state::<outbox::OutboxState>().is_some_and(|s| s.pending() > 0);
            if waiting && retry_at.is_none_or(|at| std::time::Instant::now() >= at) {
                if let Some(settings) = outbox::paired(&app) {
                    match outbox::send(&app, &settings).await {
                        outbox::Sent::Failed => {
                            let delay = outbox::next_delay(retry_delay);
                            retry_delay = Some(delay);
                            retry_at = Some(std::time::Instant::now() + delay);
                        }
                        outbox::Sent::Done => {
                            retry_delay = None;
                            retry_at = None;
                        }
                        outbox::Sent::Nothing => {}
                    }
                }
            }

            // Arrivals named since the last pass go with the next lines, or alone.
            let mut named = named_arrivals(&mut arrivals);

            let Ok(meta) = fs::metadata(&log_path) else { continue };
            let size = meta.len();
            if size < offset {
                // Log rotated: the game restarted; read the new file fully.
                offset = 0;
                carry.clear();
                if let Some(sessions) = app.try_state::<SessionState>() {
                    game_session::emit(&app, &sessions.reset(&live, ""));
                }
                parser = LogParser::default();
                combat = Combat::default();
                crate::helmet::reset();
            }
            let mut buf = Vec::new();
            if size > offset {
                if let Ok(mut f) = fs::File::open(&log_path) {
                    if f.seek(SeekFrom::Start(offset)).is_ok() && f.read_to_end(&mut buf).is_ok() {
                        offset = size;
                    } else {
                        buf.clear();
                    }
                }
            }
            if buf.is_empty() && named.is_empty() {
                continue;
            }

            let chunk = format!("{carry}{}", String::from_utf8_lossy(&buf));
            let (complete, rest) = match chunk.rfind('\n') {
                Some(i) => chunk.split_at(i + 1),
                None => ("", chunk.as_str()),
            };
            carry = rest.to_string();

            if let Some(sessions) = app.try_state::<SessionState>() {
                if let Some(changed) = sessions.feed(complete.lines()) {
                    game_session::emit(&app, &changed);
                }
            }

            let mut events: Vec<LogEvent> = Vec::new();
            let mut kills: Vec<Kill> = Vec::new();
            let mut found: Vec<LogEvent> = Vec::new();
            for line in complete.lines() {
                found.extend(parser.feed(line, &localization, "Game.log"));
                crate::helmet::feed(line, parser.character().map(|c| c.name.as_str()));
                kills.extend(combat.feed(line, parser.character().map(|c| c.geid.as_str())));
            }
            for kill in kills {
                tell_kill(&app, kill);
            }
            for e in found {
                if crate::game_dir::bare_destination(&e) {
                    arrivals.push(Arrival { event: e, at: std::time::Instant::now(), before: place_now() });
                } else {
                    events.push(e);
                }
            }
            events.append(&mut named);
            if events.is_empty() {
                continue;
            }

            for ev in &events {
                let _ = app.emit("watcher-event", ev);
                crate::cooldowns::record(&app, ev);
            }
            if let Some(settings) = load_settings(&app) {
                match post_events(&settings, &events).await {
                    Ok(summary) => {
                        outbox::emit_synced(&app, &summary);
                        // The server is back: what waits goes on the next pass.
                        retry_delay = None;
                        retry_at = None;
                    }
                    Err(e) => {
                        let _ = app.emit("watcher-sync-error", &e.message);
                        match outbox::disposition(e.status) {
                            outbox::Disposition::Retry => {
                                if let Some(state) = app.try_state::<outbox::OutboxState>() {
                                    state.keep(&events);
                                }
                                if retry_at.is_none() {
                                    let delay = outbox::next_delay(None);
                                    retry_delay = Some(delay);
                                    retry_at = Some(std::time::Instant::now() + delay);
                                }
                            }
                            outbox::Disposition::Drop => {
                                log::warn!("the server refused {} new event(s), dropping them: {}", events.len(), e.message);
                            }
                        }
                    }
                }
            }
        }

        let _ = app.emit("watcher-status", WatcherStatus {
            running: false,
            log_path: log_path.to_string_lossy().into_owned(),
        });
    });

    Ok(())
}

/// A 5.0 quantum arrival waiting for the game's telemetry to say where it
/// is: the place it showed at arrival (still the departure's, for a moment).
struct Arrival {
    event: LogEvent,
    at: std::time::Instant,
    before: Option<String>,
}

/// How long the place may take to change after an arrival, and how long an
/// arrival waits at most before it is named by what telemetry says, or sent
/// by its number when telemetry says nothing.
const ARRIVAL_SETTLE: std::time::Duration = std::time::Duration::from_secs(4);
const ARRIVAL_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

fn place_now() -> Option<String> {
    crate::location::telemetry::info().and_then(|i| i.place_code())
}

/// The arrivals whose place is known now, named by it, and those that waited
/// long enough without, by their number; the rest stay.
fn named_arrivals(waiting: &mut Vec<Arrival>) -> Vec<LogEvent> {
    let now = place_now();
    let mut ready = Vec::new();
    waiting.retain_mut(|a| {
        let age = a.at.elapsed();
        if age < ARRIVAL_SETTLE {
            return true;
        }
        let moved = now.is_some() && now != a.before;
        if !moved && age < ARRIVAL_WAIT {
            return true;
        }
        let mut e = a.event.clone();
        match &now {
            Some(place) => {
                log::info!("quantum arrival {} named {place} by the game's telemetry", e.detail);
                e.detail = place.clone();
            }
            None => log::info!("quantum arrival {} sent by its number: no telemetry to name it", e.detail),
        }
        ready.push(e);
        false
    });
    ready
}

async fn tokio_sleep() {
    tauri::async_runtime::spawn_blocking(|| std::thread::sleep(std::time::Duration::from_secs(2)))
        .await
        .ok();
}

/// A kill the log told of: on Home's list and in the status window, never
/// to the server.
fn tell_kill(app: &tauri::AppHandle, kill: Kill) {
    use std::collections::BTreeMap;
    let ship = |class: &str| app.try_state::<SessionState>().map(|s| s.ship_class_name(class)).unwrap_or_else(|| class.to_string());
    let mut args = BTreeMap::new();
    let mine = !matches!(kill, Kill::Seen { .. });
    if !mine && !load_client_prefs(app).show_others_fights {
        return;
    }
    let (kind, notice_kind, code, at, raw, detail) = match kill {
        Kill::Made { at, class, npc, owner, disabled, raw } => {
            let ship = ship(&class);
            let who = owner.clone().unwrap_or_default();
            args.insert("ship".to_string(), ship.clone());
            args.insert("who".to_string(), who.clone());
            let code = match (npc, owner.is_some(), disabled) {
                (true, _, false) => "killNpc",
                (true, _, true) => "disabledNpc",
                (false, true, false) => "kill",
                (false, true, true) => "disabled",
                (false, false, false) => "killPlayer",
                (false, false, true) => "disabledPlayer",
            };
            let detail = if who.is_empty() { ship } else { format!("{ship} — {who}") };
            ("kill", "kill", code, at, raw, detail)
        }
        Kill::Suffered { at, class, by, disabled, raw } => {
            let ship = ship(&class);
            let who = by.clone().unwrap_or_default();
            args.insert("ship".to_string(), ship.clone());
            args.insert("who".to_string(), who.clone());
            let code = match (by.is_some(), disabled) {
                (true, false) => "killed",
                (true, true) => "killedDisabled",
                (false, false) => "killedNpc",
                (false, true) => "killedNpcDisabled",
            };
            let detail = if who.is_empty() { ship } else { format!("{who} — {ship}") };
            ("killed", "kill", code, at, raw, detail)
        }
        Kill::Seen { at, class, by, npc, owner, disabled, raw } => {
            let ship = ship(&class);
            let killer = by.clone().unwrap_or_default();
            let victim = owner.clone().unwrap_or_default();
            args.insert("ship".to_string(), ship.clone());
            args.insert("who".to_string(), killer.clone());
            args.insert("owner".to_string(), victim.clone());
            let code: &'static str = match (by.is_some(), npc, owner.is_some(), disabled) {
                (true, true, _, false) => "seenNpc",
                (true, true, _, true) => "seenNpcDisabled",
                (true, false, true, false) => "seen",
                (true, false, true, true) => "seenDisabled",
                (true, false, false, false) => "seenPlayer",
                (true, false, false, true) => "seenPlayerDisabled",
                (false, _, true, false) => "seenByNpc",
                (false, _, true, true) => "seenByNpcDisabled",
                (false, _, false, false) => "seenPlayerByNpc",
                (false, _, false, true) => "seenPlayerByNpcDisabled",
            };
            let detail = [killer.as_str(), ship.as_str(), victim.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" — ");
            ("fight", "kill", code, at, raw, detail)
        }
    };
    log::info!("{kind}: {detail}");
    let ev = LogEvent {
        kind: kind.to_string(),
        timestamp: at,
        detail,
        file: "Game.log".to_string(),
        raw: Some(raw),
        ..Default::default()
    };
    let _ = app.emit("watcher-event", &ev);
    crate::notice::show_kill(app, notice_kind, code, args, mine);
}

/// Whether other players' fights nearby are shown too (off by default).
#[tauri::command]
pub fn fights_others_get(app: tauri::AppHandle) -> bool {
    load_client_prefs(&app).show_others_fights
}

#[tauri::command]
pub fn fights_others_set(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    let mut prefs = load_client_prefs(&app);
    prefs.show_others_fights = enabled;
    save_client_prefs(&app, &prefs)
}
