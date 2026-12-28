//! The game's own telemetry stream,
//! `sc.game.telemetry.v1.GameTelemetryService/TelemetryStream`.
//!
//! Star Citizen serves it on 127.0.0.1:2942 once the player turns on Game
//! Telemetry (Options › Comms, FOIP, VR & Head Tracking, or
//! `server.game.telemetry.enabled = 1` in user.cfg; 4.10 used
//! `grpc.client.server.enabled`). From 5.0 every call carries the player's
//! passphrase, `authorization: Bearer <passphrase>`: taken from Settings when
//! the player typed one, else from the game's own profile, where the game
//! saves the one it made (passphrase()).
//!
//! It never gives coordinates. What StarBuddy takes from it:
//! - the ship's compass heading, only inside a planet's atmosphere: 0..360,
//!   the HUD compass's number, and the game's own speed (flight());
//! - whether the player is down (life()), for the org mates' list
//!   (presence.rs). Tested 2026-11-30 on LIVE 4.10: shot down, health falls
//!   to 0 with no DOWNED event; a medgun's revive only lifts health again;
//!   bleeding out sends ACTOR_DEAD; a respawn lifts health to full;
//! - whether the player is out in EVA, and whether the air around them is
//!   breathable (actor()), for the helmet alarm (helmet.rs);
//! - from 5.0 the place by its star map name and the shard (info()), better
//!   than the screen's location line and Game.log's join line, which stay
//!   for when the telemetry is off.
//!
//! Spoken directly over HTTP/2 with a dozen lines of protobuf reading, rather
//! than a gRPC stack: one stream, a few fields. The schema is the SDK's
//! (github.com/cig-oss/starcitizen-sdk, sc-5.0.4); it may change each patch.

use crate::lock::LockExt;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const ADDR: &str = "127.0.0.1:2942";
const PATH: &str = "/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream";
/// A reading older than this is not the ship's any more.
const FRESH: Duration = Duration::from_secs(2);
/// The place and shard change seldom; a downed player's frames come seconds apart.
const INFO_FRESH: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_secs(5);
/// After a refused passphrase, unless the passphrase changes: the game
/// answers a burst of wrong ones with RESOURCE_EXHAUSTED.
const REFUSED_RETRY: Duration = Duration::from_secs(30);

/// How the ship flies, from one frame.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Flight {
    /// Metres a second.
    pub speed: f64,
    /// Compass degrees, only in an atmosphere.
    pub heading: Option<f64>,
    /// In quantum travel: the speed is then frozen at the jump's start.
    pub quantum: bool,
}

static LATEST: LazyLock<Mutex<Option<(Flight, Instant)>>> = LazyLock::new(Mutex::default);

/// Where the player's body is, from one frame: for the helmet alarm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Actor {
    /// Floating outside, in EVA.
    pub eva: bool,
    /// Whether the air around them can be breathed; None when the frame did
    /// not say (no environment part at all).
    pub breathable: Option<bool>,
}

static ACTOR: LazyLock<Mutex<Option<(Actor, Instant)>>> = LazyLock::new(Mutex::default);

/// Whether the player is up, down (waiting for a medic) or dead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Life {
    Alive,
    Downed,
    Dead,
}

static LIFE: Mutex<Option<Life>> = Mutex::new(None);

/// A named place: the record's stable id and the name the player sees.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// Where the player is and on which shard, as the game says (5.0 on).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Info {
    /// `menu`, `loading` or `in-game`.
    pub game: Option<&'static str>,
    /// `pub_euw1b_13459838_180`: the same id as Game.log's join line. Only
    /// with Game Telemetry Debug Info on.
    pub shard: Option<String>,
    pub shard_name: Option<String>,
    /// Outermost first: system, planet, moon, then the local place
    /// (`ARC-L2 Lively Pathway Station`). Cut at the first place hidden from
    /// the star map.
    pub place: Vec<Named>,
    pub jurisdiction: Option<String>,
    pub armistice: bool,
    /// The vehicle the player controls, by its game name.
    pub vehicle: Option<String>,
    pub player: Option<String>,
}

impl Info {
    /// The innermost place's name, when it says more than the system and
    /// its star: out in space the game may cut the list there, where the
    /// screen's `ARC L2` says more than `Stanton`.
    pub fn here(&self) -> Option<&str> {
        let p = self.place.last()?;
        let vague = p.id.ends_with("SolarSystem") || p.id.ends_with("Star") || self.place.len() <= 2;
        (!vague).then_some(p.name.as_str())
    }
}

impl Info {
    /// The place as a stable key, `<system id>/<place id>`
    /// (`PyroSolarSystem/RR_P2_L4`): ids, not names, so it is the same in
    /// every language, and the system leads so the website knows the system.
    /// None while the place says no more than the system and its star.
    pub fn place_code(&self) -> Option<String> {
        self.here()?;
        Some(format!("{}/{}", self.place.first()?.id, self.place.last()?.id))
    }
}

static INFO: LazyLock<Mutex<Option<(Info, Instant)>>> = LazyLock::new(Mutex::default);

/// How the link to the game stands, for Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Link {
    /// Nothing wants it: the beacon window is closed and presence is off.
    Idle,
    /// Nothing answers on the port: the game is not running, or its telemetry is off.
    NoGame,
    /// No passphrase in Settings and none in the game's profile.
    NoPassphrase,
    /// The game refused the passphrase.
    Refused,
    /// The game has no passphrase yet (UNAVAILABLE).
    NotReady,
    /// Frames are coming.
    Connected,
    /// Anything else; the details are in the log.
    Failed,
}

static LINK: Mutex<Link> = Mutex::new(Link::Idle);

/// Where the passphrase came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Settings,
    Game,
}

pub fn link() -> Link {
    *LINK.lock_or_recover()
}

fn set_link(next: Link) {
    let mut link = LINK.lock_or_recover();
    if *link != next {
        log::info!("telemetry: {next:?}");
        *link = next;
    }
}

/// The player's life while the stream runs; None with the telemetry off or
/// the game not running. Kept between frames: a downed player's frames come
/// seconds apart.
pub fn life() -> Option<Life> {
    *LIFE.lock_or_recover()
}

/// The ship's flight, when the game sent it in the last moments. None on
/// foot, with the telemetry off, or the game not running.
pub fn flight() -> Option<Flight> {
    LATEST.lock_or_recover().filter(|(_, at)| at.elapsed() < FRESH).map(|(f, _)| f)
}

/// The player's body, when the game sent it in the last moments. None with
/// the telemetry off or the game not running.
pub fn actor() -> Option<Actor> {
    ACTOR.lock_or_recover().filter(|(_, at)| at.elapsed() < FRESH).map(|(a, _)| a)
}

/// The place and shard, while the stream runs. None with the telemetry off,
/// on 4.10, or the game not running.
pub fn info() -> Option<Info> {
    INFO.lock_or_recover().as_ref().filter(|(_, at)| at.elapsed() < INFO_FRESH).map(|(i, _)| i.clone())
}

/// The passphrase the game saved in the player's profile
/// (`user/client/0/Profiles/default/attributes.xml`, any casing), when the
/// game made one or the player set it in the game's options.
pub fn game_passphrase(game_dir: &Path) -> Option<String> {
    static ATTR: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"<Attr\s+name="GameTelemetryPassphrase"\s+value="([^"]*)""#).unwrap());
    let file = ["user", "client", "0", "Profiles", "default", "attributes.xml"].iter().try_fold(game_dir.to_path_buf(), |dir, name| {
        std::fs::read_dir(&dir).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name)).map(|e| e.path())
    })?;
    let text = std::fs::read_to_string(file).ok()?;
    let raw = ATTR.captures(&text)?.get(1)?.as_str();
    let value = raw.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
    let value = value.trim().to_string();
    (!value.is_empty()).then_some(value)
}

/// The passphrase to send: the player's own from Settings, else the game's.
pub fn passphrase(app: &tauri::AppHandle) -> Option<(String, Source)> {
    let typed = crate::prefs::load_client_prefs(app).telemetry_passphrase.filter(|p| !p.trim().is_empty());
    if let Some(p) = typed {
        return Some((p.trim().to_string(), Source::Settings));
    }
    let dir = crate::game_dir::detect_game_log(app.clone())?;
    game_passphrase(Path::new(&dir)).map(|p| (p, Source::Game))
}

/// Listen while `open()` says someone wants it (the beacon window is open, or
/// presence is shared), reconnecting while the game is not serving.
pub fn start(open: impl Fn() -> bool + Send + 'static, key: impl Fn() -> Option<String> + Send + 'static) {
    std::thread::Builder::new()
        .name("telemetry".into())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            let mut said = String::new();
            // The passphrase refused last, and when.
            let mut refused: Option<(String, Instant)> = None;
            loop {
                if !open() {
                    set_link(Link::Idle);
                } else {
                    let pass = key();
                    let wait = refused.as_ref().is_some_and(|(p, at)| *p == pass.clone().unwrap_or_default() && at.elapsed() < REFUSED_RETRY);
                    if !wait {
                        // 4.10 needs none; a 5.0 game answers UNAUTHENTICATED.
                        let result = rt.block_on(listen(&open, pass.as_deref()));
                        let next = match &result {
                            Ok(()) => Link::Idle,
                            Err((link, _)) => *link,
                        };
                        refused = (next == Link::Refused).then(|| (pass.clone().unwrap_or_default(), Instant::now()));
                        set_link(if next == Link::Refused && pass.is_none() { Link::NoPassphrase } else { next });
                        if let Err((_, e)) = result {
                            if e != said {
                                log::info!("telemetry: {e}");
                                said = e;
                            }
                        }
                        *LATEST.lock_or_recover() = None;
                        *LIFE.lock_or_recover() = None;
                        *INFO.lock_or_recover() = None;
                    }
                }
                std::thread::sleep(RETRY);
            }
        })
        .ok();
}

/// What a gRPC status means for the link.
fn status_link(code: &str) -> Link {
    match code {
        "0" => Link::Idle,
        "16" | "8" => Link::Refused,
        "14" => Link::NotReady,
        _ => Link::Failed,
    }
}

fn grpc_status(headers: &http::HeaderMap) -> Option<(String, String)> {
    let code = headers.get("grpc-status")?.to_str().ok()?.to_string();
    let message = headers.get("grpc-message").and_then(|m| m.to_str().ok()).unwrap_or("").to_string();
    Some((code, message))
}

async fn listen(open: &impl Fn() -> bool, pass: Option<&str>) -> Result<(), (Link, String)> {
    let failed = |e: String| (Link::Failed, e);
    let tcp = tokio::net::TcpStream::connect(ADDR).await.map_err(|e| (Link::NoGame, format!("{ADDR}: {e} (the game's telemetry is off, or the game is not running)")))?;
    let (client, conn) = h2::client::handshake(tcp).await.map_err(|e| failed(e.to_string()))?;
    tokio::spawn(conn);
    let mut client = client.ready().await.map_err(|e| failed(e.to_string()))?;
    let mut req = http::Request::builder()
        .method("POST")
        .uri(format!("http://{ADDR}{PATH}"))
        .header("content-type", "application/grpc")
        .header("te", "trailers");
    if let Some(p) = pass {
        req = req.header("authorization", format!("Bearer {p}"));
    }
    let req = req.body(()).map_err(|e| failed(e.to_string()))?;
    let (resp, mut send) = client.send_request(req, false).map_err(|e| failed(e.to_string()))?;
    // An empty TelemetryStreamRequest: not compressed, 0 bytes long.
    send.send_data(bytes::Bytes::from_static(&[0, 0, 0, 0, 0]), true).map_err(|e| failed(e.to_string()))?;
    let resp = resp.await.map_err(|e| failed(e.to_string()))?;
    if resp.status() != 200 {
        return Err(failed(format!("the game answered {}", resp.status())));
    }
    // A refusal comes as headers only, with no frames.
    if let Some((code, message)) = grpc_status(resp.headers()) {
        if code != "0" {
            return Err((status_link(&code), format!("the game refused the stream: status {code} {message}")));
        }
    }
    let mut body = resp.into_body();
    let mut buf: Vec<u8> = Vec::new();
    let mut asked = Instant::now();
    let mut info = Info::default();
    let mut connected = false;
    while let Some(chunk) = body.data().await {
        let chunk = chunk.map_err(|e| failed(e.to_string()))?;
        let _ = body.flow_control().release_capacity(chunk.len());
        if !connected {
            connected = true;
            set_link(Link::Connected);
        }
        buf.extend_from_slice(&chunk);
        // gRPC messages: a compressed flag, a 4-byte big-endian length, the bytes.
        while buf.len() >= 5 {
            let n = u32::from_be_bytes([buf[1], buf[2], buf[3], buf[4]]) as usize;
            if buf.len() < 5 + n {
                break;
            }
            // Frames without a vehicle (on foot) leave the last one to go stale.
            let msg = &buf[5..5 + n];
            if let Some(f) = frame_flight(msg) {
                *LATEST.lock_or_recover() = Some((f, Instant::now()));
            }
            if let Some(a) = frame_actor(msg) {
                *ACTOR.lock_or_recover() = Some((a, Instant::now()));
            }
            {
                let mut life = LIFE.lock_or_recover();
                let next = frame_life(msg, *life);
                if next != *life {
                    log::info!("telemetry: player {next:?}");
                    *life = next;
                }
            }
            if frame_info(msg, &mut info) {
                let mut kept = INFO.lock_or_recover();
                if kept.as_ref().map(|(i, _)| i.here() != info.here() || i.shard != info.shard).unwrap_or(true) {
                    log::info!("telemetry: at {:?} on {:?}", info.here(), info.shard);
                }
                *kept = Some((info.clone(), Instant::now()));
            }
            buf.drain(..5 + n);
        }
        // open() may read the settings file: once a second is plenty.
        if asked.elapsed() >= Duration::from_secs(1) {
            asked = Instant::now();
            if !open() {
                return Ok(());
            }
        }
    }
    // The stream's end says why: a passphrase regenerated in the game ends it
    // with UNAUTHENTICATED.
    if let Ok(Some(trailers)) = body.trailers().await {
        if let Some((code, message)) = grpc_status(&trailers) {
            if code != "0" {
                return Err((status_link(&code), format!("the game ended the stream: status {code} {message}")));
            }
        }
    }
    Ok(())
}

/// Read the place, shard and vehicle from one frame into `info`; whether the
/// frame was a 5.0 one (it has the game part, 9). A frame keeps what it does
/// not mention: the place, unknown for a moment, stays the last one known.
///
/// game (9) › state (1), debug (5) › shard_id (10), shard_name (11);
/// actor (6) › state (2) › player_name (9), location (6) › hierarchy (1)
/// [id (1), display_name (2)], jurisdiction (2), armistice_zone (3);
/// vehicle (3) › state (2) › name (1).
pub fn frame_info(msg: &[u8], info: &mut Info) -> bool {
    let Some(game) = bytes_field(msg, 9) else { return false };
    info.game = match varint_field(game, 1) {
        Some(1) => Some("menu"),
        Some(2) => Some("loading"),
        Some(3) => Some("in-game"),
        _ => None,
    };
    if info.game != Some("in-game") {
        info.place.clear();
        info.jurisdiction = None;
        info.armistice = false;
        info.vehicle = None;
    }
    if let Some(debug) = bytes_field(game, 5) {
        // In the menu the game names a `local_shard`: no shard to meet anyone on.
        info.shard = string_field(debug, 10).filter(|s| !s.starts_with("local"));
        info.shard_name = string_field(debug, 11);
    }
    if let Some(state) = bytes_field(msg, 6).and_then(|a| bytes_field(a, 2)) {
        if let Some(name) = string_field(state, 9) {
            info.player = Some(name);
        }
        if let Some(loc) = bytes_field(state, 6) {
            let place: Vec<Named> = fields(loc).filter(|(f, w, _)| *f == 1 && *w == 2).filter_map(|(_, _, n)| named(n)).collect();
            if !place.is_empty() {
                info.place = place;
                info.jurisdiction = bytes_field(loc, 2).and_then(named).map(|n| n.name);
                info.armistice = varint_field(loc, 3) == Some(1);
            }
        }
    }
    info.vehicle = bytes_field(msg, 3).and_then(|v| bytes_field(v, 2)).and_then(|s| string_field(s, 1));
    true
}

fn named(b: &[u8]) -> Option<Named> {
    let id = string_field(b, 1).unwrap_or_default();
    let name = string_field(b, 2).unwrap_or_else(|| id.clone());
    (!name.is_empty()).then_some(Named { id, name })
}

fn string_field(b: &[u8], n: u32) -> Option<String> {
    bytes_field(b, n).map(|v| String::from_utf8_lossy(v).trim().to_string()).filter(|s| !s.is_empty())
}

fn varint_field(b: &[u8], n: u32) -> Option<u64> {
    fields(b).filter(|(f, w, _)| *f == n && *w == 0).last().and_then(|(_, _, v)| varint(v, &mut 0))
}

#[tauri::command]
pub fn telemetry_status(app: tauri::AppHandle) -> serde_json::Value {
    let pass = passphrase(&app);
    let info = info();
    serde_json::json!({
        "link": link(),
        "source": pass.as_ref().map(|(_, s)| *s),
        "typed": crate::prefs::load_client_prefs(&app).telemetry_passphrase.is_some_and(|p| !p.trim().is_empty()),
        "place": info.as_ref().and_then(|i| i.here().map(str::to_string)),
        "shard": info.as_ref().and_then(|i| i.shard.clone()),
        "game": info.as_ref().and_then(|i| i.game),
    })
}

/// The passphrase from the game's options; empty to go back to the one in
/// the game's profile. Never sent anywhere but to the game on this computer.
#[tauri::command]
pub fn telemetry_passphrase_set(app: tauri::AppHandle, passphrase: String) -> Result<serde_json::Value, String> {
    let mut prefs = crate::prefs::load_client_prefs(&app);
    let p = passphrase.trim();
    if p.len() > 128 || p.chars().any(|c| !c.is_ascii_graphic() && c != ' ') {
        return Err("A passphrase is up to 128 printable ASCII characters.".into());
    }
    prefs.telemetry_passphrase = (!p.is_empty()).then(|| p.to_string());
    crate::prefs::save_client_prefs(&app, &prefs)?;
    Ok(telemetry_status(app))
}

/// The flight in one TelemetryStreamResponse: vehicle (3) › state (2) ›
/// flight (8) › instruments (3), with speed (1), atmospheric_density (9) and
/// heading (10). Proto3 leaves a 0 out: a missing speed is standing still.
/// A missing heading is no heading, not due north: high above a planet (80 km
/// up) the density is still above 0 but the game sends none, and
/// reading that as 0° pinned the turn to the bearing. A float exactly 0.0 is
/// too rare to matter; the turn then comes from travel for that frame.
pub fn frame_flight(msg: &[u8]) -> Option<Flight> {
    let flight = [3, 2, 8].iter().try_fold(msg, |m, &n| bytes_field(m, n))?;
    let ins = bytes_field(flight, 3).unwrap_or(&[]);
    let speed = f32_field(ins, 1).filter(|v| v.is_finite()).unwrap_or(0.0) as f64;
    let heading = f32_field(ins, 10).filter(|h| h.is_finite()).map(|h| h as f64);
    // vehicle (3) › state (2) › quantum_travel (13) › state (1): 4 is TRAVELING.
    let quantum = [3, 2, 13].iter().try_fold(msg, |m, &n| bytes_field(m, n)).and_then(|q| varint_field(q, 1)) == Some(4);
    Some(Flight { speed, heading, quantum })
}

/// The player's body in one frame: actor (6) › state (2) › locomotion (1),
/// 2 being EVA; actor (6) › environment (3) › breathable_atmosphere (3).
/// Proto3 leaves false out, so an environment part without the field is
/// unbreathable air; no environment part says nothing. Seen on LIVE 5.0
/// (2026-12-28): seated in a ship at a station, the environment is
/// `external_temperature` 21 and `breathable_atmosphere` true.
pub fn frame_actor(msg: &[u8]) -> Option<Actor> {
    let actor = bytes_field(msg, 6)?;
    let eva = bytes_field(actor, 2).and_then(|s| varint_field(s, 1)) == Some(2);
    let breathable = bytes_field(actor, 3).map(|env| varint_field(env, 3) == Some(1));
    Some(Actor { eva, breathable })
}

/// The player's life after one frame, from `prev`: actor (6) › vitals (1) ›
/// health (1) › current (1), and events (5) › events (1) › type (1). A health
/// gauge without a current is 0 (proto3 leaves zeros out): down, or still
/// dead after ACTOR_DEAD (2). ACTOR_DOWNED (6) is in the schema but LIVE
/// 4.10 does not send it; taken when it comes. Spawns (1, 5) are alive.
pub fn frame_life(msg: &[u8], prev: Option<Life>) -> Option<Life> {
    let mut life = prev;
    let health = [6, 1, 1].iter().try_fold(msg, |m, &n| bytes_field(m, n));
    if let Some(gauge) = health {
        let current = f32_field(gauge, 1).filter(|v| v.is_finite()).unwrap_or(0.0);
        life = Some(if current > 0.0 {
            Life::Alive
        } else if prev == Some(Life::Dead) {
            Life::Dead
        } else {
            Life::Downed
        });
    }
    for event in bytes_field(msg, 5).into_iter().flat_map(|e| fields(e).filter(|(f, w, _)| *f == 1 && *w == 2)) {
        let kind = fields(event.2).find(|(f, w, _)| *f == 1 && *w == 0).and_then(|(_, _, v)| varint(v, &mut 0));
        match kind {
            Some(2) => life = Some(Life::Dead),
            Some(6) => life = Some(Life::Downed),
            Some(1 | 5) => life = Some(Life::Alive),
            _ => {}
        }
    }
    life
}

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut r = 0u64;
    for s in (0..64).step_by(7) {
        let x = *b.get(*i)?;
        *i += 1;
        r |= ((x & 0x7f) as u64) << s;
        if x < 0x80 {
            return Some(r);
        }
    }
    None
}

/// Every field of a message: (number, wire type, the bytes after the key).
fn fields(b: &[u8]) -> impl Iterator<Item = (u32, u8, &[u8])> {
    let mut i = 0;
    std::iter::from_fn(move || {
        if i >= b.len() {
            return None;
        }
        let key = varint(b, &mut i)?;
        let (n, w) = ((key >> 3) as u32, (key & 7) as u8);
        let start = i;
        match w {
            0 => {
                varint(b, &mut i)?;
            }
            1 => i += 8,
            2 => {
                let l = varint(b, &mut i)? as usize;
                let s = i;
                i = s.checked_add(l)?;
                return (i <= b.len()).then(|| (n, w, &b[s..i]));
            }
            5 => i += 4,
            _ => return None,
        }
        (i <= b.len()).then(|| (n, w, &b[start..i]))
    })
}

fn bytes_field(b: &[u8], n: u32) -> Option<&[u8]> {
    fields(b).filter(|(f, w, _)| *f == n && *w == 2).last().map(|(_, _, v)| v)
}

fn f32_field(b: &[u8], n: u32) -> Option<f32> {
    fields(b).filter(|(f, w, _)| *f == n && *w == 5).last().map(|(_, _, v)| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn len(n: u32, inner: &[u8]) -> Vec<u8> {
        let mut v = vec![((n << 3) | 2) as u8];
        let mut l = inner.len();
        while l >= 0x80 {
            v.push((l as u8 & 0x7f) | 0x80);
            l >>= 7;
        }
        v.push(l as u8);
        v.extend_from_slice(inner);
        v
    }
    fn f32(n: u32, x: f32) -> Vec<u8> {
        let mut v = vec![((n << 3) | 5) as u8];
        v.extend_from_slice(&x.to_le_bytes());
        v
    }
    fn frame(instruments: &[u8]) -> Vec<u8> {
        len(3, &len(2, &len(8, &len(3, instruments))))
    }

    #[test]
    fn speed_and_heading_are_read_from_the_instruments() {
        let ins = [f32(1, 145.0), f32(9, 0.33), f32(10, 266.4)].concat();
        let f = frame_flight(&frame(&ins)).unwrap();
        assert!((f.speed - 145.0).abs() < 1e-3);
        assert!((f.heading.unwrap() - 266.4).abs() < 1e-3);
    }

    #[test]
    fn left_out_speed_is_zero_and_no_heading_is_no_heading() {
        // High above a planet: a trace of air, no heading.
        assert_eq!(frame_flight(&frame(&f32(9, 0.000117))), Some(Flight { speed: 0.0, heading: None, quantum: false }));
        assert_eq!(frame_flight(&frame(&f32(1, 145.0))).unwrap().heading, None);
        // On foot: no vehicle at all.
        assert_eq!(frame_flight(&len(6, &[])), None);
    }

    fn health(current: Option<f32>) -> Vec<u8> {
        let gauge = [current.map(|c| f32(1, c)).unwrap_or_default(), f32(2, 100.0)].concat();
        len(6, &len(1, &len(1, &gauge)))
    }
    fn event(kind: u8) -> Vec<u8> {
        len(5, &len(1, &[0x08, kind]))
    }

    #[test]
    fn health_at_zero_is_down_and_back_up_is_alive() {
        assert_eq!(frame_life(&health(Some(100.0)), None), Some(Life::Alive));
        // Shot down: the current is left out.
        assert_eq!(frame_life(&health(None), Some(Life::Alive)), Some(Life::Downed));
        // A medgun's revive.
        assert_eq!(frame_life(&health(Some(47.0)), Some(Life::Downed)), Some(Life::Alive));
        // A frame without the actor changes nothing.
        assert_eq!(frame_life(&len(3, &[]), Some(Life::Downed)), Some(Life::Downed));
    }

    #[test]
    fn bleeding_out_is_dead_until_the_respawn() {
        let dead = [health(None), event(2)].concat();
        assert_eq!(frame_life(&dead, Some(Life::Downed)), Some(Life::Dead));
        assert_eq!(frame_life(&health(None), Some(Life::Dead)), Some(Life::Dead));
        assert_eq!(frame_life(&health(Some(100.0)), Some(Life::Dead)), Some(Life::Alive));
        // Other events (entering a seat) change nothing.
        assert_eq!(frame_life(&event(3), Some(Life::Alive)), Some(Life::Alive));
    }

    fn text(n: u32, s: &str) -> Vec<u8> {
        len(n, s.as_bytes())
    }
    fn var(n: u32, v: u8) -> Vec<u8> {
        vec![(n << 3) as u8, v]
    }
    fn place(id: &str, name: &str) -> Vec<u8> {
        len(1, &[text(1, id), text(2, name)].concat())
    }

    #[test]
    fn a_5_0_frame_gives_the_place_and_the_shard() {
        // As recorded on 5.0 at ARC-L2, on foot, with Debug Info on.
        let loc = [
            place("StantonSolarSystem", "Stanton System"),
            place("StantonStar", "Stanton"),
            place("RR_ARC_L2", "ARC-L2 Lively Pathway Station"),
            len(2, &[text(1, "UEE"), text(2, "UEE")].concat()),
            var(3, 1),
        ]
        .concat();
        let actor = len(6, &len(2, &[var(1, 1), len(6, &loc), text(9, "RavenMind")].concat()));
        let game = len(9, &[var(1, 3), text(3, "SC_Default"), len(5, &text(10, "pub_euw1b_13459838_180"))].concat());
        let mut info = Info::default();
        assert!(frame_info(&[game.clone(), actor].concat(), &mut info));
        assert_eq!(info.game, Some("in-game"));
        assert_eq!(info.here(), Some("ARC-L2 Lively Pathway Station"));
        assert_eq!(info.place[2].id, "RR_ARC_L2");
        assert_eq!(info.shard.as_deref(), Some("pub_euw1b_13459838_180"));
        assert_eq!(info.jurisdiction.as_deref(), Some("UEE"));
        assert!(info.armistice);
        assert_eq!(info.player.as_deref(), Some("RavenMind"));
        assert_eq!(info.vehicle, None);
        // A frame without a location keeps the last place; a seat gives the ship.
        let ship = len(3, &len(2, &text(1, "Drake Cutlass Black")));
        assert!(frame_info(&[game, ship].concat(), &mut info));
        assert_eq!(info.here(), Some("ARC-L2 Lively Pathway Station"));
        assert_eq!(info.vehicle.as_deref(), Some("Drake Cutlass Black"));
        assert_eq!(info.place_code().as_deref(), Some("StantonSolarSystem/RR_ARC_L2"));
        // Cut at the star: too vague to name.
        let space = len(6, &len(2, &len(6, &[place("StantonSolarSystem", "Stanton System"), place("StantonStar", "Stanton")].concat())));
        assert!(frame_info(&[len(9, &var(1, 3)), space].concat(), &mut info));
        assert_eq!((info.here(), info.place_code()), (None, None));
        // The menu's own shard is none.
        let mut menu = Info::default();
        assert!(frame_info(&len(9, &[var(1, 1), len(5, &text(10, "local_shard"))].concat()), &mut menu));
        assert_eq!(menu.shard, None);
        // Back in the menu, the place is gone.
        assert!(frame_info(&len(9, &var(1, 1)), &mut info));
        assert_eq!((info.game, info.here()), (Some("menu"), None));
        // A 4.10 frame has no game part.
        assert!(!frame_info(&len(6, &[]), &mut Info::default()));
    }

    #[test]
    fn eva_and_air_are_read_from_the_actor() {
        let state = |loco: u8| len(2, &var(1, loco));
        let env = |breathable: bool| len(3, &[f32(1, 21.0), if breathable { var(3, 1) } else { Vec::new() }].concat());
        let frame = |parts: &[Vec<u8>]| len(6, &parts.concat());
        assert_eq!(frame_actor(&frame(&[state(3), env(true)])), Some(Actor { eva: false, breathable: Some(true) }));
        assert_eq!(frame_actor(&frame(&[state(2), env(false)])), Some(Actor { eva: true, breathable: Some(false) }));
        assert_eq!(frame_actor(&frame(&[state(1)])), Some(Actor { eva: false, breathable: None }));
        assert_eq!(frame_actor(&len(3, &[])), None);
    }

    #[test]
    fn quantum_travel_is_read_from_the_drive() {
        let qt = |state: u8| len(3, &len(2, &[len(8, &len(3, &f32(1, 145.0))), len(13, &var(1, state))].concat()));
        assert!(frame_flight(&qt(4)).unwrap().quantum);
        assert!(!frame_flight(&qt(2)).unwrap().quantum);
    }

    #[test]
    fn the_passphrase_is_read_from_the_game_profile() {
        let dir = std::env::temp_dir().join(format!("sb-tele-{}", std::process::id()));
        let profile = dir.join("USER/Client/0/Profiles/default");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(profile.join("attributes.xml"), r#"<Attributes><Attr name="GameTelemetryEnabled" value="1"/><Attr name="GameTelemetryPassphrase" value="a&amp;b-c"/></Attributes>"#).unwrap();
        assert_eq!(game_passphrase(&dir).as_deref(), Some("a&b-c"));
        std::fs::write(profile.join("attributes.xml"), r#"<Attr name="GameTelemetryPassphrase" value=""/>"#).unwrap();
        assert_eq!(game_passphrase(&dir), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The real profile: SC_GAME_DIR=…/LIVE cargo test -- --ignored real_profile
    #[test]
    #[ignore]
    fn the_real_profile_has_a_passphrase() {
        let dir = std::env::var("SC_GAME_DIR").unwrap();
        let p = game_passphrase(Path::new(&dir));
        eprintln!("found: {}, {} characters", p.is_some(), p.as_ref().map_or(0, |p| p.len()));
        assert!(p.is_some());
    }

    /// Against the running game: SC_TELEMETRY_PASSPHRASE=… cargo test -- --ignored live
    #[test]
    #[ignore]
    fn live_stream_with_the_passphrase() {
        let pass = std::env::var("SC_TELEMETRY_PASSPHRASE").ok();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let started = Instant::now();
        let r = rt.block_on(listen(&|| started.elapsed() < Duration::from_secs(4) && info().is_none(), pass.as_deref()));
        eprintln!("result {:?}, link {:?}, info {:?}", r.as_ref().err(), link(), info());
        if pass.as_deref() == Some("wrong") {
            assert_eq!(r.err().map(|e| e.0), Some(Link::Refused));
        } else {
            assert!(info().is_some_and(|i| i.here().is_some()));
        }
    }
}
