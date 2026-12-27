import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { asSeverity, localTime, onRsiStatus, type RsiStatusUpdate } from "../status";
import { TRACKER_HOOKS, TRACKER_KINDS, type TrackerKind } from "../overlay/trackers";
import { openUrl } from "@tauri-apps/plugin-opener";
import { kindLabel, type ConnectionView, type HotkeyInfo, type Reading, type UpdateCheck } from "./types";
import { DEFAULT_SERVER } from "./ServerPanel";
import type { Watcher } from "./WatcherPanel";

/** The overlay windows the player can pin over the game, with their hotkey actions. */
const OVERLAYS = ["status", "scan", "refinery", "pools", "gathering", "orders", "points", "beacon"] as const;
type Overlay = (typeof OVERLAYS)[number];

function Card({ label, children, className = "" }: { label: string; children: React.ReactNode; className?: string }) {
  return (
    <section className={`sb-card ${className}`}>
      <div className="sb-eyebrow">{label}</div>
      {children}
    </section>
  );
}

/**
 * One of the status boxes along the top of Home: a dot, a short label and
 * its switch on one line, the state under them, then what it means.
 */
function StatusBox({
  label,
  dot,
  state,
  action,
  children,
}: {
  label: string;
  dot: string;
  state: string;
  action?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section className="sb-status">
      <div className="sb-status-line">
        <span className={`sb-dot ${dot}`} />
        <span className="sb-eyebrow">{label}</span>
        {action}
      </div>
      <div className="sb-status-state">{state}</div>
      <div className="sb-status-sub">{children}</div>
    </section>
  );
}

/** Servers: the RSI status the client already follows for the status overlay. */
function ServersCard() {
  const { t, i18n } = useTranslation();
  const [update, setUpdate] = useState<RsiStatusUpdate | null>(null);
  useEffect(() => onRsiStatus(setUpdate), []);
  const status = update?.status;
  const worst = status?.active.map((i) => asSeverity(i.severity))[0];
  const dot = !status ? "off" : worst === "down" ? "bad" : worst ? "warn" : "";
  return (
    <StatusBox
      label={t("home.short.servers")}
      dot={dot}
      state={!status ? t("home.unknown") : worst ? t(`status.severity.${worst}`) : t("home.allRunning")}
    >
      {status?.fetched_at ? t("home.checkedAt", { time: localTime(status.fetched_at, i18n.language) }) : update?.error ?? ""}
    </StatusBox>
  );
}

function WatcherCard({ watcher, canStart }: { watcher: Watcher; canStart: boolean }) {
  const { t } = useTranslation();
  return (
    <StatusBox
      label={t("home.short.watcher")}
      dot={watcher.watching ? "" : "off"}
      state={watcher.watching ? t("home.watching") : t("home.notWatching")}
      action={
        <button type="button" className="sb-status-btn" disabled={!canStart && !watcher.watching} onClick={() => void watcher.toggle()}>
          {watcher.watching ? t("home.btn.stop") : t("home.btn.start")}
        </button>
      }
    >
      {watcher.error ?? (watcher.watching ? `${t("home.watcherHint")} ${t("home.synced", { count: watcher.synced })}` : t("home.watcherHint"))}
    </StatusBox>
  );
}

/** Screen reading: whether the game's window is being read, and the switch. */
function ReadingCard({ onReadingSettings }: { onReadingSettings: () => void }) {
  const { t } = useTranslation();
  const [reading, setReading] = useState<Reading | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    invoke<Reading>("screen_reading").then(setReading).catch(() => {});
    const sub = listen<Reading>("screen-reading", (e) => setReading(e.payload)).catch(() => null);
    return () => void sub.then((un) => un?.());
  }, []);
  // Windows asks which window to read in Settings; elsewhere the desktop asks.
  const toggle = async () => {
    if (!reading) return;
    if (!reading.on && reading.picks_from_list) {
      onReadingSettings();
      return;
    }
    setBusy(true);
    setError(null);
    try {
      setReading(await invoke<Reading>(reading.on ? "screen_reading_stop" : "screen_reading_start", { window: null }));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  const available = reading?.available !== false;
  return (
    <StatusBox
      label={t("home.short.reading")}
      dot={reading?.on ? "" : "off"}
      state={reading?.on ? t("home.readingOn") : t("home.readingOff")}
      action={
        available && (
          <button type="button" className="sb-status-btn" disabled={busy || !reading} onClick={() => void toggle()}>
            {reading?.on ? t("home.btn.off") : t("home.btn.on")}
          </button>
        )
      }
    >
      {error ??
        reading?.error ??
        (reading?.on && reading.source ? t("home.readingSource", { source: reading.source }) : t("home.readingHint"))}
    </StatusBox>
  );
}

/**
 * Game status for the org: whether org mates see where this player is. Off
 * until the player switches it on, here or under Settings › General.
 */
function PresenceCard() {
  const { t } = useTranslation();
  const [on, setOn] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    invoke<boolean>("presence_sharing_get").then(setOn).catch((e) => setError(String(e)));
  }, []);
  const toggle = async () => {
    if (on === null) return;
    setBusy(true);
    setError(null);
    try {
      await invoke("presence_sharing_set", { enabled: !on });
      setOn(!on);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <StatusBox
      label={t("home.short.presence")}
      dot={on ? "" : "off"}
      state={on ? t("home.presenceOn") : t("home.presenceOff")}
      action={
        <button type="button" className="sb-status-btn" disabled={busy || on === null} onClick={() => void toggle()}>
          {on ? t("home.btn.stop") : t("home.btn.share")}
        </button>
      }
    >
      {error ?? (on ? t("home.presenceHintOn") : t("home.presenceHintOff"))}
    </StatusBox>
  );
}

interface TelemetryStatus {
  link: "idle" | "no-game" | "no-passphrase" | "refused" | "not-ready" | "connected" | "failed";
  place: string | null;
  shard: string | null;
  game: "menu" | "loading" | "in-game" | null;
}

/**
 * The game's telemetry (location/telemetry.rs): whether frames come, and
 * where the game says the player is. It runs while the beacon window is open
 * or game status is shared.
 */
function TelemetryCard() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<TelemetryStatus | null>(null);
  useEffect(() => {
    const ask = () => invoke<TelemetryStatus>("telemetry_status").then(setStatus).catch(() => {});
    void ask();
    const id = window.setInterval(ask, 3000);
    return () => window.clearInterval(id);
  }, []);
  const link = status?.link ?? "idle";
  const dot = link === "connected" ? "" : link === "not-ready" ? "warn" : link === "refused" || link === "no-passphrase" || link === "failed" ? "bad" : "off";
  const where = [status?.place, status?.shard].filter(Boolean).join(" · ");
  return (
    <StatusBox label={t("home.short.telemetry")} dot={dot} state={t(`home.telemetry.${link}`)}>
      {link === "connected" ? where || (status?.game === "in-game" ? t("telemetry.link.connected") : t("home.telemetry.inMenu")) : t(`telemetry.link.${link}`)}
    </StatusBox>
  );
}

interface UdiStatus {
  linked: boolean;
  auto_install: boolean;
  revision: number | null;
  game_version: string | null;
  installed_at: string | null;
}
interface UdiProfile {
  revision: number;
}

/**
 * United Danes' StarLabels and StarConfig (udi.rs): connected once the
 * player has sent settings from uniteddanes.org; Connect opens that page and
 * waits for the Send, as the card under Tools does.
 */
function UdiBox() {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<UdiStatus | null>(null);
  const [profile, setProfile] = useState<UdiProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [busy, setBusy] = useState(false);
  const refresh = async () => {
    const s = await invoke<UdiStatus>("udi_status").catch(() => null);
    if (s) setStatus(s);
    try {
      setProfile(await invoke<UdiProfile | null>("udi_profile"));
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };
  useEffect(() => {
    void refresh();
    // Quickly while waiting for the Send on the page, else now and then.
    const id = window.setInterval(() => void refresh(), waiting ? 5_000 : 60_000);
    const stop = waiting ? window.setTimeout(() => setWaiting(false), 30 * 60_000) : 0;
    return () => {
      window.clearInterval(id);
      window.clearTimeout(stop);
    };
  }, [waiting]);
  useEffect(() => {
    if (waiting && profile) setWaiting(false);
  }, [waiting, profile]);
  const connect = async () => {
    setError(null);
    try {
      await invoke("udi_link", { lang: i18n.language.slice(0, 2), tool: "labels" });
      setWaiting(true);
    } catch (e) {
      setError(String(e));
    }
  };
  const install = async () => {
    setBusy(true);
    setError(null);
    try {
      await invoke("udi_install");
      await refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  const connected = !!profile;
  const fresh = connected && profile.revision !== status?.revision;
  const unreachable = profile === undefined && error !== null;
  const dot = connected ? (fresh ? "warn" : "") : unreachable ? "bad" : waiting ? "warn" : "off";
  const state = connected
    ? fresh
      ? t("home.udi.fresh")
      : t("home.udi.connected")
    : unreachable
      ? t("home.udi.unreachable")
      : waiting
        ? t("home.udi.waiting")
        : t("home.udi.notConnected");
  const installed = status?.installed_at
    ? t("home.udi.installed", {
        version: status.game_version ?? "?",
        when: new Date(Number(status.installed_at) * 1000).toLocaleString(i18n.language, { dateStyle: "short", timeStyle: "short" }),
      })
    : null;
  return (
    <StatusBox
      label={t("home.short.udi")}
      dot={dot}
      state={state}
      action={
        !connected ? (
          <button type="button" className="sb-status-btn" disabled={profile === undefined && !error} onClick={() => void connect()}>
            {t("home.btn.connect")}
          </button>
        ) : fresh ? (
          <button type="button" className="sb-status-btn" disabled={busy} onClick={() => void install()}>
            {t("udi.install")}
          </button>
        ) : undefined
      }
    >
      {error && !unreachable
        ? error
        : unreachable
          ? t("home.udi.unreachableHint")
          : waiting
            ? t("udi.waiting")
            : connected
              ? [installed, status?.auto_install ? t("home.udi.auto") : t("home.udi.manual")].filter(Boolean).join(" ")
              : t("home.udi.hint")}
    </StatusBox>
  );
}

interface BrowserStart {
  user_code: string;
  verification_uri_complete: string;
}
interface BrowserOutcome {
  state: "done" | "denied" | "expired" | "error";
  message: string | null;
  connection: ConnectionView | null;
}

/**
 * The StarBuddy website this client is paired with: whether it answers, and
 * Open to go there. Not paired: Link signs in with the browser on the
 * default website, as the first-run setup does.
 */
function WebsiteBox({ connection, onConnection }: { connection: ConnectionView | null; onConnection: (c: ConnectionView) => void }) {
  const { t } = useTranslation();
  const [up, setUp] = useState<boolean | null>(null);
  const [waiting, setWaiting] = useState<BrowserStart | null>(null);
  const [error, setError] = useState<string | null>(null);
  const paired = !!connection?.paired;
  useEffect(() => {
    if (!paired) {
      setUp(null);
      return;
    }
    const ask = () => invoke<boolean | null>("server_reachable").then(setUp).catch(() => setUp(false));
    void ask();
    const id = window.setInterval(ask, 30_000);
    return () => window.clearInterval(id);
  }, [paired, connection?.server_url]);
  useEffect(() => {
    const un = listen<BrowserOutcome>("pair-browser", (e) => {
      setWaiting(null);
      const o = e.payload;
      if (o.state === "done" && o.connection) onConnection(o.connection);
      else setError(o.state === "denied" ? t("server.browser.denied") : o.state === "expired" ? t("server.browser.expired") : (o.message ?? t("server.browser.failed")));
    }).catch(() => null);
    return () => void un.then((f) => f?.());
  }, []);
  const signIn = async () => {
    setError(null);
    try {
      setWaiting(await invoke<BrowserStart>("pair_browser_start", { serverUrl: connection?.rejected ? connection.server_url : DEFAULT_SERVER }));
    } catch (e) {
      setError(String(e));
    }
  };
  const host = (connection?.server_url ?? "").replace(/^https?:\/\//, "");
  const dot = paired ? (up === false ? "bad" : up ? "" : "off") : connection?.rejected ? "bad" : waiting ? "warn" : "off";
  const state = paired
    ? up === false
      ? t("home.website.unreachable")
      : t("home.website.connected")
    : connection?.rejected
      ? t("home.website.rejected")
      : waiting
        ? t("home.website.waiting")
        : t("home.website.notLinked");
  const action = paired ? (
    <button type="button" className="sb-status-btn" onClick={() => void openUrl(connection!.server_url).catch(() => {})}>
      {t("home.btn.open")}
    </button>
  ) : waiting ? (
    <button type="button" className="sb-status-btn" onClick={() => void openUrl(waiting.verification_uri_complete).catch(() => {})}>
      {t("home.btn.open")}
    </button>
  ) : (
    <button type="button" className="sb-status-btn" onClick={() => void signIn()}>
      {connection?.rejected ? t("home.btn.signIn") : t("home.btn.link")}
    </button>
  );
  return (
    <StatusBox label={t("home.short.website")} dot={dot} state={state} action={action}>
      {error ??
        (paired
          ? up === false
            ? t("home.website.unreachableHint", { host })
            : t("home.website.as", { name: connection!.user_name, host })
          : waiting
            ? t("home.website.approve", { code: waiting.user_code })
            : connection?.rejected
              ? t("home.website.rejectedHint")
              : t("home.website.hint"))}
    </StatusBox>
  );
}

/**
 * This client's version and the last update check (App asks every half
 * hour); Check asks now. A newer version shows the update banner above.
 */
function VersionBox({ update, checkedAt, onCheck }: { update: UpdateCheck | null; checkedAt: Date | null; onCheck: () => Promise<UpdateCheck> }) {
  const { t, i18n } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const check = async () => {
    setBusy(true);
    setError(null);
    try {
      await onCheck();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  const newer = update?.update_available ? update.latest : update?.dev_update_available ? update.latest_dev : null;
  const when = checkedAt ? checkedAt.toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" }) : null;
  const dot = error ? "bad" : newer ? "warn" : update ? "" : "off";
  return (
    <StatusBox
      label={t("home.short.version")}
      dot={dot}
      state={update ? `v${update.current.replace(/^v/, "")}` : t("home.unknown")}
      action={
        <button type="button" className="sb-status-btn" disabled={busy} onClick={() => void check()}>
          {busy ? t("home.version.checking") : t("home.btn.check")}
        </button>
      }
    >
      {error ??
        [newer ? t("home.version.newer", { version: newer.replace(/^v/, "") }) : update ? t("home.version.current") : null, when ? t("home.version.checkedAt", { time: when }) : t("home.version.notChecked")]
          .filter(Boolean)
          .join(" ")}
    </StatusBox>
  );
}

const TRACKER_KEY = "starbuddy.homeTracker";

/** The tracker Home last showed; the refinery orders until one is picked. */
function useHomeTracker(): [TrackerKind, (k: TrackerKind) => void] {
  const [kind, setKind] = useState<TrackerKind>(() => {
    try {
      const saved = localStorage.getItem(TRACKER_KEY);
      return (TRACKER_KINDS as readonly string[]).includes(saved ?? "") ? (saved as TrackerKind) : "orders";
    } catch {
      return "orders";
    }
  });
  const choose = (k: TrackerKind) => {
    setKind(k);
    try {
      localStorage.setItem(TRACKER_KEY, k);
    } catch {
      // Storage refused: the choice holds for this session.
    }
  };
  return [kind, choose];
}

/** One tracker's content as its window shows it. Keyed by kind, so its hook never changes. */
function TrackerMirror({ kind }: { kind: TrackerKind }) {
  const { t } = useTranslation();
  const view = TRACKER_HOOKS[kind]();
  if (!view.loaded) return <p className="sb-card-sub">{view.error ? t("overlay.tracker.unreachable") : t("overlay.status.loading")}</p>;
  return (
    <>
      {kind !== "orders" && view.summary && <p className="sb-card-sub">{view.summary}</p>}
      <div className="sb-trk-body">{view.body}</div>
    </>
  );
}

/**
 * One of the tracker windows, mirrored: the card's label picks which, and the
 * card shows what that window shows, from the same data.
 */
function TrackerCard() {
  const { t } = useTranslation();
  const [kind, setKind] = useHomeTracker();
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!open) return;
    const close = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [open]);
  return (
    <section className="sb-card sb-card-list sb-trk-card">
      <div className="sb-trk-hd">
        <button type="button" className="sb-trk-pick" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>
          {t(`home.overlay.${kind}`)}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M6 9l6 6 6-6" />
          </svg>
        </button>
        <button type="button" className="sb-link" onClick={() => void invoke("overlay_show", { name: kind }).catch(() => {})}>
          {t("home.trackerOpen")}
        </button>
        {open && (
          <>
            <div className="sb-trk-scrim" onClick={() => setOpen(false)} />
            <div className="sb-trk-menu" role="menu">
              {TRACKER_KINDS.map((k) => (
                <button
                  key={k}
                  type="button"
                  role="menuitemradio"
                  aria-checked={k === kind}
                  className={k === kind ? "on" : undefined}
                  onClick={() => {
                    setKind(k);
                    setOpen(false);
                  }}
                >
                  {t(`home.overlay.${k}`)}
                </button>
              ))}
            </div>
          </>
        )}
      </div>
      <TrackerMirror key={kind} kind={kind} />
    </section>
  );
}

function EventsCard({ watcher }: { watcher: Watcher }) {
  const { t } = useTranslation();
  return (
    <Card label={t("home.recent")} className="sb-card-list sb-card-fill">
      {watcher.events.length === 0 ? (
        <p className="sb-card-sub">{watcher.watching ? t("home.noEventsYet") : t("home.noEvents")}</p>
      ) : (
        // As tall as the window leaves room for, and scrolls past that.
        <div className="sb-card-scroll">
          {watcher.events.map((e, i) => (
            <div key={`${e.timestamp}-${i}`} className="sb-row">
              <span className="sb-row-time mono">{e.timestamp.slice(11, 16)}</span>
              <span className="sb-row-kind">{kindLabel(t, e.kind)}</span>
              <span className="sb-row-main">{e.detail}</span>
            </div>
          ))}
        </div>
      )}
    </Card>
  );
}

/** The hotkey action that opens and closes each overlay window. */
const KEY_ACTION: Record<Overlay, string> = {
  status: "status",
  scan: "overlay-scan",
  refinery: "overlay-refinery",
  pools: "overlay-pools",
  gathering: "overlay-gathering",
  orders: "overlay-orders",
  points: "overlay-points",
  beacon: "overlay-beacon",
};

/**
 * The key that works for an action now, if any: the desktop's when it put one
 * on it, otherwise StarBuddy's own once it is registered. A key that is set
 * but refused or held elsewhere is not shown, since pressing it does nothing.
 */
function activeKey(info: HotkeyInfo | null, action: string): string | null {
  if (!info) return null;
  if (info.triggers[action]) return info.triggers[action];
  return info.live.includes(action) ? info.hotkeys[action] ?? null : null;
}

/** The overlay windows, each switched on or off over the game from here, with its key. */
function OverlaysCard() {
  const { t } = useTranslation();
  const [open, setOpen] = useState<Record<Overlay, boolean>>({
    status: false,
    scan: false,
    refinery: false,
    pools: false,
    gathering: false,
    orders: false,
    points: false,
    beacon: false,
  });
  const [error, setError] = useState<string | null>(null);
  const [keys, setKeys] = useState<HotkeyInfo | null>(null);
  useEffect(() => {
    const readKeys = () => invoke<HotkeyInfo>("overlay_hotkey").then(setKeys).catch(() => {});
    readKeys();
    // The desktop answers about the keys in its own time.
    const sub = listen("hotkeys-changed", readKeys).catch(() => null);
    return () => void sub.then((un) => un?.());
  }, []);
  useEffect(() => {
    for (const name of OVERLAYS) {
      invoke<{ open: boolean }>("overlay_prefs", { name })
        .then((p) => setOpen((o) => ({ ...o, [name]: p.open })))
        .catch(() => {});
    }
    const sub = listen<[string, boolean]>("overlay-visibility", (e) => {
      const [name, visible] = e.payload;
      if ((OVERLAYS as readonly string[]).includes(name)) setOpen((o) => ({ ...o, [name]: visible }));
    }).catch(() => null);
    return () => void sub.then((un) => un?.());
  }, []);
  const toggle = async (name: Overlay) => {
    setError(null);
    try {
      const now = await invoke<boolean>("overlay_toggle", { name });
      setOpen((o) => ({ ...o, [name]: now }));
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <Card label={t("home.overlays")}>
      <div className="sb-check-grid">
      {OVERLAYS.map((name) => {
        const key = activeKey(keys, KEY_ACTION[name]);
        return (
          <label key={name} className="sb-check">
            <input type="checkbox" checked={open[name]} onChange={() => void toggle(name)} />
            {t(`home.overlay.${name}`)}
            {key && <kbd className="sb-key">{key}</kbd>}
          </label>
        );
      })}
      </div>
      {activeKey(keys, "overlays") && (
        <div className="sb-card-sub sb-keyline">
          {t("home.overlaysAll")} <kbd className="sb-key">{activeKey(keys, "overlays")}</kbd>
        </div>
      )}
      {error && <p className="error">{error}</p>}
    </Card>
  );
}

/**
 * Home: how the client is doing at a glance — servers, the log watcher and
 * screen reading — with the latest refinery read, what the log has seen,
 * whether org mates see the player's game status, and the overlay windows to
 * pin over the game.
 */
export function Home({
  update,
  updateCheckedAt,
  onCheckUpdate,
  connection,
  onConnection,
  watcher,
  canStart,
  onReadingSettings,
}: {
  update: UpdateCheck | null;
  updateCheckedAt: Date | null;
  onCheckUpdate: () => Promise<UpdateCheck>;
  connection: ConnectionView | null;
  onConnection: (c: ConnectionView) => void;
  watcher: Watcher;
  canStart: boolean;
  /** Settings, opened on its Screen reading tab. */
  onReadingSettings: () => void;
}) {
  return (
    <div className="sb-home">
      <div className="sb-status4">
        <ServersCard />
        <WebsiteBox connection={connection} onConnection={onConnection} />
        <WatcherCard watcher={watcher} canStart={canStart} />
        <ReadingCard onReadingSettings={onReadingSettings} />
        <TelemetryCard />
        <UdiBox />
        <PresenceCard />
        <VersionBox update={update} checkedAt={updateCheckedAt} onCheck={onCheckUpdate} />
      </div>
      <div className="sb-cols sb-home-body">
        <div className="sb-col sb-col-wide">
          <TrackerCard />
          <EventsCard watcher={watcher} />
        </div>
        <div className="sb-col">
          <OverlaysCard />
        </div>
      </div>
    </div>
  );
}
