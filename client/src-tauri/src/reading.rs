//! Reading the game's screen: switched on by the player, off by default.
//!
//! Everything that reads a panel — the refinery order, the live scan, a
//! training capture — needs the game's window, and getting at it is not the
//! same job on every desktop:
//!
//! * On Wayland a program may not look at a window it does not own, so the
//!   desktop portal asks the player which window and streams it over PipeWire.
//!   That stream is a running thing with a cost, and the desktop shows that it
//!   is running, so it is started and stopped deliberately.
//! * On Windows the compositor streams a window the same way, but the client
//!   draws the list of windows itself rather than handing the choice to a
//!   system dialog — so the player picks a title and the stream follows it.
//!
//! Off by default and off again when asked, because a client that watches the
//! screen from the moment it starts is not something to discover afterwards.
//! The switch itself is kept like location sharing's: once the player turns
//! reading on, it is picked up again at launch — once the window it reads is
//! there, which may be after StarBuddy is — and stays picked up until it is
//! switched off again.

use serde::Serialize;

// The frames themselves live in `capture`, raw; what is here is the switch and
// the answers about the stream that the rest of the client asks for.

/// The stream stopped, or could not start.
pub fn set_stopped(error: Option<String>) {
    crate::capture::stopped(error);
}

/// Whether frames are arriving.
pub fn streaming() -> bool {
    crate::capture::live()
}

/// How long ago the newest frame arrived.
pub fn frame_age() -> Option<std::time::Duration> {
    crate::capture::age()
}

/// Why the stream is not running, when it is not.
pub fn trouble() -> Option<String> {
    crate::capture::error()
}

/// What the client can see, and whether it is looking.
#[derive(Serialize, Clone, Default)]
pub struct Reading {
    /// Frames are being received, or a window is chosen and readable.
    pub on: bool,
    /// Whether this machine can read the screen at all.
    pub available: bool,
    /// What is being read, in words: a window's name, or how it was found.
    pub source: Option<String>,
    /// Why it is not reading, when it is not.
    pub error: Option<String>,
    /// Whether choosing means picking from a list this client provides
    /// (Windows) rather than the desktop's own picker (Wayland).
    pub picks_from_list: bool,
    /// Windows draws a border round a window it is capturing, and only builds
    /// that have the switch for it can take it off. True where it is being
    /// drawn, so the window can say what it is rather than leave it a mystery.
    pub capture_border: bool,
    /// And true where the border is there because this machine refused
    /// borderless capture, which is a refusal the player can take back.
    pub border_refused: bool,
}

#[cfg(target_os = "linux")]
pub fn state(app: &tauri::AppHandle) -> Reading {
    let _ = app;
    Reading {
        on: crate::portal::on(),
        available: true,
        source: streaming().then(|| "the window you chose".to_string()),
        error: trouble(),
        picks_from_list: false,
        capture_border: false,
        border_refused: false,
    }
}

/// Start reading. On Linux the desktop asks which window, unless it has been
/// asked before and the answer still stands.
#[cfg(target_os = "linux")]
pub async fn start(app: tauri::AppHandle, _window: Option<String>) -> Result<Reading, String> {
    let remembered = crate::load_client_prefs(&app).screen_source;
    let token = crate::portal::start(remembered.clone()).await?;
    let mut prefs = crate::load_client_prefs(&app);
    if token.is_some() && token != remembered {
        prefs.screen_source = token;
    }
    prefs.screen_reading_on = true;
    crate::save_client_prefs(&app, &prefs)?;
    Ok(state(&app))
}

#[cfg(target_os = "linux")]
pub fn stop(app: &tauri::AppHandle) -> Reading {
    crate::portal::stop();
    remember_switch(app, false);
    state(app)
}

/// The windows worth offering. Only Windows picks from a list; elsewhere the
/// desktop does the asking.
#[cfg(target_os = "linux")]
pub fn windows() -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
pub fn state(app: &tauri::AppHandle) -> Reading {
    Reading {
        on: crate::wgc::on(),
        available: true,
        source: crate::load_client_prefs(app).screen_source,
        error: trouble(),
        picks_from_list: true,
        capture_border: crate::wgc::border_drawn() || crate::wgc::borderless().is_some_and(|a| a.starts_with("denied")),
        border_refused: crate::wgc::borderless().is_some_and(|a| a == "denied by the player"),
    }
}

/// A window is chosen from the list this client draws, and captured by its
/// handle from then on — Windows lets a program read a window it does not own,
/// so nothing has to be streamed and nothing has to be in front.
#[cfg(windows)]
pub async fn start(app: tauri::AppHandle, window: Option<String>) -> Result<Reading, String> {
    // The window chosen now, or the one chosen last time.
    let window = window
        .or_else(|| crate::load_client_prefs(&app).screen_source)
        .ok_or("Choose the game's window first.")?;
    crate::wgc::start(&window)?;
    let mut prefs = crate::load_client_prefs(&app);
    prefs.screen_source = Some(window);
    prefs.screen_reading_on = true;
    crate::save_client_prefs(&app, &prefs)?;
    Ok(state(&app))
}

#[cfg(windows)]
pub fn stop(app: &tauri::AppHandle) -> Reading {
    // The window stays remembered; stopping is about the stream, so switching
    // back on does not ask again. The switch itself is kept as off.
    crate::wgc::stop();
    remember_switch(app, false);
    state(app)
}

#[cfg(windows)]
pub fn windows() -> Vec<String> {
    crate::wgc::open_windows()
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn state(_app: &tauri::AppHandle) -> Reading {
    Reading::default()
}

#[cfg(not(any(target_os = "linux", windows)))]
pub async fn start(_app: tauri::AppHandle, _window: Option<String>) -> Result<Reading, String> {
    Err("Reading the screen is not supported on this platform yet.".into())
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn stop(app: &tauri::AppHandle) -> Reading {
    state(app)
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn windows() -> Vec<String> {
    Vec::new()
}

/// Keep the switch as the player left it. Reading being on is an answer about
/// the starts after this one, the way location sharing's is.
fn remember_switch(app: &tauri::AppHandle, on: bool) {
    let mut prefs = crate::load_client_prefs(app);
    if prefs.screen_reading_on != on {
        prefs.screen_reading_on = on;
        if let Err(e) = crate::save_client_prefs(app, &prefs) {
            log::warn!("could not keep the screen reading's switch: {e}");
        }
    }
}

/// How often the resume looks for the window it reads.
const RESUME_TICK: std::time::Duration = std::time::Duration::from_secs(5);

/// Tried this many times in a row without the stream coming up and the trying
/// stops for the run: the remembered window is not coming back — the desktop's
/// answer was taken back, the title changed — and asking every few seconds
/// serves nobody. The next start of StarBuddy tries again.
const RESUME_TRIES: u32 = 5;

/// Pick the switch up again at launch: reading was on when StarBuddy last
/// closed, so it is switched on again — once the window it reads is there.
///
/// The game often starts after StarBuddy does, so the window is waited for
/// rather than given up on. And a stream whose window has gone — the game
/// closed or crashed — is put away, so the window's next start is picked up
/// too, without the player touching anything. The switch stays as the player
/// left it: off, and none of this runs.
pub fn start_at_launch(app: &tauri::AppHandle) {
    let prefs = crate::load_client_prefs(app);
    if !prefs.screen_reading_on || prefs.screen_source.is_none() || !state(app).available {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut tries = 0;
        loop {
            tauri::async_runtime::spawn_blocking(|| std::thread::sleep(RESUME_TICK))
                .await
                .ok();
            if !crate::load_client_prefs(&app).screen_reading_on {
                // Switched off mid-run, by the hotkey or the panel: idle until
                // it is on again, and the tries start over when it is.
                tries = 0;
                continue;
            }
            if !window_there(&app) {
                // Gone, or not there yet. A stream to a window that is not
                // there is a dead one: put it away, so the window coming back
                // is what starts it again.
                if state(&app).on {
                    put_away(&app);
                    let _ = tauri::Emitter::emit(&app, "screen-reading", &state(&app));
                }
                tries = 0;
                continue;
            }
            if state(&app).on {
                continue;
            }
            match start(app.clone(), None).await {
                Ok(_) => {
                    tries = 0;
                    log::info!("screen reading resumed at launch");
                    let _ = tauri::Emitter::emit(&app, "screen-reading", &state(&app));
                }
                Err(e) => {
                    tries += 1;
                    log::warn!("screen reading did not resume: {e}");
                    if tries >= RESUME_TRIES {
                        log::warn!("screen reading stays off this run; the remembered window does not come back");
                        return;
                    }
                }
            }
        }
    });
}

/// How long the game's process runs before its window is taken to be there.
/// The process starts the moment the launcher hides, the window only some
/// seconds later, and asking the desktop for a window that is not up yet
/// makes it show its picker instead of the remembered answer.
#[cfg(target_os = "linux")]
const WINDOW_SETTLE: std::time::Duration = std::time::Duration::from_secs(30);

/// The window reading is set to is there to be read: on Linux the game's
/// process, once it has run long enough to show its window — it runs under
/// Wine, and the stream's window is the game's — on Windows the remembered
/// title among the open ones.
#[cfg(target_os = "linux")]
fn window_there(_app: &tauri::AppHandle) -> bool {
    crate::main_window::game_running_for().is_some_and(|up| up >= WINDOW_SETTLE)
}

#[cfg(windows)]
fn window_there(app: &tauri::AppHandle) -> bool {
    crate::load_client_prefs(app).screen_source.is_some_and(|title| {
        crate::wgc::open_windows().iter().any(|open| open.trim() == title.trim())
    })
}

#[cfg(not(any(target_os = "linux", windows)))]
fn window_there(_app: &tauri::AppHandle) -> bool {
    false
}

/// Put a stream away whose window has gone, without touching the switch: the
/// player's "on" stands, and the window's next start is what begins it again.
#[cfg(target_os = "linux")]
fn put_away(_app: &tauri::AppHandle) {
    crate::portal::stop();
}

#[cfg(windows)]
fn put_away(_app: &tauri::AppHandle) {
    crate::wgc::stop();
}

/// The hotkey: on if it is off, off if it is on.
///
/// Mid-game is exactly when this is wanted — reading is a thing the player
/// turns on for a refinery panel and off again for the rest of the flight —
/// so nothing here opens a window or waits for an answer. The desktop only
/// asks which window the first time; after that it is remembered and the
/// switch is silent.
pub fn trigger(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let reading = if state(&app).on {
            stop(&app)
        } else {
            start(app.clone(), None).await.unwrap_or_else(|e| {
                log::warn!("screen reading would not start: {e}");
                Reading { error: Some(e), ..state(&app) }
            })
        };
        let _ = tauri::Emitter::emit(&app, "screen-reading", &reading);
    });
}

#[tauri::command]
pub fn screen_reading(app: tauri::AppHandle) -> Reading {
    state(&app)
}

#[tauri::command]
pub fn screen_reading_windows() -> Vec<String> {
    windows()
}

#[tauri::command]
pub async fn screen_reading_start(app: tauri::AppHandle, window: Option<String>) -> Result<Reading, String> {
    let reading = start(app.clone(), window).await?;
    let _ = tauri::Emitter::emit(&app, "screen-reading", &reading);
    Ok(reading)
}

#[tauri::command]
pub fn screen_reading_stop(app: tauri::AppHandle) -> Reading {
    let reading = stop(&app);
    let _ = tauri::Emitter::emit(&app, "screen-reading", &reading);
    reading
}
