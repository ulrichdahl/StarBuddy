//! Telling the website where the player is, so org mates can see it: whether
//! the game runs, the build, the shard, the place and the ship, as the log
//! watcher reads them (game_session.rs). While the beacon window reads the
//! screen, also the place by the star map's name (`ARC L2`, then the station
//! once inside): no coordinates. With the game's telemetry on, whether the
//! player is down or dead (location/telemetry.rs), for a medic to see, and
//! the place, shard and ship as the game itself names them.
//!
//! A report goes when the session changes and every minute while the game
//! runs; the server counts a player gone quiet for five minutes as not
//! playing. Off until the player switches it on; while off, one report says
//! so (the server then forgets what it had) and nothing more is sent.

use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::Manager;

use crate::game_session::{GameSession, SessionState};
use crate::pairing::load_settings;
use crate::prefs::{load_client_prefs, save_client_prefs};

/// Short, so a mate's down shows within seconds; a report goes only on a change.
const TICK: Duration = Duration::from_secs(3);
const HEARTBEAT: Duration = Duration::from_secs(60);

/// The place's name and its zone (location::place).
type Place = (String, String);

fn report(session: &GameSession, place: Option<&Place>) -> Value {
    // The game's telemetry, when on, knows the shard, the place and the ship
    // exactly; Game.log and the screen are the fallback. The zone stays the
    // screen's: positions are in its frames, and mates compare it.
    let tele = crate::location::telemetry::info();
    let here = tele.as_ref().and_then(|t| t.here().map(str::to_string)).or_else(|| place.map(|p| p.0.clone()));
    json!({
        "share": true,
        "running": session.running,
        "environment": session.environment,
        "branch": session.branch,
        "shard": tele.as_ref().and_then(|t| t.shard.clone()).or_else(|| session.shard.clone()),
        "location_code": session.location_code,
        "location": session.location,
        "ship": tele.as_ref().and_then(|t| t.vehicle.clone()).or_else(|| session.ship.clone()),
        "place": here,
        "zone": place.map(|p| &p.1),
        "life": crate::location::telemetry::life(),
        "character": session.character.as_ref().map(|c| json!({ "geid": c.geid, "name": c.name, "account_id": c.account_id })),
    })
}

async fn post(app: &tauri::AppHandle, body: &Value) -> Result<(), String> {
    let settings = load_settings(app).filter(|s| !s.token.is_empty()).ok_or("not paired")?;
    let resp = crate::http::client()
        .post(format!("{}/api/presence", settings.server_url.trim_end_matches('/')))
        .bearer_auth(&settings.token)
        .header("Accept", "application/json")
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    crate::pairing::note(resp.status());
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub fn start(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last: Option<Value> = None;
        let mut sent_at = Instant::now();
        let mut said_off = false;
        // A place is told once two reads in a row agree: one misread
        // (`4rea10`) must not reach the mates.
        let (mut seen, mut place): (Option<Place>, Option<Place>) = (None, None);
        loop {
            tokio::time::sleep(TICK).await;
            if !load_client_prefs(&app).share_presence {
                if !said_off && post(&app, &json!({ "share": false, "running": false })).await.is_ok() {
                    said_off = true;
                    last = None;
                }
                continue;
            }
            said_off = false;
            let Some(session) = app.try_state::<SessionState>().map(|s| s.current()) else { continue };
            // Nothing known yet: no log read, nothing to tell.
            if session.environment.is_none() && session.location.is_none() {
                continue;
            }
            let now = crate::location::place();
            if now == seen {
                place = now.clone();
            }
            seen = now;
            let body = report(&session, place.as_ref());
            let changed = last.as_ref() != Some(&body);
            if changed || (session.running && sent_at.elapsed() >= HEARTBEAT) {
                match post(&app, &body).await {
                    Ok(()) => {
                        last = Some(body);
                        sent_at = Instant::now();
                    }
                    Err(e) => log::debug!("presence not sent: {e}"),
                }
            }
        }
    });
}

#[tauri::command]
pub fn presence_sharing_get(app: tauri::AppHandle) -> bool {
    load_client_prefs(&app).share_presence
}

#[tauri::command]
pub fn presence_sharing_set(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    let mut prefs = load_client_prefs(&app);
    prefs.share_presence = enabled;
    save_client_prefs(&app, &prefs)
}
