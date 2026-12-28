//! The helmet alarm: a player out in EVA, or in air that cannot be
//! breathed, without a helmet on gets a very big alert in the status window,
//! which opens for it and closes again once the helmet is on or the danger
//! is over.
//!
//! Whether the helmet is on comes from the Game.log (tested on LIVE 5.0,
//! 2026-12-27): every time a helmet goes somewhere on the player's body the
//! log writes `<AttachmentReceived> Player[<name>] Attachment[<class>_<id>,
//! <class>, <id>] Status[persistent] Port[<port>]`. Port `Armor_Helmet` is on
//! the head; `helmethook_attach` (hung on the suit) or a hand is off, and so
//! is a `Type[Store]` inventory move of that helmet. A death takes it off:
//! the respawn's loadout puts one back on if it has one. Where the player is
//! comes from the game's telemetry (location/telemetry.rs, actor()), so
//! without the telemetry there is no alarm.

use crate::lock::LockExt;
use crate::location::telemetry::{self, Life};
use regex::Regex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static ATTACH_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<AttachmentReceived> Player\[([^\]]+)\] Attachment\[[^,\]]*, ([^,\]]+), (\d+)\] Status\[\w+\] Port\[([^\]]+)\]").unwrap()
});
static STORE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<Add Inventory Management Move> .*Player\[([^\]]+)\] Type\[Store\].*StoredEntity\[[^\]]*?_(\d+)\]").unwrap());

/// The helmet on the player's head, by entity id; None for bare-headed.
#[derive(Default, Debug, PartialEq)]
pub(crate) struct Helmet {
    on: Option<String>,
}

impl Helmet {
    /// Take one Game.log line; `me` is the logged-in character's name, when
    /// known, so another player's attachments are passed over.
    pub(crate) fn feed(&mut self, line: &str, me: Option<&str>) {
        let mine = |who: &str| me.is_none_or(|m| m == who);
        if let Some(c) = ATTACH_RE.captures(line) {
            let (who, class, id, port) = (&c[1], &c[2], &c[3], &c[4]);
            if !mine(who) || !class.to_ascii_lowercase().contains("helmet") || port == "helmet_visor" {
                return;
            }
            if port == "Armor_Helmet" {
                self.on = Some(id.to_string());
            } else if self.on.as_deref() == Some(id) {
                self.on = None;
            }
        } else if let Some(c) = STORE_RE.captures(line) {
            if mine(&c[1]) && self.on.as_deref() == Some(&c[2]) {
                self.on = None;
            }
        }
    }

    pub(crate) fn is_on(&self) -> bool {
        self.on.is_some()
    }
}

/// What the watcher has read so far.
static HELMET: LazyLock<Mutex<Helmet>> = LazyLock::new(Mutex::default);

/// The watcher's way in: one Game.log line.
pub(crate) fn feed(line: &str, me: Option<&str>) {
    HELMET.lock_or_recover().feed(line, me);
}

/// A new Game.log (the game restarted): nothing is on until the log says so.
pub(crate) fn reset() {
    *HELMET.lock_or_recover() = Helmet::default();
}

/// Why the alarm is up, for the window to word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Danger {
    /// Out in EVA.
    Eva,
    /// Air that cannot be breathed: a moon without one, a breached ship.
    Air,
}

/// The danger for a player in `actor` with or without a helmet; none for one
/// not alive (a dead body needs no helmet).
pub(crate) fn danger(actor: Option<telemetry::Actor>, helmet_on: bool, life: Option<Life>) -> Option<Danger> {
    let a = actor?;
    if helmet_on || life.is_some_and(|l| l != Life::Alive) {
        return None;
    }
    if a.eva {
        Some(Danger::Eva)
    } else if a.breathable == Some(false) {
        Some(Danger::Air)
    } else {
        None
    }
}

static NOW: Mutex<Option<Danger>> = Mutex::new(None);

#[tauri::command]
pub fn helmet_alert() -> Option<Danger> {
    *NOW.lock_or_recover()
}

/// Look four times a second; tell the windows when it changes, opening the
/// status window for the alarm and closing it after if it was closed.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let opened_it = Arc::new(AtomicBool::new(false));
        let mut last_life = None;
        loop {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let life = telemetry::life();
            if life == Some(Life::Dead) && last_life != Some(Life::Dead) {
                reset();
            }
            last_life = life;
            let next = danger(telemetry::actor(), HELMET.lock_or_recover().is_on(), life);
            let prev = std::mem::replace(&mut *NOW.lock_or_recover(), next);
            if next == prev {
                continue;
            }
            log::info!("helmet alarm: {next:?}");
            let _ = app.emit("helmet-alert", next);
            let open = next.is_some();
            let app2 = app.clone();
            let opened_it = opened_it.clone();
            // Windows are looked at and moved on the main thread, as notice.rs does.
            let _ = app.run_on_main_thread(move || {
                let showing = crate::overlay::is_showing(&app2, crate::overlay::STATUS);
                let toggle = if open {
                    !showing && !opened_it.swap(true, Ordering::Relaxed)
                } else {
                    opened_it.swap(false, Ordering::Relaxed) && showing
                };
                if toggle {
                    if let Err(e) = crate::overlay::toggle(&app2, crate::overlay::STATUS) {
                        log::warn!("status window not toggled for the helmet alarm: {e}");
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: &str = r"<2026-12-27T20:52:55.000Z> [Notice] <AttachmentReceived> Player[RavenMind] Attachment[cds_undersuit_helmet_01_01_01_766321735269, cds_undersuit_helmet_01_01_01, 766321735269] Status[persistent] Port[Armor_Helmet] Elapsed[1.0] [Team_CoreGameplayFeatures][Inventory]";
    const HOOK: &str = r"<2026-12-27T22:09:36.000Z> [Notice] <AttachmentReceived> Player[RavenMind] Attachment[cds_undersuit_helmet_01_01_01_766321735269, cds_undersuit_helmet_01_01_01, 766321735269] Status[persistent] Port[helmethook_attach] Elapsed[1.0] [Team_CoreGameplayFeatures][Inventory]";
    const STORE: &str = r"<2026-12-27T20:47:53.000Z> [Notice] <Add Inventory Management Move> New Request[30] Player[RavenMind] Type[Store] SourceInventory[204821589375:Location:2273540638] TargetInventory[INVALID] ItemClass[cds_undersuit_helmet_01_01_01] StoredEntity[cds_undersuit_helmet_01_01_01_766321735269] LocallyDetached[No]";

    #[test]
    fn on_the_head_then_on_the_hook() {
        let mut h = Helmet::default();
        h.feed(ON, Some("RavenMind"));
        assert!(h.is_on());
        h.feed(HOOK, Some("RavenMind"));
        assert!(!h.is_on());
    }

    #[test]
    fn stored_is_off_and_someone_elses_is_not_mine() {
        let mut h = Helmet::default();
        h.feed(ON, Some("RavenMind"));
        h.feed(&HOOK.replace("RavenMind", "Other"), Some("RavenMind"));
        assert!(h.is_on());
        h.feed(STORE, Some("RavenMind"));
        assert!(!h.is_on());
        h.feed(&ON.replace("RavenMind", "Other"), Some("RavenMind"));
        assert!(!h.is_on());
    }

    #[test]
    fn a_visor_or_another_items_port_is_not_the_helmet() {
        let mut h = Helmet::default();
        h.feed(&ON.replace("Port[Armor_Helmet]", "Port[helmet_visor]"), None);
        assert!(!h.is_on());
        h.feed(&ON.replace("cds_undersuit_helmet_01_01_01", "rsi_undersuit_01"), None);
        assert!(!h.is_on());
    }

    #[test]
    fn the_alarm_wants_eva_or_bad_air_without_a_helmet() {
        let eva = telemetry::Actor { eva: true, breathable: Some(false) };
        let ship = telemetry::Actor { eva: false, breathable: Some(true) };
        let moon = telemetry::Actor { eva: false, breathable: Some(false) };
        let alive = Some(Life::Alive);
        assert_eq!(danger(Some(eva), false, alive), Some(Danger::Eva));
        assert_eq!(danger(Some(moon), false, alive), Some(Danger::Air));
        assert_eq!(danger(Some(ship), false, alive), None);
        assert_eq!(danger(Some(eva), true, alive), None);
        assert_eq!(danger(Some(eva), false, Some(Life::Dead)), None);
        assert_eq!(danger(None, false, alive), None, "no telemetry, no alarm");
    }
}
