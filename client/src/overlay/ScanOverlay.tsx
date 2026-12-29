import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { OverlayWindow } from "./OverlayWindow";
import { listenFailed } from "../listen";
import type { Reading } from "../main-window/types";

/** One ledger row: a mineral's band in the rock. */
interface SigRow {
  name: string;
  dominant: boolean;
  share: [number, number] | null;
  rarity: string | null;
  resistance: number | null;
  instability: number | null;
  qualities: number[];
}

interface SigOre {
  name: string;
  signature: number;
  rarity: string | null;
  resistance: number | null;
}

/** One reading of a signature: a mineral (kind "ship") or a size-only kind (debris, fps, roc). */
interface SigMatch {
  name: string;
  kind: "ship" | "debris" | "fps" | "roc" | string;
  count: number;
  signature: number;
  exact: boolean;
  delta: number;
  ore: SigOre | null;
  rows: SigRow[];
}

interface LiveReading {
  at: number;
  signature: number | null;
  matches: SigMatch[];
}

interface ScanStatus {
  /** `error`, or something with nothing to say (`idle`). */
  phase: string;
  detail: string;
}

/**
 * Scan v2, design A "Ledger": the mineral (or debris/deposit kind) is the
 * title with the cluster count in grey after it; a rarity row sits above
 * the ledger, which has one row per composition band. The signature
 * itself only appears in the footer.
 */
export function ScanOverlay() {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<ScanStatus>({ phase: "idle", detail: "" });
  const [live, setLive] = useState(false);
  const [reading, setReading] = useState<LiveReading | null>(null);
  // Screen capture, which everything here reads through. Opening the window
  // switches it and the live scan on; when that cannot happen the setup card
  // says why and offers the one step that fixes it.
  const [screen, setScreen] = useState<Reading | null>(null);
  const [gameWindows, setGameWindows] = useState<string[]>([]);
  const [pick, setPick] = useState("");
  const [starting, setStarting] = useState(false);

  useEffect(() => {
    const failed = listenFailed((detail) => setStatus({ phase: "error", detail }));
    invoke<boolean>("scan_live_running").then(setLive).catch(() => {});
    invoke<Reading>("screen_reading").then(setScreen).catch(() => {});
    const subs = [
      listen<ScanStatus>("scan-status", (e) => setStatus(e.payload)).catch(failed),
      listen<boolean>("scan-live-state", (e) => setLive(e.payload)).catch(failed),
      listen<Reading>("screen-reading", (e) => setScreen(e.payload)).catch(failed),
      listen<LiveReading>("scan-live", (e) => {
        // Keep the last reading that had a signature; a frame without one
        // (badge moved out, HUD hidden) must not blank the window.
        if (e.payload.signature !== null) {
          setReading(e.payload);
          // A reading after a capture error clears the error state — the
          // accent must follow the reading, not a stale failure.
          setStatus((s) => (s.phase === "error" ? { phase: "idle", detail: "" } : s));
        }
      }).catch(failed),
    ];
    return () => {
      subs.forEach((p) => p.then((un) => un()));
    };
  }, []);

  // A refusal (reading not on) says what to do about it, so
  // it goes where the scan's own errors go rather than being swallowed.
  const showError = (e: unknown) => setStatus({ phase: "error", detail: String(e) });
  const toggleLive = () => void invoke<boolean>("scan_live_toggle").then(setLive).catch(showError);

  // Windows: the game is picked from a list drawn here; elsewhere the
  // desktop's own dialog asks when capture starts.
  const needsSetup = screen !== null && !screen.on;
  const picks = needsSetup && screen.picks_from_list && !screen.source;
  const listWindows = () =>
    invoke<string[]>("screen_reading_windows")
      .then(setGameWindows)
      .catch(() => setGameWindows([]));
  useEffect(() => {
    if (picks) void listWindows();
  }, [picks]);
  const start = () => {
    if (starting) return;
    setStarting(true);
    invoke<boolean>("scan_start", { window: pick || null })
      .then(setLive)
      .catch(() => {})
      .finally(() => setStarting(false));
  };

  const failure = status.phase === "error" ? t("overlay.scan.phase.error", { detail: status.detail }) : null;

  const fmt = (n: number) => n.toLocaleString(i18n.language);
  const range = (r: [number, number]) => `${fmt(r[0])}–${fmt(r[1])}%`;
  const kindName = (m: SigMatch) => (m.kind === "ship" ? m.name : t(`overlay.scan.match.${m.kind === "fps" || m.kind === "roc" || m.kind === "debris" ? m.kind : "fps"}`));
  const hard = (r: number) => r >= 0.5;
  const resist = (r: number) => (
    <span className={`ov-res ${hard(r) ? "hard" : "easy"}`}>
      {t(hard(r) ? "overlay.scan.match.hard" : "overlay.scan.match.easy")} · {r.toFixed(2)}
    </span>
  );
  const qband = (qs: number[]) =>
    qs.length > 0 ? t("overlay.scan.qualityBand", { from: fmt(Math.min(...qs)), to: fmt(Math.max(...qs)) }) : "—";

  // The live scan's last reading, which stays when the scan is switched off.
  const sig = reading?.signature ?? null;
  const matches: SigMatch[] = reading?.matches ?? [];
  const best = matches[0] ?? null;
  const others = matches.slice(1);
  const atText = reading ? new Date(reading.at).toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit", second: "2-digit" }) : null;
  const dominant = best?.rows.find((r) => r.dominant) ?? null;

  // Title: the mineral / kind, then the count in grey at the same size.
  const title =
    best !== null ? (
      <span className="ov-mineral">
        {kindName(best)}
        {best.count > 1 && <span className="ov-cnt">× {best.count}</span>}
      </span>
    ) : sig !== null ? (
      t("overlay.scan.match.unknown")
    ) : live ? (
      t("overlay.scan.waiting")
    ) : (
      t("overlay.scan.title")
    );
  // What to do next, while there is nothing to show.
  const hint = t(live ? "overlay.scan.liveWaiting" : "overlay.scan.idle");
  const liveButton = (
    <button type="button" className={`ov-btn${live ? " on" : ""}`} onClick={toggleLive}>
      {live ? t("overlay.scan.liveOn") : t("overlay.scan.liveOff")}
    </button>
  );

  // The row above the ledger: rarity chip, raw signature, resistance.
  const rarityRow =
    best !== null ? (
      <>
        {dominant?.rarity && <span className={`ov-chip ov-rarity ov-rarity-${dominant.rarity}`}>{t(`overlay.scan.rarity.${dominant.rarity}`, dominant.rarity)}</span>}
        {sig !== null && (
          <span className="ov-sigchip">
            <span className="ov-sigdot" />
            <span className="mono">{fmt(sig)}</span>
          </span>
        )}
        {!best.exact && (
          <span className="ov-dim">
            ≈ {t("overlay.scan.match.approx")} ({best.delta > 0 ? "+" : ""}
            {fmt(best.delta)})
          </span>
        )}
        {dominant?.resistance !== null && dominant?.resistance !== undefined && (
          <>
            <span className="push lbl">{t("overlay.scan.match.resistance")}</span>
            {resist(dominant.resistance)}
          </>
        )}
        {best.kind !== "ship" && <span className="ov-dim">{t("overlay.scan.match.groundHint")}</span>}
      </>
    ) : null;

  const startButton = (
    <button type="button" className="ov-btn on" onClick={start} disabled={starting || !screen?.available || (picks && !pick)}>
      {t("overlay.scan.setup.start")}
    </button>
  );
  const setupStep = !screen?.available
    ? t("overlay.scan.setup.unsupported")
    : picks
      ? t("overlay.scan.setup.pickWindow")
      : screen.picks_from_list
        ? t("overlay.scan.setup.restart")
        : t("overlay.scan.setup.portal");
  const setupCard = (
    <div className="ov-setup">
      <p className="ov-p">{setupStep}</p>
      {screen?.available && (
        <div className="ov-row ov-setup-row">
          {picks && (
            <select className="ov-select" value={pick} onChange={(e) => setPick(e.target.value)} onMouseDown={() => void listWindows()}>
              <option value="">{t("overlay.readingPick")}</option>
              {gameWindows.map((w) => (
                <option key={w} value={w}>
                  {w}
                </option>
              ))}
            </select>
          )}
          {startButton}
        </div>
      )}
      {screen?.error && <p className="ov-p ov-err">{screen.error}</p>}
    </div>
  );

  if (needsSetup) {
    return (
      <OverlayWindow
        name="scan"
        displayName={t("overlay.scan.windowName")}
        accent="ov-accent-none"
        eyebrow={t("overlay.scan.eyebrow")}
        title={t("overlay.scan.setup.title")}
        firstBox={<div className="ov-box">{setupCard}</div>}
        strip={
          <>
            <span className="ov-muted ov-strip-item">{t("overlay.scan.setup.title")}</span>
            {!picks && <span className="ov-strip-item">{startButton}</span>}
          </>
        }
      >
        {null}
      </OverlayWindow>
    );
  }

  return (
    <OverlayWindow
      name="scan"
      displayName={t("overlay.scan.windowName")}
      accent={status.phase === "error" ? "ov-accent-down" : sig !== null ? "ov-accent-ok" : "ov-accent-none"}
      eyebrow={live ? `${t("overlay.scan.eyebrow")} · ${t("overlay.scan.live")}` : t("overlay.scan.eyebrow")}
      title={title}
      firstBox={
        <div className={`ov-box${sig !== null ? " acc" : ""}`}>
          {rarityRow !== null ? (
            <div className="ov-rar" style={{ flex: 1 }}>
              {rarityRow}
            </div>
          ) : sig !== null ? (
            <>
              <span className="lbl">{t("overlay.scan.sigLabel")}</span>
              <span className="mono big">{fmt(sig)}</span>
              <span className="push">{liveButton}</span>
            </>
          ) : (
            <>
              <span>{failure ?? hint}</span>
              <span className="push">{liveButton}</span>
            </>
          )}
        </div>
      }
      strip={
        <>
          {best !== null && (
            <span className="ov-strip-item ov-mineral">
              {kindName(best)}
              {best.count > 1 && <span className="ov-cnt">× {best.count}</span>}
            </span>
          )}
          {dominant?.rarity && <span className={`ov-strip-item ov-chip ov-rarity ov-rarity-${dominant.rarity}`}>{t(`overlay.scan.rarity.${dominant.rarity}`, dominant.rarity)}</span>}
          {best === null && sig !== null && <span className="mono ov-count ov-strip-item">{fmt(sig)}</span>}
          <span className="ov-muted ov-strip-item">{failure ?? (sig === null ? hint : "")}</span>
          <span className="ov-strip-item">{liveButton}</span>
        </>
      }
    >
      {screen?.border_refused && <p className="ov-p ov-dim">{t("overlay.scan.setup.border")}</p>}
      {best !== null && best.rows.length > 0 && (
        <table className="ov-cand">
          <thead>
            <tr>
              <th>{t("overlay.scan.match.colMineral")}</th>
              <th>{t("overlay.scan.match.colShare")}</th>
              <th>{t("overlay.scan.match.colResist")}</th>
              <th>{t("overlay.scan.match.colQuality")}</th>
            </tr>
          </thead>
          <tbody>
            {best.rows.map((r, i) => {
              // The same mineral again = another composition band of it.
              const band = best.rows.slice(0, i).filter((p) => p.name === r.name).length;
              return (
                <tr key={i} className={r.dominant ? "best" : ""}>
                  <td className="min">
                    <span className={`rdot ${r.rarity ? `ov-rarity-${r.rarity}` : ""}`} />
                    {r.name}
                    {band > 0 && <span className="band">{t("overlay.scan.match.band", { n: band + 1 })}</span>}
                  </td>
                  <td className="mono">{r.share ? range(r.share) : "—"}</td>
                  <td>{r.resistance !== null ? resist(r.resistance) : "—"}</td>
                  <td className="mono ov-q">{qband(r.qualities)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
      {others.length > 0 && (
        <div className="ov-chips">
          <span className="lbl" style={{ alignSelf: "center" }}>
            {t("overlay.scan.match.alternatives")}
          </span>
          {others.map((m, i) => (
            <span key={i} className="ov-chip" title={fmt(m.signature * m.count)}>
              {kindName(m)}
              {m.count > 1 ? ` × ${m.count}` : ""}
            </span>
          ))}
        </div>
      )}
      {sig !== null && (
        <div className="ov-foot">
          <span className="mono">{fmt(sig)}</span>
          {atText && <span className="mono">{atText}</span>}
          {/* The first box has the live button, but for a mineral's rarity row. */}
          {rarityRow !== null && <span className="push">{liveButton}</span>}
        </div>
      )}
    </OverlayWindow>
  );
}
