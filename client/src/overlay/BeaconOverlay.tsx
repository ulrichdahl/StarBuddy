import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { OverlayWindow } from "./OverlayWindow";
import "./beacon.css";

// Steer to a beacon, like a car's satnav, from the position the game prints
// with r_DisplayInfo. The window's own text is English only so far.

/** A beacon as the Rust side tracks it. */
interface Beacon {
  /** The website's id; none for one that was never saved there. */
  id: number | string | null;
  name: string;
  /** The exact SolarSystem zone name: system and shard. */
  shard: string;
  /** The shard's join id (`pub_euw1b_13459838_050`), when it was known. */
  shard_id: string | null;
  /** The name the join screen shows (`leveling_galaxy`), when it was known. */
  shard_name: string | null;
  system: string | null;
  /** The frame its position is in: a planet's (`OOC_…`) or the system's. */
  frame: string;
  pos: [number, number, number];
  location: string | null;
  server: string | null;
  /** Who set it, for org members' beacons. */
  owner: string | null;
  mine: boolean;
}
/** A beacon as the website lists it. */
interface ServerBeacon {
  id: number | string;
  name: string;
  shard: string;
  /** Missing from a website older than the fields. */
  shard_id?: string | null;
  shard_name?: string | null;
  frame: string;
  pos: [number, number, number];
  system: string | null;
  location: string | null;
  server: string | null;
  shared: boolean;
  mine: boolean;
  owner: { id: number; name: string } | null;
}
interface Nav {
  distance: number;
  azimuth: number;
  elevation: number;
  closing: number | null;
  eta: number | null;
  turn: number | null;
  climb: number | null;
  /** `turn` from the ship's compass heading (telemetry, in an atmosphere). */
  compass: boolean;
  /** `turn` from where the camera looks (CamDir, r_DisplayInfo 2). */
  nose: boolean;
  /** The beacon in the camera's axes, metres: right, forward, up. */
  rel: [number, number, number] | null;
  /** On the present course: how close it passes, and in how many seconds. */
  miss: number | null;
  miss_in: number | null;
}
interface Here {
  shard: string;
  shard_id: string | null;
  shard_name: string | null;
  system: string | null;
  frame: string;
  pos: [number, number, number];
  location: string | null;
  server: string | null;
  /** A name for the place, for a new beacon's default name. */
  area: string;
  /** The frame's star map name, when the game has one. */
  place: string | null;
}
interface View {
  status: "off" | "waiting" | "no-text" | "ok" | "";
  age: number | null;
  speed: number | null;
  here: Here | null;
  beacon: Beacon | null;
  nav: Nav | null;
  /** Why there is no way to it: `system` (another system) or `frame` (on a planet you are not near). */
  beacon_elsewhere: "system" | "frame" | null;
  /** The beacon's frame by its star map name (`ArcCorp`, `ARC L2`). */
  beacon_place: string | null;
  /** Tracked, but with a doubt: `shard` (set on another shard). */
  beacon_warning: "shard" | null;
  held: boolean;
  /** The last read had CamDir, so the radar waits only for the planet's turn. */
  cam: boolean;
  /** Which way you face in `here.frame`'s axes: right, forward, up. */
  facing: [V, V, V] | null;
  /** Up, down or dead, from the game's telemetry. */
  life: Life | null;
  lines: string[];
}

type V = [number, number, number];
type Life = "alive" | "downed" | "dead";

/** POST /api/positions: a main-org mate in the same shard and zone. */
interface NearMate {
  id: number;
  handle: string | null;
  /** In the zone's frame, metres. */
  pos: V;
  life: Life | null;
  /** Seconds since they sent it. */
  age: number;
}

/** A mate placed on the radar. */
interface MateMark {
  id: number;
  name: string;
  /** In the camera's axes, metres: right, forward, up. */
  rel: V;
  life: Life | null;
}

const STATUS: Record<string, string> = {
  off: "Screen reading is off. Switch it on in StarBuddy.",
  waiting: "Waiting for the game's picture…",
  "no-text": "No position on screen. Type r_DisplayInfo 2 in the game console, or let StarBuddy add it under Settings › Game install.",
};

function distance(m: number): [string, string] {
  if (m < 1000) return [m.toFixed(0), "m"];
  if (m < 100_000) return [(m / 1000).toFixed(1), "km"];
  if (m < 1e8) return [Math.round(m / 1000).toLocaleString("en"), "km"];
  return [(m / 1e9).toFixed(2), "Gm"];
}

function speed(ms: number): string {
  if (ms < 1000) return `${ms.toFixed(0)} m/s`;
  return `${(ms / 1000).toFixed(1)} km/s`;
}

function duration(s: number): string {
  if (s < 60) return `${Math.round(s)} s`;
  if (s < 3600) return `${Math.round(s / 60)} min`;
  return `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`;
}

/** The one instruction, in words: which way to turn, or to go straight on. */
function instruction(nav: Nav): string {
  if (nav.turn === null) return "Start moving to get a heading";
  const turn = nav.turn;
  const climb = nav.climb ?? 0;
  const parts: string[] = [];
  if (Math.abs(turn) >= 150) parts.push("Turn around");
  else if (Math.abs(turn) >= 5) parts.push(`Turn ${turn > 0 ? "right" : "left"} ${Math.round(Math.abs(turn))}°`);
  const up = nav.nose ? "pitch up" : "up";
  const down = nav.nose ? "pitch down" : "down";
  if (Math.abs(climb) >= 5 && Math.abs(turn) < 150) parts.push(`${climb > 0 ? up : down} ${Math.round(Math.abs(climb))}°`);
  if (parts.length === 0) return "Straight ahead";
  const text = parts.join(", ");
  return text[0].toUpperCase() + text.slice(1);
}

/**
 * The arrow points where the beacon is, seen from behind the ship with the
 * way you are going at the top. The bar beside it shows above or below.
 */
function Arrow({ nav }: { nav: Nav }) {
  const moving = nav.turn !== null;
  const angle = moving ? (nav.turn ?? 0) : nav.azimuth;
  const vertical = moving ? (nav.climb ?? 0) : nav.elevation;
  const y = 70 - (Math.max(-90, Math.min(90, vertical)) / 90) * 58;
  const ahead = moving && Math.abs(angle) < 5;
  return (
    <svg className="bc-arrow" viewBox="0 0 170 140" role="img" aria-label="Direction to the beacon">
      <circle cx="70" cy="70" r="62" className="bc-ring" />
      <g transform={`rotate(${angle} 70 70)`} className={ahead ? "bc-on" : undefined}>
        <polygon points="70,14 98,92 70,76 42,92" className="bc-head" />
      </g>
      <line x1="152" y1="12" x2="152" y2="128" className="bc-ring" />
      <line x1="144" y1="70" x2="160" y2="70" className="bc-tick" />
      <polygon points={`138,${y - 7} 138,${y + 7} 151,${y}`} className="bc-head" />
    </svg>
  );
}

/** The radar's ranges; the beacon past the range sits on the rim. */
const SCALES = [100, 300, 1000, 2500, 5000];
/** Auto range: the smallest that holds the beacon, stepping down only once
 * it is well inside the smaller one, so the disc does not flick to and fro. */
function autoRange(distance: number, now: number): number {
  const fits = SCALES.find((r) => distance <= r) ?? SCALES[SCALES.length - 1];
  if (fits >= now) return fits;
  return distance <= now * 0.25 || distance <= fits * 0.8 ? fits : now;
}
const ARRIVED = 15;
/** How long a mate stays on the radar after the server last sent them, ms. */
const MATE_HOLD = 15_000;

/** The rings inside each range, at round distances. */
const RINGS: Record<number, number[]> = { 100: [50], 300: [100, 200], 1000: [500], 2500: [1000, 2000], 5000: [2500] };

const metres = (m: number) => (m < 1000 ? `${m} m` : `${m / 1000} km`);

/** Where something stands on the radar: on the disc within the range, on
 * the rim at its bearing beyond it. */
function placeOnRadar(rel: V, range: number) {
  const [x0, y0, z0] = rel;
  const flat = Math.hypot(x0, y0);
  const inside = flat <= range;
  const f = Math.min(flat, range) / range;
  const a = Math.atan2(x0, y0);
  const x = RADAR.cx + Math.sin(a) * RADAR.rx * f;
  const y = RADAR.cy - Math.cos(a) * RADAR.ry * f;
  const h = inside ? Math.max(-1, Math.min(1, z0 / range)) * RADAR.lift : 0;
  const elev = Math.round((Math.atan2(Math.abs(z0), flat) * 180) / Math.PI);
  return { inside, x, y, h, up: z0 >= 0, elev, dist: Math.hypot(flat, z0) };
}
const RADAR = { W: 408, H: 230, cx: 204, cy: 118, rx: 180, ry: 66, lift: 78 };

/** A mate: green, red and flashing while down, grey when dead. */
function Mate({ m, range }: { m: MateMark; range: number }) {
  const p = placeOnRadar(m.rel, range);
  const cls = `bc-mate${m.life === "downed" ? " bc-down" : m.life === "dead" ? " bc-dead" : ""}`;
  const label = m.name.length > 10 ? `${m.name.slice(0, 9)}…` : m.name;
  const left = p.x > RADAR.cx;
  return p.inside ? (
    <g className={cls}>
      <ellipse cx={p.x} cy={p.y} rx="5" ry="2" className="bc-foot" />
      <line x1={p.x} y1={p.y} x2={p.x} y2={p.y - p.h} className="bc-stalk" />
      <circle cx={p.x} cy={p.y - p.h} r={m.life === "downed" ? 6 : 4.5} />
      <text x={p.x + (left ? -8 : 8)} y={p.y - p.h - 6} textAnchor={left ? "end" : "start"}>
        {label}
      </text>
    </g>
  ) : (
    <g className={cls}>
      <polygon points={`${p.x - 5},${p.y} ${p.x + 5},${p.y} ${p.x},${p.y + (p.up ? -6 : 6)}`} />
      <text x={p.x + (left ? -8 : 8)} y={p.y + (p.y > RADAR.cy ? 16 : -10)} textAnchor={left ? "end" : "start"}>
        {label}
      </text>
    </g>
  );
}

/**
 * The ship's own radar, as in the cockpit: the disc is the plane you fly in,
 * forward (top) is where you look, and the beacon stands on a stalk above or
 * below it. Past the range it waits on the rim at its bearing, with a
 * chevron for above or below. Mates nearby stand on it too.
 */
function Radar({ rel, mates, range, auto, onRange }: { rel: V | null; mates: MateMark[]; range: number; auto: boolean; onRange: () => void }) {
  const { W, H, cx, cy, rx, ry } = RADAR;
  const p = rel ? placeOnRadar(rel, range) : null;
  const here = p != null && p.dist < ARRIVED;
  return (
    <svg className={`bc-radar${here ? " bc-here" : ""}`} viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Radar: the beacon and mates around you" onClick={onRange}>
      <title>Click to change the range: auto, 100 m, 300 m, 1 km, 2.5 km, 5 km</title>
      <defs>
        <radialGradient id="bc-disc" cx="50%" cy="50%" r="50%">
          <stop offset="0" stopColor="#3cc9f0" stopOpacity=".16" />
          <stop offset="1" stopColor="#3cc9f0" stopOpacity=".02" />
        </radialGradient>
      </defs>
      <ellipse cx={cx} cy={cy} rx={rx} ry={ry} fill="url(#bc-disc)" className="bc-rim" />
      {(RINGS[range] ?? []).map((m) => (
        <g key={m}>
          <ellipse cx={cx} cy={cy} rx={(rx * m) / range} ry={(ry * m) / range} className="bc-ring-in" />
          <text x={cx + (rx * m) / range + 4} y={cy + 4} className="bc-scale">
            {metres(m)}
          </text>
        </g>
      ))}
      <line x1={cx - rx} y1={cy} x2={cx + rx} y2={cy} className="bc-axis" />
      <line x1={cx} y1={cy - ry} x2={cx} y2={cy + ry} className="bc-axis" />
      <text x={cx + rx - 4} y={cy + ry - 4} textAnchor="end" className="bc-scale">
        {auto ? `auto ${metres(range)}` : metres(range)}
      </text>
      <text x={cx} y={cy - ry - 8} textAnchor="middle" className="bc-fwd">NOSE</text>
      <polygon points={`${cx},${cy - 7} ${cx + 6},${cy + 5} ${cx},${cy + 2} ${cx - 6},${cy + 5}`} className="bc-you" />
      {mates.map((m) => (
        <Mate key={m.id} m={m} range={range} />
      ))}
      {rel && p && (p.inside ? (
        <g className="bc-mark">
          <ellipse cx={p.x} cy={p.y} rx="7" ry="2.6" className="bc-foot" />
          <line x1={p.x} y1={p.y} x2={p.x} y2={p.y - p.h} className="bc-stalk" />
          <circle cx={p.x} cy={p.y - p.h} r={here ? 9 : 6} />
          {Math.abs(rel[2]) >= 2 && (
            <text x={p.x + 10} y={p.y - p.h + 4}>{`${rel[2] > 0 ? "+" : "−"}${Math.round(Math.abs(rel[2]))} m`}</text>
          )}
        </g>
      ) : (
        <g className="bc-mark">
          <polygon points={`${p.x - 7},${p.y} ${p.x + 7},${p.y} ${p.x},${p.y + (p.up ? -8 : 8)}`} />
          <path d={`M${p.x - 7} ${p.y + (p.up ? -9 : 9)} L${p.x} ${p.y + (p.up ? -16 : 16)} L${p.x + 7} ${p.y + (p.up ? -9 : 9)}`} className="bc-chev" />
          <text x={p.x + (p.x > cx ? -12 : 12)} y={p.y + (p.y > cy ? 18 : -14)} textAnchor={p.x > cx ? "end" : "start"}>
            {`${p.up ? "above" : "below"} ${p.elev}°`}
          </text>
        </g>
      ))}
    </svg>
  );
}

/** Mates nearby by name and distance, the downed first. */
function MateList({ mates }: { mates: { id: number; name: string; dist: number; life: Life | null }[] }) {
  if (!mates.length) return null;
  const order = (l: Life | null) => (l === "downed" ? 0 : l === "dead" ? 2 : 1);
  return (
    <div className="bc-mates">
      {[...mates]
        .sort((a, b) => order(a.life) - order(b.life) || a.dist - b.dist)
        .map((m) => (
          <span key={m.id} className={m.life === "downed" ? "bc-mate-down" : m.life === "dead" ? "ov-dim" : "bc-mate-up"}>
            {m.name}
            {m.life === "downed" ? " down" : m.life === "dead" ? " dead" : ""} · {distance(m.dist).join(" ")}
          </span>
        ))}
    </div>
  );
}

/** Under the distance: the near miss on the present course, or which way it goes. */
function course(nav: Nav): string {
  if (nav.distance < ARRIVED) return "Within 15 m. Look around.";
  if (nav.miss != null && nav.miss_in != null) {
    const t = nav.miss_in < 60 ? `${Math.round(nav.miss_in)} s` : `${Math.round(nav.miss_in / 60)} min`;
    return `On this course you pass ${Math.round(nav.miss)} m from it in ${t}`;
  }
  if (nav.closing != null && nav.closing < -0.5) return "Moving away";
  return "\u00a0";
}

const fromServer = (b: ServerBeacon): Beacon => ({
  id: b.id,
  name: b.name,
  shard: b.shard,
  shard_id: b.shard_id ?? null,
  shard_name: b.shard_name ?? null,
  system: b.system,
  frame: b.frame,
  pos: b.pos,
  location: b.location,
  server: b.server,
  owner: b.mine ? null : (b.owner?.name ?? null),
  mine: b.mine,
});

interface ShardNames {
  shard_id?: string | null;
  shard_name?: string | null;
}

/** `leveling_galaxy · EUW1B 050`: the name, and the region and number of `pub_euw1b_13459838_050`. */
function shardLabel(s: ShardNames): string {
  const m = /^[a-z]+_([a-z0-9]+)_\d+_(\d+)$/i.exec(s.shard_id ?? "");
  return [s.shard_name, m ? `${m[1].toUpperCase()} ${m[2]}` : s.shard_id].filter(Boolean).join(" · ");
}

/** `Area18` → `Area18 #3` when #1 and #2 are taken. */
function nextName(area: string, taken: string[]): string {
  const used = new Set(taken);
  for (let n = 1; ; n++) {
    const name = `${area} #${n}`;
    if (!used.has(name)) return name;
  }
}

const planetOf = (frame: string) => (frame.startsWith("OOC_") ? frame.replace(/^OOC_[A-Za-z]+_?\d*[a-z]?_?/, "") || frame : null);

/**
 * The player's own beacons: rename, share with the org or stop sharing, and
 * delete. Org mates' beacons are theirs to change; import and export are on
 * the website.
 */
function Manage({
  mine,
  shardOf,
  trackedId,
  onChanged,
  onTracked,
}: {
  mine: ServerBeacon[];
  shardOf: (b: ServerBeacon) => ShardNames;
  trackedId: string | null;
  onChanged: () => void;
  onTracked: (b: ServerBeacon | null) => void;
}) {
  const [editing, setEditing] = useState<{ id: string; name: string } | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const patch = async (b: ServerBeacon, body: { name?: string; shared?: boolean }) => {
    setError(null);
    setBusy(String(b.id));
    try {
      const r = await invoke<{ data: ServerBeacon }>("server_api", { method: "PATCH", path: `/api/beacons/${b.id}`, body });
      if (String(b.id) === trackedId) onTracked(r.data);
      onChanged();
    } catch (e) {
      setError(String(e));
    }
    setBusy(null);
  };
  const remove = async (b: ServerBeacon) => {
    setError(null);
    setBusy(String(b.id));
    try {
      await invoke("server_api", { method: "DELETE", path: `/api/beacons/${b.id}` });
      if (String(b.id) === trackedId) onTracked(null);
      onChanged();
    } catch (e) {
      setError(String(e));
    }
    setConfirm(null);
    setBusy(null);
  };

  if (mine.length === 0) return <p className="ov-p ov-dim">You have no beacons saved on the website yet.</p>;
  return (
    <div className="bc-manage">
      <p className="ov-p ov-dim">Click a name to rename it.</p>
      {mine.map((b) => {
        const id = String(b.id);
        const edit = editing?.id === id ? editing : null;
        const on = shardOf(b);
        return (
          <div key={id} className="bc-row">
            {edit ? (
              <form
                className="bc-rename"
                onSubmit={(e) => {
                  e.preventDefault();
                  const name = edit.name.trim();
                  setEditing(null);
                  if (name && name !== b.name) void patch(b, { name });
                }}
              >
                <input
                  autoFocus
                  value={edit.name}
                  maxLength={80}
                  aria-label="New name"
                  onChange={(e) => setEditing({ id, name: e.target.value })}
                  onKeyDown={(e) => e.key === "Escape" && setEditing(null)}
                />
                <button type="submit" className="ov-primary">
                  Save
                </button>
              </form>
            ) : (
              <button type="button" className="bc-name" title="Rename" onClick={() => setEditing({ id, name: b.name })}>
                {b.name}
              </button>
            )}
            {!edit && shardLabel(on) && (
              <span className="mono ov-dim bc-shard" title={on.shard_id ?? undefined}>
                {shardLabel(on)}
              </span>
            )}
            <label className="bc-check" title="Org mates can steer to it">
              <input type="checkbox" checked={b.shared} disabled={busy === id} onChange={(e) => void patch(b, { shared: e.target.checked })} />
              Shared
            </label>
            {confirm === id ? (
              <button type="button" className="bc-del" disabled={busy === id} onClick={() => void remove(b)}>
                Delete?
              </button>
            ) : (
              <button type="button" className="bc-x" aria-label={`Delete ${b.name}`} title="Delete" onClick={() => setConfirm(id)}>
                <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3" />
                </svg>
              </button>
            )}
          </div>
        );
      })}
      {error && <p className="ov-p ov-err">{error}</p>}
    </div>
  );
}

export function BeaconOverlay() {
  const [view, setView] = useState<View | null>(null);
  const [list, setList] = useState<ServerBeacon[] | null>(null);
  const [offline, setOffline] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<{ name: string; shared: boolean } | null>(null);
  const [details, setDetails] = useState(false);
  const [managing, setManaging] = useState(false);
  // The radar's range: auto (-1) or one of SCALES, remembered on this machine.
  const [scale, setScale] = useState(() => {
    try {
      const v = localStorage.getItem("bc-range");
      const n = v === null ? -1 : Number(v);
      return n >= -1 && n < SCALES.length ? n : -1;
    } catch {
      return -1;
    }
  });
  const nextScale = () =>
    setScale((n) => {
      const next = n + 1 >= SCALES.length ? -1 : n + 1;
      try {
        localStorage.setItem("bc-range", String(next));
      } catch {
        /* a convenience only */
      }
      return next;
    });
  const autoNow = useRef(SCALES[SCALES.length - 1]);
  const reportedShard = useRef<string | null>(null);

  // Sharing the position with org mates in the same zone, remembered on this
  // machine. Only while on: send where we are, get theirs back; every second
  // while one is near, every five otherwise.
  const [share, setShare] = useState(() => {
    try {
      return localStorage.getItem("bc-share") === "1";
    } catch {
      return false;
    }
  });
  const [near, setNear] = useState<{ zone: string; mates: NearMate[] }>({ zone: "", mates: [] });
  const viewNow = useRef<View | null>(null);
  const seen = useRef(new Map<number, { mate: NearMate; zone: string; at: number }>());
  viewNow.current = view;
  useEffect(() => {
    if (!share) return;
    let live = true;
    let timer = 0;
    const tick = async () => {
      const v = viewNow.current;
      const h = v?.here;
      let next = 5000;
      // The last good position, while it is under ten seconds old: one
      // misread or held read must not take us off our mates' radar.
      if (h && (v?.age ?? 99) <= 10) {
        try {
          const r = await invoke<{ mates: NearMate[] }>("server_api", {
            method: "POST",
            path: "/api/positions",
            body: { shard: h.shard, zone: h.frame, pos: h.pos, life: v?.life ?? null },
          });
          if (!live) return;
          // A mate stays for a while after the last answer that had them:
          // their own reads drop out now and then too.
          const at = Date.now();
          for (const m of r.mates) seen.current.set(m.id, { mate: m, zone: h.frame, at });
          for (const [id, s] of seen.current) if (at - s.at > MATE_HOLD || s.zone !== h.frame) seen.current.delete(id);
          const mates = [...seen.current.values()].map((s) => s.mate);
          setNear({ zone: h.frame, mates });
          if (mates.length) next = 1000;
        } catch {
          /* offline a moment: keep what we have */
        }
      }
      if (live) timer = window.setTimeout(tick, next);
    };
    void tick();
    return () => {
      live = false;
      window.clearTimeout(timer);
      seen.current.clear();
      setNear({ zone: "", mates: [] });
      invoke("server_api", { method: "DELETE", path: "/api/positions" }).catch(() => {});
    };
  }, [share]);
  const toggleShare = (on: boolean) => {
    setShare(on);
    try {
      localStorage.setItem("bc-share", on ? "1" : "0");
    } catch {
      /* a convenience only */
    }
  };

  // A mate going down flashes the radar red.
  const lives = useRef<Record<number, Life | null>>({});
  const [alarm, setAlarm] = useState(0);
  useEffect(() => {
    let down = false;
    for (const m of near.mates) {
      if (m.life === "downed" && lives.current[m.id] !== "downed") down = true;
      lives.current[m.id] = m.life;
    }
    if (down) setAlarm((a) => a + 1);
  }, [near]);

  // Only the newest request may set the list: an answer from before a beacon
  // was saved does not have it, and would make it look deleted.
  const loads = useRef(0);
  const load = useCallback(() => {
    const n = ++loads.current;
    invoke<{ data: ServerBeacon[] }>("server_api", { method: "GET", path: "/api/beacons" })
      .then((r) => {
        if (n !== loads.current) return;
        setList(r.data);
        setOffline(false);
      })
      .catch(() => {
        if (n === loads.current) setOffline(true);
      });
  }, []);

  useEffect(() => {
    invoke<View>("location_view").then(setView).catch(() => {});
    load();
    const subs = [
      listen<View>("location-view", (e) => setView(e.payload)),
      // The "set beacon" hotkey: save at once, with the default name.
      listen("location-set-request", () => setRequest((n) => n + 1)),
    ];
    // Often enough that a mate's new, changed or deleted beacon shows soon.
    const every = window.setInterval(load, 15_000);
    return () => {
      window.clearInterval(every);
      subs.forEach((s) => void s.then((un) => un()).catch(() => {}));
    };
  }, [load]);

  // Tell the website which shard we are on, so an import there can warn.
  const shard = view?.here?.shard ?? null;
  const shardId = view?.here?.shard_id ?? null;
  const shardName = view?.here?.shard_name ?? null;
  useEffect(() => {
    const now = `${shard} ${shardId} ${shardName}`;
    if (!shard || now === reportedShard.current) return;
    reportedShard.current = now;
    invoke("server_api", { method: "PUT", path: "/api/me/shard", body: { shard, id: shardId, name: shardName } }).catch(() => {});
  }, [shard, shardId, shardName]);

  const here = view?.here ?? null;
  const stale = view?.age != null && view.age > 3;
  const beacon = view?.beacon ?? null;
  const nav = view?.nav ?? null;
  // Mates in this zone, from where they last said they were.
  const facing = view?.facing ?? null;
  const nearby = here && near.zone === here.frame
    ? near.mates.map((m) => {
        const d: V = [m.pos[0] - here.pos[0], m.pos[1] - here.pos[1], m.pos[2] - here.pos[2]];
        const rel = facing ? (facing.map((ax) => ax[0] * d[0] + ax[1] * d[1] + ax[2] * d[2]) as V) : null;
        return { id: m.id, name: m.handle ?? "?", life: m.life, dist: Math.hypot(...d), rel };
      })
    : [];
  const marks: MateMark[] = nearby.flatMap((m) => (m.rel ? [{ id: m.id, name: m.name, rel: m.rel, life: m.life }] : []));
  const anyDown = nearby.some((m) => m.life === "downed");
  // Auto range: the beacon when steering to one, else the farthest mate.
  const autoTo = nav?.rel ? nav.distance : Math.max(0, ...nearby.map((m) => m.dist));
  const range = scale < 0 ? (autoNow.current = autoRange(autoTo, autoNow.current)) : SCALES[scale];
  const mine = (list ?? []).filter((b) => b.mine);
  const org = (list ?? []).filter((b) => !b.mine);

  const track = (b: Beacon | null) => {
    setError(null);
    setGone(null);
    invoke<View>("location_track", { beacon: b })
      .then(setView)
      .catch((e) => setError(String(e)));
  };

  // The tracked beacon as the website has it now: gone when its owner deleted
  // it (or stopped sharing it), the new name or place when they changed it.
  const [gone, setGone] = useState<string | null>(null);
  useEffect(() => {
    if (!list || beacon?.id == null) return;
    const now = list.find((b) => b.id === beacon.id);
    if (!now) {
      const name = beacon.name;
      invoke<View>("location_track", { beacon: null })
        .then((v) => {
          setView(v);
          setGone(`"${name}" was deleted by its owner, or is no longer shared.`);
        })
        .catch(() => {});
      return;
    }
    const fresh = fromServer(now);
    if (fresh.name !== beacon.name || fresh.shard_id !== (beacon.shard_id ?? null) || fresh.shard_name !== (beacon.shard_name ?? null) || fresh.frame !== beacon.frame || fresh.pos.some((v, i) => v !== beacon.pos[i])) {
      invoke<View>("location_track", { beacon: fresh }).then(setView).catch(() => {});
    }
  }, [list, beacon]);

  const save = useCallback(
    async (name: string, shared: boolean) => {
      setError(null);
      setGone(null);
      if (!here) return;
      const body = {
        name: name.trim() || here.area,
        shard: here.shard,
        shard_id: here.shard_id,
        shard_name: here.shard_name,
        frame: here.frame,
        pos: here.pos,
        system: here.system,
        location: here.location,
        server: here.server,
        shared,
      };
      let saved: Beacon;
      try {
        const r = await invoke<{ data: ServerBeacon }>("server_api", { method: "POST", path: "/api/beacons", body });
        saved = fromServer(r.data);
        // In the list before it is tracked, or it looks deleted until the
        // reload answers. The reload also outdates any request under way.
        setList((l) => [r.data, ...(l ?? []).filter((b) => b.id !== r.data.id)]);
        load();
      } catch {
        // Not paired or offline: track it here only.
        saved = { ...body, id: null, owner: null, mine: true };
        setError("Not saved on the website (offline or not signed in): tracked here only.");
      }
      setDraft(null);
      invoke<View>("location_track", { beacon: saved }).then(setView).catch((e) => setError(String(e)));
    },
    [here, load],
  );

  // The hotkey asks for a beacon with the default name.
  const [request, setRequest] = useState(0);
  useEffect(() => {
    if (request > 0 && here && !stale) void save(nextName(here.area, mine.map((b) => b.name)), false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [request]);

  const startDraft = () => {
    if (!here) return;
    setDraft({ name: nextName(here.area, mine.map((b) => b.name)), shared: false });
  };

  const choose = (value: string) => {
    if (value === "") return track(null);
    const b = list?.find((x) => String(x.id) === value);
    if (b) track(fromServer(b));
  };

  const message = view && view.status !== "ok" ? STATUS[view.status] : null;
  const [dist, unit] = nav ? distance(nav.distance) : ["—", ""];
  const selected = beacon?.id != null ? String(beacon.id) : beacon ? "local" : "";

  let warning: string | null = null;
  if (beacon && view?.beacon_elsewhere === "system") warning = `${beacon.name} is in ${beacon.system ?? "another system"}.`;
  else if (beacon && view?.beacon_elsewhere === "frame") {
    // The star map's name, so it can be found there: ARC L2, ArcCorp.
    const place = view.beacon_place ?? planetOf(beacon.frame);
    warning = place
      ? `${beacon.name} is ${/ L\d+$/.test(place) ? "at" : "on"} ${place}. Fly there to get directions.`
      : `${beacon.name} is on a planet you are not near. Fly there to get directions.`;
  }
  // What is not known of a beacon's shard, from this one when it is the same.
  const shardOf = (b: ShardNames & { shard: string }): ShardNames => {
    const same = here && b.shard === here.shard ? here : null;
    return { shard_id: b.shard_id ?? same?.shard_id, shard_name: b.shard_name ?? same?.shard_name };
  };
  const beaconShard = beacon && shardOf(beacon);
  const shardNote =
    beacon && view?.beacon_warning === "shard"
      ? "Set on another shard: the spot is the same, but what was left there may not be."
      : null;

  return (
    <OverlayWindow
      name="beacon"
      displayName="Beacon"
      accent={anyDown ? "ov-accent-down" : nav ? (shardNote ? "ov-accent-notice" : "ov-accent-ok") : "ov-accent-none"}
      eyebrow="Beacon"
      title={beacon?.name ?? "No beacon"}
      firstBox={
        nav?.rel ? (
          <div key={alarm} className={`bc-radar-box${alarm ? " bc-alarm" : ""}`}>
            <Radar rel={nav.rel} mates={marks} range={range} auto={scale < 0} onRange={nextScale} />
            <MateList mates={nearby} />
            <div className="bc-readout bc-under">
              <div className="bc-dist">
                <span>{dist}</span>
                <small>{unit}</small>
              </div>
              <div className="bc-instr">{nav.distance < ARRIVED ? "You are there" : instruction(nav)}</div>
              <div className="bc-eta ov-dim">{course(nav)}</div>
            </div>
          </div>
        ) : marks.length > 0 || (nearby.length > 0 && !nav) ? (
          <div key={alarm} className={`bc-radar-box${alarm ? " bc-alarm" : ""}`}>
            {marks.length > 0 ? (
              <Radar rel={null} mates={marks} range={range} auto={scale < 0} onRange={nextScale} />
            ) : (
              <div className="ov-box ov-dim">Which way you face is unknown: r_DisplayInfo 2 shows it</div>
            )}
            <MateList mates={nearby} />
          </div>
        ) : nav?.compass ? (
          <div className="bc-gps">
            <Arrow nav={nav} />
            <div className="bc-readout">
              <div className="bc-dist">
                <span>{dist}</span>
                <small>{unit}</small>
              </div>
              <div className="bc-instr">{instruction(nav)}</div>
              <div className="bc-eta ov-dim">
                {nav.eta != null ? `Arrive in ${duration(nav.eta)}` : nav.closing != null && nav.closing < 0 ? "Moving away" : "\u00a0"}
              </div>
            </div>
          </div>
        ) : nav ? (
          <div className="bc-readout bc-under">
            <div className="bc-dist">
              <span>{dist}</span>
              <small>{unit}</small>
            </div>
            <div className="bc-instr">
              {view?.cam
                ? `Learning how ${view.here?.place ?? "this planet"} turns: about a minute here`
                : "Which way you face is unknown: r_DisplayInfo 2 shows it"}
            </div>
            <div className="bc-eta ov-dim">{course(nav)}</div>
          </div>
        ) : (
          <div className="ov-box">
            <span>{message ?? warning ?? (beacon ? "Waiting for a position…" : "Pick a beacon or set one here.")}</span>
          </div>
        )
      }
      strip={
        <>
          <span className="ov-strip-item">{beacon?.name ?? "No beacon"}</span>
          {nav && <span className="ov-strip-item mono">{`${dist} ${unit}`}</span>}
          {nav?.eta != null && <span className="ov-strip-item mono">{duration(nav.eta)}</span>}
        </>
      }
    >
      {shardNote && <p className="ov-p ov-warn">{shardNote}</p>}
      {stale && view?.status === "ok" && <p className="ov-p ov-dim">Position lost {Math.round(view.age ?? 0)} s ago.</p>}

      {beaconShard && shardLabel(beaconShard) && (
        <div className="bc-status ov-dim" title={beaconShard.shard_id ?? undefined}>
          <span>Beacon's shard</span>
          <span className="mono">{shardLabel(beaconShard)}</span>
        </div>
      )}
      {here && shardLabel(here) && (
        <div className="bc-status ov-dim" title={here.shard_id ?? undefined}>
          <span>Your shard</span>
          <span className="mono">{shardLabel(here)}</span>
        </div>
      )}
      <div className="bc-status ov-dim">
        <span>{here ? here.area : "—"}</span>
        <span className="mono">{view?.speed != null ? speed(view.speed) : ""}</span>
      </div>
      <label className="bc-check bc-share" title="Org mates who share theirs too show on the radar while you are in the same zone. Nothing is kept.">
        <input type="checkbox" checked={share} onChange={(e) => toggleShare(e.target.checked)} />
        Share my position with org mates in the same zone
      </label>

      {draft ? (
        <form
          className="bc-draft"
          onSubmit={(e) => {
            e.preventDefault();
            void save(draft.name, draft.shared);
          }}
        >
          <input
            autoFocus
            value={draft.name}
            maxLength={80}
            onChange={(e) => setDraft({ ...draft, name: e.target.value })}
            aria-label="Beacon name"
          />
          <label className="bc-check">
            <input type="checkbox" checked={draft.shared} onChange={(e) => setDraft({ ...draft, shared: e.target.checked })} />
            Share with my org
          </label>
          <div className="ov-actions">
            <button type="submit" className="ov-primary" disabled={!here || stale}>
              Save beacon
            </button>
            <button type="button" onClick={() => setDraft(null)}>
              Cancel
            </button>
          </div>
        </form>
      ) : (
        <div className="ov-actions bc-pick">
          <select value={selected} onChange={(e) => choose(e.target.value)} aria-label="Beacon to steer to">
            <option value="">No beacon</option>
            {selected === "local" && beacon && <option value="local">{beacon.name}</option>}
            {mine.length > 0 && (
              <optgroup label="Mine">
                {mine.map((b) => (
                  <option key={b.id} value={String(b.id)}>
                    {b.name}
                  </option>
                ))}
              </optgroup>
            )}
            {org.length > 0 && (
              <optgroup label="Org">
                {org.map((b) => (
                  <option key={b.id} value={String(b.id)}>
                    {b.name} · {b.owner?.name ?? "?"}
                  </option>
                ))}
              </optgroup>
            )}
          </select>
          <button type="button" className="ov-primary" disabled={!here || stale} onClick={startDraft}>
            Set beacon here
          </button>
        </div>
      )}
      {gone && <p className="ov-p ov-warn">{gone}</p>}
      {offline && <p className="ov-p ov-dim">Not connected to the website: only beacons set here can be used.</p>}
      {error && <p className="ov-p ov-err">{error}</p>}

      {managing && list && (
        <Manage
          mine={mine}
          shardOf={shardOf}
          trackedId={beacon?.id != null ? String(beacon.id) : null}
          onChanged={load}
          onTracked={(b) => track(b ? fromServer(b) : null)}
        />
      )}

      <div className="bc-links">
        {list && (
          <button type="button" className="bc-more ov-dim" onClick={() => setManaging((m) => !m)}>
            {managing ? "Done" : "My beacons"}
          </button>
        )}
        <button type="button" className="bc-more ov-dim" onClick={() => setDetails((d) => !d)}>
          {details ? "Hide details" : "Details"}
        </button>
      </div>
      {details && view && (
        <pre className="bc-raw">
          {here && `${here.shard_id ?? "shard unknown"}\n${here.shard} · ${here.frame}\n${here.pos.map((v) => v.toFixed(0)).join(" ")} m\n${here.server ?? ""}\n`}
          {beacon && `beacon ${beaconShard?.shard_id ?? "shard unknown"}\n${beacon.shard} · ${beacon.frame}${beacon.owner ? ` · by ${beacon.owner}` : ""}\n`}
          {view.held && "holding: last readings did not add up\n"}
          {view.lines.join("\n")}
        </pre>
      )}
    </OverlayWindow>
  );
}
