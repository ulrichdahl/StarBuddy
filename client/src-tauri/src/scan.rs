//! Scan v1 — capture the game screen, find the signature badge, read it.
//!
//! In scan mode the game shows a pinged contact's radar signature as a
//! small badge (pin icon + number such as "2,000" or "15,600") next
//! to the contact. Full-frame OCR misses that small text; a 3× upscaled
//! crop next to the icon reads it reliably (see screenshots/ and the
//! ocr_file example). So: find icon-sized blobs in the ship's own HUD
//! colour — amber on one MOLE, cyan on an F7C-M — OCR the strip to
//! the right of each, keep the ones that read as a number, and prefer the
//! one nearest the screen centre. The full-frame readout is kept as a
//! debug aid. Nothing leaves the machine: the OCR models are downloaded
//! once, the capture lives in memory only.

use ocrs::{ImageSource, OcrEngine, OcrEngineParams, TextItem};
use rten_imageproc::{BoundingRect, RotatedRect};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use crate::lock::LockExt;
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// Window name of the scan overlay.
pub const SCAN: &str = "scan";


#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct OcrLine {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Serialize, Clone, Debug)]
pub struct Badge {
    /// Icon position/size in capture pixels.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// The number read to the right of the icon.
    pub value: f64,
    pub text: String,
    /// How closely the icon matched the pin template (0–1); for a badge found
    /// by its plate instead, how much of the plate's bottom edge was found.
    pub shape: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct ScanResult {
    /// Unix millis of the capture.
    pub captured_at: u64,
    /// "window: <title>" or "monitor" — what was captured.
    pub source: String,
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u128,
    pub lines: Vec<OcrLine>,
    /// Every number read, in reading order (the v1 parser's raw material).
    pub numbers: Vec<f64>,
    /// Signature badges found (icon + number), nearest the centre first.
    pub badges: Vec<Badge>,
    /// The signature: value of the badge nearest the centre, else a number
    /// next to a "signature"/"RS" label in the full-frame readout.
    pub signature: Option<f64>,
    /// Best-effort: the number next to a "mass" label.
    pub mass: Option<f64>,
    /// What the signature means (reference table lookup).
    pub matches: Vec<crate::sigs::SigMatch>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ScanStatus {
    /// idle | downloading | capturing | ocr | done | error
    pub phase: String,
    pub detail: String,
    pub progress: Option<f64>,
}

/// Where the signature badge lives on screen, as fractions of the game
/// frame. From the corpus: badge centred horizontally at ~0.50, at ~0.33
/// of the height; the box leaves room for it to drift with the contact.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct ScanRegion {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Default for ScanRegion {
    fn default() -> Self {
        Self { x: 0.40, y: 0.26, w: 0.20, h: 0.14 }
    }
}

impl ScanRegion {
    /// The whole frame, for a reader the player has not framed an area for.
    pub const WHOLE: ScanRegion = ScanRegion { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

    /// The area round a framed badge: the same middle, at least the default
    /// area's size, moved in where it would pass the frame's edge.
    ///
    /// The badge drifts with the contact and grows with its number. Framed
    /// tight, it is outside its own area for most of a session.
    fn with_room(self) -> ScanRegion {
        let least = ScanRegion::default();
        let side = |at: f32, len: f32, least: f32| {
            let long = len.max(least).min(1.0);
            ((at + len / 2.0 - long / 2.0).clamp(0.0, 1.0 - long), long)
        };
        let (x, w) = side(self.x, self.w, least.w);
        let (y, h) = side(self.y, self.h, least.h);
        ScanRegion { x, y, w, h }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct LiveReading {
    pub at: u64,
    pub signature: Option<f64>,
    pub matches: Vec<crate::sigs::SigMatch>,
    pub badges: Vec<Badge>,
    pub region_px: (i32, i32, i32, i32),
    pub elapsed_ms: u128,
}

#[derive(Default)]
pub struct ScanState {
    last: Mutex<Option<ScanResult>>,
    busy: Mutex<bool>,
    /// The live scan's subscription, while it runs.
    live: Mutex<Option<crate::analysis::Handle>>,
}

fn status(app: &AppHandle, phase: &str, detail: impl Into<String>, progress: Option<f64>) {
    let detail = detail.into();
    if phase == "error" {
        log::error!("scan: {detail}");
    } else {
        log::debug!("scan: {phase} {detail}");
    }
    // Only the scan window listens; a hidden one gets the latest when shown.
    crate::overlay::emit_to_overlay(app, SCAN, "scan-status", ScanStatus { phase: phase.into(), detail, progress });
}

/// Where the OCR models are: bundled with the client (`ocr/` in the
/// installation), never downloaded. The bucket they came from closed in 2026,
/// and the copies published since read worse (ocr/NOTICE.md).
pub(crate) fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().resource_dir().map_err(|e| e.to_string())?.join("ocr"))
}

/// The two bundled OCR models, or why they cannot be used.
pub(crate) async fn ensure_models(app: &AppHandle) -> Result<(PathBuf, PathBuf), String> {
    let dir = models_dir(app)?;
    let paths = (dir.join("text-detection.rten"), dir.join("text-recognition.rten"));
    if !paths.0.exists() || !paths.1.exists() {
        return Err(format!("The OCR models are missing from {}. Reinstall StarBuddy.", dir.display()));
    }
    Ok(paths)
}

/// Where the corpus tests find the models: `STARBUDDY_OCR_MODELS`, to try a
/// candidate set on the same screenshots, else the bundled ones.
#[cfg(test)]
pub(crate) fn test_models_dir() -> PathBuf {
    std::env::var_os("STARBUDDY_OCR_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ocr"))
}

#[derive(Clone)]
pub struct Captured {
    pub rgb: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub source: String,
    /// Height of the whole game frame this came from (== height unless a
    /// region crop); scales the badge-icon size window.
    pub full_height: u32,
    /// Where this sits in the game's window (0,0 unless a region crop).
    /// Everything found inside a crop is found at crop coordinates, and those
    /// name nothing anybody can point at — so the origin travels with the crop
    /// and the two can be added back together into a place in the window.
    pub origin: (u32, u32),
}

/// Region fractions → pixel rect inside a frame of the given size.
pub(crate) fn region_px(r: ScanRegion, width: u32, height: u32) -> (i32, i32, i32, i32) {
    let x = (r.x.clamp(0.0, 0.95) * width as f32) as i32;
    let y = (r.y.clamp(0.0, 0.95) * height as f32) as i32;
    let w = ((r.w.clamp(0.02, 1.0) * width as f32) as i32).min(width as i32 - x);
    let h = ((r.h.clamp(0.02, 1.0) * height as f32) as i32).min(height as i32 - y);
    (x, y, w.max(8), h.max(8))
}

/// One number, whichever way the panel and the reader between them spelled it.
///
/// The game prints its thousands with a comma and the reader gives that back
/// as a full stop about as often as not — so "16.720" is sixteen thousand
/// seven hundred and twenty, not sixteen and change. Read the other way it is
/// a signature thrown away for being too small to be one, and a scan that
/// silently does nothing.
///
/// A separator followed by exactly three digits, all the way along, is a
/// thousands separator. Anything else is a decimal point.
fn parse_number(text: &str) -> Result<f64, std::num::ParseFloatError> {
    let grouped = {
        let mut parts = text.split(['.', ',']);
        let first = parts.next().unwrap_or_default();
        let rest: Vec<&str> = parts.collect();
        !rest.is_empty()
            && (1..=3).contains(&first.len())
            // "0.500" is half of something, never five hundred: nothing writes
            // a thousand with a leading zero.
            && !first.starts_with('0')
            && rest.iter().all(|group| group.len() == 3 && group.chars().all(|c| c.is_ascii_digit()))
    };
    if grouped {
        return text.replace(['.', ','], "").parse();
    }
    text.replace(',', "").parse()
}

pub(crate) fn load_engine(det: &PathBuf, rec: &PathBuf) -> Result<OcrEngine, String> {
    engine_with(det, rec, None)
}

/// The characters a signature can be made of.
///
/// The game's zero is drawn as a plain ring — no slash, no dot — and at HUD
/// size the reader calls it the letter O: 16,700 comes back as "16,7OO" and a
/// signature with no zero in it, like 21,245, is read every time. A reader
/// that cannot produce a letter cannot make that mistake, and the badge beside
/// the pin is only ever a number.
const DIGITS: &str = "0123456789,.";

/// Both readers over one set of models.
///
/// The panel around the badge is read as text, where a letter is worth having
/// — a distance wears "km" and that is how it is known not to be a signature.
/// The badge itself is read as digits and nothing else.
pub struct Reader<'a> {
    pub text: &'a OcrEngine,
    pub digits: &'a OcrEngine,
}

fn engine_with(det: &PathBuf, rec: &PathBuf, allowed_chars: Option<String>) -> Result<OcrEngine, String> {
    let detection_model = rten::Model::load_file(det).map_err(|e| format!("detection model: {e}"))?;
    let recognition_model = rten::Model::load_file(rec).map_err(|e| format!("recognition model: {e}"))?;
    OcrEngine::new(OcrEngineParams {
        detection_model: Some(detection_model),
        recognition_model: Some(recognition_model),
        allowed_chars,
        ..Default::default()
    })
    .map_err(|e| e.to_string())
}

/// The digits-only reader, for anything that is a number or nothing.
pub(crate) fn load_digit_engine(det: &PathBuf, rec: &PathBuf) -> Result<OcrEngine, String> {
    engine_with(det, rec, Some(DIGITS.to_string()))
}

/// Cut a detected line where the gap is too wide to be a space.
///
/// The detector joins every word that shares a baseline, and a refinery
/// terminal stands three panels side by side — so one "line" runs from the
/// station's specialization list, across the gutter, into a completed order's
/// yield column. That is nonsense as a row, and it also reads badly: the
/// recognizer squeezes the whole width, gutters included, into a fixed input,
/// and text that reads cleanly on its own comes out mush. Cutting the line
/// before it is read gives each panel its own.
fn split_at_gutters(mut words: Vec<RotatedRect>) -> Vec<Vec<RotatedRect>> {
    if words.len() < 2 {
        return vec![words];
    }
    words.sort_by(|a, b| a.bounding_rect().left().total_cmp(&b.bounding_rect().left()));
    // A space between two words is roughly a third of the text's height; the
    // gap between two panels is several times it. Twice the height sits in
    // between with room on both sides, and follows the text's own scale, so it
    // holds at any resolution.
    let mut heights: Vec<f32> = words.iter().map(|w| w.bounding_rect().height()).collect();
    heights.sort_by(f32::total_cmp);
    let limit = heights[heights.len() / 2] * 1.2;

    let mut out = Vec::new();
    let mut line: Vec<RotatedRect> = Vec::new();
    let mut right = f32::MIN;
    for word in words {
        let bounds = word.bounding_rect();
        if !line.is_empty() && bounds.left() - right > limit {
            out.push(std::mem::take(&mut line));
        }
        right = if line.is_empty() { bounds.right() } else { right.max(bounds.right()) };
        line.push(word);
    }
    out.push(line);
    out
}

pub(crate) fn run_ocr(engine: &OcrEngine, cap: &Captured) -> Result<Vec<OcrLine>, String> {
    let source = ImageSource::from_bytes(&cap.rgb, (cap.width, cap.height)).map_err(|e| e.to_string())?;
    let input = engine.prepare_input(source).map_err(|e| e.to_string())?;
    let words = engine.detect_words(&input).map_err(|e| e.to_string())?;
    let line_rects: Vec<Vec<RotatedRect>> =
        engine.find_text_lines(&input, &words).into_iter().flat_map(split_at_gutters).collect();
    let lines = engine.recognize_text(&input, &line_rects).map_err(|e| e.to_string())?;
    let mut out: Vec<OcrLine> = lines
        .into_iter()
        .flatten()
        .filter(|l| l.to_string().trim().len() > 1)
        .map(|l| {
            let r = l.bounding_rect();
            OcrLine { text: l.to_string().trim().to_string(), x: r.left(), y: r.top(), w: r.width(), h: r.height() }
        })
        .collect();
    out.sort_by_key(|l| (l.y / 12, l.x));
    Ok(out)
}

// ── Signature badge detection ───────────────────────────────────────────────

/// A HUD pixel: saturated and bright, whatever the hue. The badge is drawn
/// in the ship's HUD colour (amber on one MOLE, cyan on an F7C-M), so the
/// detector must not care about the colour — the pin shape and the number
/// next to it are what identify the badge. Space, rock and cockpit are
/// dark or grey and drop out.
fn is_hud(r: u8, g: u8, b: u8) -> bool {
    let max = r.max(g).max(b) as f32;
    let min = r.min(g).min(b) as f32;
    max >= 140.0 && (max - min) / max.max(1.0) >= 0.40
}

struct Blob {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    /// Similarity to the pin icon, 0–1 (see `pin_score`).
    shape: f32,
}

/// The badge's icon: a map pin (teardrop head with a hole, over a flat
/// ellipse base), drawn here on a 12×14 grid. Candidates are compared to
/// it so only the signature badge is read — other amber HUD marks of
/// similar size (contact markers, warnings) are not.
const PIN_TEMPLATE: [&str; 14] = [
    ".....##.....",
    "...######...",
    "..###..###..",
    "..##....##..",
    "..###..###..",
    "...######...",
    "...######...",
    "....####....",
    "....####....",
    ".....##.....",
    ".####..####.",
    "############",
    "############",
    "...######...",
];
/// How much like the pin a blob has to look before its number is worth
/// reading.
///
/// It was 0.70, which was measured on three screenshots of one ship. Over
/// twenty-five, across a MOLE, a Pisces and a Starrunner, the same pin scores
/// 0.45 to 0.89 — the HUD draws it differently per ship and the compression
/// thins it further — and at 0.70 twenty of the twenty-five signatures on
/// those screens went unread.
///
/// The shape was never what tells a badge from a lit speck anyway: the number
/// beside it is. A speck's strip reads as "KNOWN" or "1-FUEL" or nothing, and
/// is thrown out for not being a number. So this is a floor that keeps the
/// reader from being asked about every bright thing on the screen, not proof
/// of anything.
const PIN_MIN_SCORE: f32 = 0.45;
/// How many candidates are read before the frame is given up on.
const MOST_STRIPS: usize = 6;

/// 1 − mean absolute difference between the blob's amber mask, resampled
/// to the template grid by area averaging, and the template.
fn pin_score_mask(mask: &[bool], w: usize, h: usize) -> f32 {
    let (tw, th) = (PIN_TEMPLATE[0].len(), PIN_TEMPLATE.len());
    if w == 0 || h == 0 {
        return 0.0;
    }
    let mut diff = 0.0f32;
    for (j, row) in PIN_TEMPLATE.iter().enumerate() {
        let y0 = j * h / th;
        let y1 = ((j + 1) * h / th).max(y0 + 1).min(h);
        for i in 0..tw {
            let x0 = i * w / tw;
            let x1 = ((i + 1) * w / tw).max(x0 + 1).min(w);
            let mut on = 0usize;
            let mut n = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    on += mask[y * w + x] as usize;
                    n += 1;
                }
            }
            let cell = on as f32 / n.max(1) as f32;
            let want = if row.as_bytes()[i] == b'#' { 1.0 } else { 0.0 };
            diff += (cell - want).abs();
        }
    }
    1.0 - diff / (tw * th) as f32
}

/// Shape score of a blob's bounding box at full resolution.
fn pin_score(cap: &Captured, x: i32, y: i32, w: i32, h: i32) -> f32 {
    let (w, h) = (w as usize, h as usize);
    let mut mask = vec![false; w * h];
    for yy in 0..h {
        for xx in 0..w {
            let (px, py) = (x as usize + xx, y as usize + yy);
            if px < cap.width as usize && py < cap.height as usize {
                let i = (py * cap.width as usize + px) * 3;
                mask[yy * w + xx] = is_hud(cap.rgb[i], cap.rgb[i + 1], cap.rgb[i + 2]);
            }
        }
    }
    pin_score_mask(&mask, w, h)
}

/// Icon-sized HUD-coloured blobs shaped like the badge's pin icon, on a
/// 2× downsampled mask.
fn find_amber_icons(cap: &Captured) -> Vec<Blob> {
    let (w, h) = ((cap.width / 2) as usize, (cap.height / 2) as usize);
    let mut mask = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * 2) * cap.width as usize + x * 2) * 3;
            mask[y * w + x] = is_hud(cap.rgb[i], cap.rgb[i + 1], cap.rgb[i + 2]);
        }
    }
    let lit = mask.iter().filter(|m| **m).count();
    let mut seen = vec![false; w * h];
    let mut blobs = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !mask[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut minx, mut maxx, mut miny, mut maxy, mut n) = (usize::MAX, 0usize, usize::MAX, 0usize, 0usize);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            n += 1;
            minx = minx.min(x);
            maxx = maxx.max(x);
            miny = miny.min(y);
            maxy = maxy.max(y);
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let j = ny as usize * w + nx as usize;
                if mask[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        let (bw, bh) = ((maxx - minx + 1) * 2, (maxy - miny + 1) * 2);
        let fill = (n * 4) as f32 / (bw * bh) as f32;
        // Pin icon is ~20×22 px at 1440p; scale the window with resolution.
        let k = cap.full_height as f32 / 1440.0;
        let (lo, hi) = ((10.0 * k) as usize, (36.0 * k).ceil() as usize);
        // The pin is about as tall as it is wide (22×22, 20×24, 18×22 seen).
        let aspect = bh as f32 / bw as f32;
        // Fill was 0.35, and a Starrunner's pin measures 0.34 — a hollower
        // icon, or a screenshot the compression thinned. What decides whether
        // a blob is the pin is its shape, a few lines below; this only keeps
        // the shape test from being asked about every lit speck.
        if (lo..=hi).contains(&bw) && (lo..=hi).contains(&bh) && fill > 0.25 && (0.8..=1.5).contains(&aspect) {
            let (x, y, w, h) = ((minx * 2) as i32, (miny * 2) as i32, bw as i32, bh as i32);
            let shape = pin_score(cap, x, y, w, h);
            // Every candidate is returned with what it scored; whether that is
            // good enough to read is the caller's to decide, which is also
            // what lets a corpus say how close the near misses were.
            blobs.push(Blob { x, y, w, h, shape });
            if (PIN_MIN_SCORE - 0.1..PIN_MIN_SCORE).contains(&shape) {
                // In the game window's own coordinates, which is what a
                // player can point at: inside the framed area the same badge
                // is at a different pair of numbers on every screen.
                log::debug!(
                    "HUD blob at {},{} {w}×{h} rejected: pin score {shape:.2}",
                    x + cap.origin.0 as i32,
                    y + cap.origin.1 as i32,
                );
            }
        }
    }
    if blobs.is_empty() {
        // Two different faults wear the same face here. An area with nothing
        // lit in it is a badge that is not on screen — or an area framed over
        // the wrong part of the window. An area full of HUD with no icon found
        // in it is the detector's problem, and a different search entirely.
        log::debug!(
            "no badge in the {}×{} area at {},{}: {lit} of {} sampled pixels lit",
            cap.width,
            cap.height,
            cap.origin.0,
            cap.origin.1,
            w * h,
        );
    }
    // Nearest the centre first — the pinged contact is what the player looks at.
    let (cx, cy) = (cap.width as i32 / 2, cap.height as i32 / 2);
    blobs.sort_by_key(|b| (b.x + b.w / 2 - cx).pow(2) + (b.y + b.h / 2 - cy).pow(2));
    blobs.truncate(24);
    blobs
}

/// Badge plates: the filled box every badge's icon and number sit on, a tint
/// of the HUD colour a little lighter than whatever is behind it.
///
/// Found by its outline rather than its colour, which changes with the ship
/// and with what is behind the badge: a straight edge that turns lighter
/// going down, long enough to be a plate and not a glyph, with an edge that
/// turns darker again along most of its length a plate's height below. Rock
/// outlines are lit too, but they are not straight for a plate's width.
fn find_plates(cap: &Captured) -> Vec<Blob> {
    let (w, h) = (cap.width as usize, cap.height as usize);
    if w < 8 || h < 8 {
        return Vec::new();
    }
    let k = cap.full_height as f32 / 1440.0;
    let sum: Vec<i32> = cap.rgb.as_chunks::<3>().0.iter().map(|p| p[0] as i32 + p[1] as i32 + p[2] as i32).collect();
    // Over two rows: the edge is blurred across two or three by the scaling
    // and the stream's compression, and is too weak in any one step of it.
    const STEP: i32 = 40;
    let mut lighter = vec![false; w * h];
    let mut darker = vec![false; w * h];
    for y in 0..h - 2 {
        for x in 0..w {
            let d = sum[(y + 2) * w + x] - sum[y * w + x];
            lighter[y * w + x] = d > STEP;
            darker[y * w + x] = d < -STEP;
        }
    }
    let darker_near = |x: usize, y: usize| (y.saturating_sub(1)..=(y + 1).min(h - 1)).any(|yy| darker[yy * w + x]);
    let min_len = (55.0 * k) as usize;
    let (min_h, max_h) = ((15.0 * k) as usize, (30.0 * k) as usize);
    // Glyphs and debris break the edge for a few pixels at a time.
    let gap_allowed = (5.0 * k).max(2.0) as usize;
    let mut found: Vec<Blob> = Vec::new();
    for y in 0..h - 2 {
        let mut x = 0;
        while x < w {
            if !lighter[y * w + x] {
                x += 1;
                continue;
            }
            let start = x;
            let mut gap = 0;
            while x < w && (lighter[y * w + x] || gap < gap_allowed) {
                gap = if lighter[y * w + x] { 0 } else { gap + 1 };
                x += 1;
            }
            let end = x - gap;
            if end - start < min_len {
                continue;
            }
            let mut best: Option<(f32, usize)> = None;
            for yb in y + min_h..=(y + max_h).min(h - 1) {
                let hits = (start..end).filter(|&xx| darker_near(xx, yb)).count();
                let cover = hits as f32 / (end - start) as f32;
                if cover >= 0.75 && best.is_none_or(|(c, _)| cover > c) {
                    best = Some((cover, yb));
                }
            }
            if let Some((cover, yb)) = best {
                found.push(Blob { x: start as i32, y: y as i32 + 1, w: (end - start) as i32, h: (yb - y) as i32, shape: cover });
            }
        }
    }
    // One plate shows as several rows of edge; keep the widest of each.
    found.sort_by_key(|b| -b.w);
    let mut plates: Vec<Blob> = Vec::new();
    for b in found {
        let same = plates.iter().any(|p| (b.y - p.y).abs() < (8.0 * k) as i32 && b.x < p.x + p.w && p.x < b.x + b.w);
        if !same {
            plates.push(b);
        }
    }
    let (cx, cy) = (cap.width as i32 / 2, cap.height as i32 / 2);
    plates.sort_by_key(|b| (b.x + b.w / 2 - cx).pow(2) + (b.y + b.h / 2 - cy).pow(2));
    plates
}

/// How far into a plate its number starts: past the icon, at the first
/// column of the gap between the icon and the digits.
///
/// The icon is about as wide as the plate is tall, but not exactly, and a
/// sliver of it left in front of the number is read as a 1 — 17,200 became
/// 117,200. Lit columns are those with something much brighter than the
/// plate's own fill in them; the icon is the first run of them and the gap
/// the run of unlit ones after it. Where that is not found, the icon's usual
/// width stands in.
fn icon_end(cap: &Captured, p: &Blob) -> i32 {
    let usual = (p.h as f32 * 1.4) as i32;
    let at = |x: i32, y: i32| {
        let i = (y as usize * cap.width as usize + x as usize) * 3;
        cap.rgb.get(i..i + 3).map(|c| c[0] as i32 + c[1] as i32 + c[2] as i32).unwrap_or(0)
    };
    // The fill, as the median of the plate's middle row.
    let mid = p.y + p.h / 2;
    let mut row: Vec<i32> = (p.x..p.x + p.w).map(|x| at(x, mid)).collect();
    row.sort_unstable();
    let fill = row[row.len() / 2];
    // Rows clear of the plate's own edges, where the blur would light them.
    let inner = (p.y + 3)..(p.y + p.h - 2).max(p.y + 4);
    let lit = |x: i32| inner.clone().any(|y| at(x, y) > fill + 150);
    let mut x = p.x + 2;
    let stop = p.x + (p.h as f32 * 2.2) as i32;
    while x < stop && !lit(x) {
        x += 1;
    }
    while x < stop && lit(x) {
        x += 1;
    }
    if x >= stop || x - p.x < p.h / 2 {
        return usual;
    }
    // A step back into the gap, so the first digit is not cut at its edge.
    x - p.x + 1
}

/// Crop a strip to the right of the icon and upscale it for the OCR.
fn crop_upscaled(cap: &Captured, x: i32, y: i32, w: i32, h: i32, scale: u32) -> Option<image::RgbImage> {
    let x0 = x.max(0) as u32;
    let y0 = y.max(0) as u32;
    let cw = (w as u32).min(cap.width.saturating_sub(x0));
    let ch = (h as u32).min(cap.height.saturating_sub(y0));
    if cw < 4 || ch < 4 {
        return None;
    }
    // Only the strip is copied, not the whole capture it is cut from.
    let mut strip = Vec::with_capacity(cw as usize * ch as usize * 3);
    for row in y0..y0 + ch {
        let start = (row as usize * cap.width as usize + x0 as usize) * 3;
        strip.extend_from_slice(cap.rgb.get(start..start + cw as usize * 3)?);
    }
    let crop = image::RgbImage::from_raw(cw, ch, strip)?;
    Some(image::imageops::resize(&crop, cw * scale, ch * scale, image::imageops::FilterType::CatmullRom))
}

pub(crate) fn ocr_text(engine: &OcrEngine, img: &image::RgbImage) -> Result<String, String> {
    let source = ImageSource::from_bytes(img.as_raw(), img.dimensions()).map_err(|e| e.to_string())?;
    let input = engine.prepare_input(source).map_err(|e| e.to_string())?;
    let words = engine.detect_words(&input).map_err(|e| e.to_string())?;
    let lines = engine.find_text_lines(&input, &words);
    let texts = engine.recognize_text(&input, &lines).map_err(|e| e.to_string())?;
    Ok(texts.into_iter().flatten().map(|l| l.to_string()).collect::<Vec<_>>().join(" "))
}

/// "V 15,600" → 15600; "2,000" → 2000; "SCAN" → None. Signatures are
/// whole numbers of at least three digits, thousands separated by , or .
fn badge_number(text: &str) -> Option<f64> {
    let token = text
        .split_whitespace()
        .filter(|t| t.chars().any(|c| c.is_ascii_digit()))
        .max_by_key(|t| t.chars().filter(|c| c.is_ascii_digit()).count())?;
    // Specks of the plate's edge read as dots either side, ".2.000.", or as a
    // second comma beside the real one, "3,,400".
    let token = token.trim_matches(['.', ',']);
    let mut squeezed = String::with_capacity(token.len());
    for c in token.chars() {
        let separator = c == '.' || c == ',';
        if !(separator && squeezed.ends_with(['.', ','])) {
            squeezed.push(c);
        }
    }
    let token = squeezed.as_str();
    if token.chars().any(|c| !c.is_ascii_digit() && c != ',' && c != '.') {
        return None;
    }
    // Groups: a leading 1–3 digits, then only exact thousands groups —
    // "15,600" and "2,000" pass, "11.8" and "7.4" do not. A number with no
    // separator at all is one whose comma the reader lost — "3400" for
    // "3,400", the commonest misreading there is — and the range still
    // stands guard over it.
    let mut groups = token.split([',', '.']);
    let first = groups.next()?;
    let ungrouped = !token.contains([',', '.']);
    if first.is_empty() || (!ungrouped && (first.len() > 3 || !groups.clone().all(|g| g.len() == 3))) {
        return None;
    }
    let digits: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 3 {
        return None;
    }
    let value: f64 = digits.parse().ok()?;
    // A reader told it may only produce digits cannot read the pin beside the
    // number as a letter any more — it reads it as a digit, and a digit that
    // fuses to the front of the number makes 15,600 into 715,600 with nothing
    // to mark it as wrong. No signature in the game is anywhere near that, so
    // the range is the guard.
    SIGNATURE_RANGE.contains(&value).then_some(value)
}

/// What a signature can be. The smallest thing the scanner names is a piece of
/// salvage at 2,000 and the largest is a cluster of several rich rocks; a
/// quarter of a million leaves room for any of it and still catches a digit
/// that was never printed.
const SIGNATURE_RANGE: std::ops::RangeInclusive<f64> = 500.0..=250_000.0;

/// Find signature badges: OCR the strip right of every icon candidate.
pub fn find_badges(reader: &Reader, cap: &Captured) -> Vec<Badge> {
    let k = cap.full_height as f32 / 1440.0;
    // The plate first: it is found whatever the icon on it and whatever is
    // drawn around it, where the pin is lost in a field of lit asteroid
    // outlines and is not on the heat, power and cross-section badges at all.
    let mut plated = Vec::new();
    let mut plate_boxes = Vec::new();
    for p in find_plates(cap).into_iter().take(MOST_STRIPS) {
        // From just past the icon: read with it, the icon becomes a digit in
        // front of the number.
        let skip = icon_end(cap, &p);
        // With room round the digits: the reader finds text badly where it
        // touches the edge of the picture, and read flush with the plate a
        // clean "3,400" came back as ".00 3,". It is not steady either way —
        // the same plate reads at one margin and not at the other — so a
        // plate that gives no number is read once more, at the other.
        let read = |pad: i32| {
            let crop = crop_upscaled(cap, p.x + skip, p.y - pad, p.w - skip + pad, p.h + 2 * pad, 3)?;
            let text = ocr_text(reader.digits, &crop).ok()?;
            badge_number(&text).map(|value| (value, text))
        };
        if let Some((value, text)) = read((8.0 * k) as i32).or_else(|| read((3.0 * k) as i32)) {
            plate_boxes.push((p.x, p.y, p.w, p.h));
            plated.push(Badge { x: p.x, y: p.y, w: p.h, h: p.h, shape: p.shape, value, text: text.trim().to_string() });
        }
    }
    // A pin on a plate already read is that plate's badge, and not read again;
    // nor is one whose strip would reach over such a plate — a speck of rock
    // passing for a pin just left of the badge reads the badge's own number.
    let strip = (150.0 * k) as i32;
    let on_a_plate = |b: &Blob| {
        plate_boxes.iter().any(|&(x, y, w, h)| b.x < x + w && b.x + b.w + strip > x && (b.y + b.h / 2 - (y + h / 2)).abs() < h)
    };
    // Nearest the middle first, and only so many: reading a strip costs about
    // ten milliseconds, and a HUD full of lit specks would otherwise turn one
    // frame into two and a half seconds of reading.
    let mut pinned = Vec::new();
    for b in find_amber_icons(cap).into_iter().filter(|b| b.shape >= PIN_MIN_SCORE && !on_a_plate(b)).take(MOST_STRIPS) {
        let Some(crop) = crop_upscaled(cap, b.x + b.w - (4.0 * k) as i32, b.y - (8.0 * k) as i32, (150.0 * k) as i32, b.h + (16.0 * k) as i32, 3) else { continue };
        let Ok(text) = ocr_text(reader.digits, &crop) else { continue };
        if let Some(value) = badge_number(&text) {
            pinned.push(Badge { x: b.x, y: b.y, w: b.w, h: b.h, shape: b.shape, value, text: text.trim().to_string() });
        }
    }
    plated.extend(within_one_number(pinned, strip));
    let (cx, cy) = (cap.width as i32 / 2, cap.height as i32 / 2);
    plated.sort_by_key(|b| (b.x + b.w / 2 - cx).pow(2) + (b.y + b.h / 2 - cy).pow(2));
    plated
}

/// One badge per number. A digit can pass for the pin — an "8" scores as well
/// as some ships' icons do — and the strip read to the right of it is the rest
/// of the same number: "8,570" gave a second badge reading 570, a signature as
/// believable as the real one and, being nearer the middle, the one used. A
/// candidate sitting inside the strip of one further left on the same row is
/// part of that badge's number, not a badge of its own.
fn within_one_number(mut badges: Vec<Badge>, strip: i32) -> Vec<Badge> {
    let centre_order: Vec<(i32, i32)> = badges.iter().map(|b| (b.x, b.y)).collect();
    badges.sort_by_key(|b| b.x);
    let mut kept: Vec<Badge> = Vec::with_capacity(badges.len());
    for b in badges {
        let inside = kept.iter().any(|a| (b.y - a.y).abs() < a.h.max(b.h) && b.x > a.x && b.x < a.x + a.w + strip);
        if !inside {
            kept.push(b);
        }
    }
    // Back to nearest-the-middle first, which is what callers take the first of.
    kept.sort_by_key(|b| centre_order.iter().position(|&p| p == (b.x, b.y)));
    kept
}

/// Whole analysis of one capture — shared by the app and the harness.
pub fn analyze(reader: &Reader, cap: &Captured, started: Instant) -> Result<ScanResult, String> {
    let badges = find_badges(reader, cap);
    let lines = run_ocr(reader.text, cap)?;
    let numbers = lines.iter().flat_map(|l| numbers_in(&l.text)).collect();
    let signature = badges.first().map(|b| b.value).or_else(|| signature_in_text(&lines, cap));
    let mass = labelled(&lines, &["MASS"]);
    Ok(ScanResult {
        captured_at: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        source: cap.source.clone(),
        width: cap.width,
        height: cap.height,
        elapsed_ms: started.elapsed().as_millis(),
        lines,
        numbers,
        badges,
        signature,
        mass,
        matches: Vec::new(),
    })
}

/// Load the OCR engine from a models directory (app or harness).
pub fn engine_from_dir(dir: &std::path::Path) -> Result<OcrEngine, String> {
    load_engine(&dir.join("text-detection.rten"), &dir.join("text-recognition.rten"))
}

/// The digits-only reader from the same directory — see [`Reader`].
pub fn digit_engine_from_dir(dir: &std::path::Path) -> Result<OcrEngine, String> {
    load_digit_engine(&dir.join("text-detection.rten"), &dir.join("text-recognition.rten"))
}

fn numbers_in(text: &str) -> Vec<f64> {
    // 1850 · 4,120 · 3.600 · 18.0% — thousands separators are dropped.
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<f64>| {
        if !cur.is_empty() {
            if let Ok(v) = parse_number(cur) {
                out.push(v);
            }
            cur.clear();
        }
    };
    for ch in text.chars() {
        if ch.is_ascii_digit() || ((ch == '.' || ch == ',') && !cur.is_empty()) {
            cur.push(ch);
        } else {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// Number labelled by any of the given words: on the same line after the
/// label, else the first number on the next line.
/// The signature from the text alone, for a badge whose icon went unrecognised.
///
/// The icon is what makes a number on the HUD a signature rather than a
/// distance or a speed, so it was once the only thing trusted. That was when
/// the whole screen was read and the client's own windows were in it. What is
/// read now is the small framed area the badge is printed in, where a bare
/// number standing on its own is the badge's number or nothing at all — and
/// refusing to say so, with the figure plainly on screen and plainly read, is
/// worse than the risk of reading the wrong one.
///
/// Kept narrow all the same: only a cell that is nothing but a number, only
/// values a signature can take, and the nearest to the middle of the area when
/// there are two.
fn signature_in_text(lines: &[OcrLine], cap: &Captured) -> Option<f64> {
    let middle = (cap.width as i32 / 2, cap.height as i32 / 2);
    let mut found: Vec<(i32, f64)> = lines
        .iter()
        .filter(|line| {
            // The icon beside the number is read as a character as often as
            // not — "? 16.720" — and that is the badge, not a disqualification.
            // A letter is: every other number on the HUD wears a unit.
            let text = line.text.trim();
            !text.is_empty()
                && text.chars().any(|c| c.is_ascii_digit())
                && !text.chars().any(|c| c.is_ascii_alphabetic())
        })
        .filter_map(|line| {
            // Read as strictly as a badge's own number is: a token has to be
            // digits and thousands separators and nothing else. A reader that
            // turns one digit into a letter — "16,72O" — then hands back 1672
            // is worse than one that says nothing, because 1672 is a signature
            // somebody could believe.
            let value = badge_number(&line.text)?;
            let (x, y) = (line.x + line.w / 2 - middle.0, line.y + line.h / 2 - middle.1);
            Some((x * x + y * y, value))
        })
        .collect();
    found.sort_by_key(|(distance, _)| *distance);
    let (_, value) = found.first()?;
    log::debug!("signature {value} read without its icon");
    Some(*value)
}

fn labelled(lines: &[OcrLine], labels: &[&str]) -> Option<f64> {
    for (i, line) in lines.iter().enumerate() {
        let upper = line.text.to_uppercase();
        if let Some(pos) = labels.iter().filter_map(|l| upper.find(l)).min() {
            let after = &line.text[pos..];
            if let Some(n) = numbers_in(after).into_iter().next() {
                return Some(n);
            }
            if let Some(n) = lines.get(i + 1).and_then(|l| numbers_in(&l.text).into_iter().next()) {
                return Some(n);
            }
        }
    }
    None
}

/// The whole pipeline. Runs on a blocking thread; progress goes out as
/// "scan-status" events, the result as "scan-result".
pub async fn scan(app: AppHandle) -> Result<ScanResult, String> {
    {
        let state = app.state::<ScanState>();
        let mut busy = state.busy.lock_or_recover();
        if *busy {
            return Err("a scan is already running".into());
        }
        *busy = true;
    }
    crate::sigs::refresh_in_background(&app);
    let result = scan_inner(&app).await.map(|mut r| {
        r.matches = r.signature.map(|v| crate::sigs::lookup(&app, v)).unwrap_or_default();
        r
    });
    *app.state::<ScanState>().busy.lock_or_recover() = false;
    match &result {
        Ok(r) => {
            *app.state::<ScanState>().last.lock_or_recover() = Some(r.clone());
            crate::overlay::emit_to_overlay(&app, SCAN, "scan-result", r.clone());
            status(&app, "done", format!("{} lines in {} ms", r.lines.len(), r.elapsed_ms), None);
        }
        Err(e) => status(&app, "error", e.clone(), None),
    }
    result
}

async fn scan_inner(app: &AppHandle) -> Result<ScanResult, String> {
    ensure_models(app).await?;
    // The same area the live scan watches, and for the same reasons: the
    // badge is printed in one place — a little above the middle of the
    // window — and reading the whole window instead means every lit thing
    // in the HUD gets weighed as a possible badge, on a picture some
    // twenty times larger than the one that holds the answer.
    let region = current_region(app);
    status(app, "capturing", "capturing the signature area", None);
    crate::analysis::run_once(app, Readout, region).await?.ok_or_else(|| "nothing was read".to_string())
}

/// "Scan now": the whole signature area read once, lines and all.
struct Readout;

impl crate::analysis::Analyzer for Readout {
    type Output = ScanResult;

    fn kind(&self) -> crate::analysis::AnalyzerKind {
        crate::analysis::AnalyzerKind::ScanReadout
    }

    fn event(&self) -> &'static str {
        "scan-result"
    }

    fn read(&self, cut: crate::analysis::Cut, cx: &crate::analysis::Ctx) -> Result<Option<ScanResult>, String> {
        let cap = &cut.crop;
        status(cx.app, "ocr", format!("{}×{}", cap.width, cap.height), None);
        analyze(&cx.ocr.reader(), cap, cut.taken).map(Some)
    }
}

/// Hotkey path: a hidden scan window is opened, which starts the scan by
/// itself; on an open one the key switches the live scan off and on.
pub fn trigger(app: &AppHandle) {
    if !crate::overlay::is_showing(app, SCAN) {
        let _ = crate::overlay::show(app, SCAN);
        return;
    }
    let running = live_toggle(app);
    log::info!("live scan {}", if running { "started" } else { "stopped" });
}

/// The player opened the scan window: switch on screen reading if it is off,
/// then the live scan. Opening the window is the ask, so neither switch has
/// to be found first. What stops it is said in the window, through the
/// `screen-reading` event its setup card listens to.
pub fn auto_start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if !crate::reading::state(&app).on {
            let reading = match crate::reading::start(app.clone(), None).await {
                Ok(reading) => reading,
                Err(e) => {
                    log::info!("scan window: screen reading did not start: {e}");
                    crate::reading::Reading { error: Some(e), ..crate::reading::state(&app) }
                }
            };
            let _ = app.emit("screen-reading", &reading);
            if !reading.on {
                return;
            }
        }
        live_start(&app);
    });
}

/// Closing the scan window ends the live scan: nothing is shown, so nothing
/// needs reading. Screen reading itself stays on for the refinery key.
pub fn window_closed(app: &AppHandle) {
    if live_running(app) {
        live_toggle(app);
    }
}

/// Start the live scan unless it already runs.
pub fn live_start(app: &AppHandle) -> bool {
    live_running(app) || live_toggle(app)
}

// ── Live scan: the badge, read whenever the area changes ───────────────────

/// How often the live scan looks at its area, at most. A read is followed by
/// half a second's pause before the next look, which keeps it near one
/// reading a second while the area changes and close to nothing while it
/// does not.
const LIVE_RATE_HZ: f32 = 2.0;

/// The area the scan reads: round the badge the player framed, or the default.
pub fn current_region(app: &AppHandle) -> ScanRegion {
    crate::load_client_prefs(app).scan_region.unwrap_or_default().with_room()
}

/// Whether the live signature scan is running.
pub(crate) fn live_running(app: &AppHandle) -> bool {
    app.state::<ScanState>().live.lock().map(|live| live.is_some()).unwrap_or(false)
}

/// The scan area was framed again: a running live scan follows it.
pub(crate) fn region_changed(app: &AppHandle) {
    if let Some(handle) = *app.state::<ScanState>().live.lock_or_recover() {
        crate::analysis::retarget(app, handle, current_region(app));
    }
}

/// Start or stop the live scan; returns whether it is running afterwards.
pub fn live_toggle(app: &AppHandle) -> bool {
    if !crate::reading::state(app).on {
        status(app, "error", "Screen reading is off. Switch it on in StarBuddy and choose the game's window.", None);
        return false;
    }
    let state = app.state::<ScanState>();
    let mut live = state.live.lock_or_recover();
    if let Some(handle) = live.take() {
        crate::analysis::unsubscribe(app, handle);
        let _ = app.emit("scan-live-state", false);
        log::info!("live scan loop ended");
        return false;
    }
    *live = Some(crate::analysis::subscribe(app, SCAN, LiveBadge, current_region(app), LIVE_RATE_HZ));
    drop(live);
    let _ = app.emit("scan-live-state", true);
    crate::sigs::refresh_in_background(app);
    true
}

/// The live scan's analyzer: the badge's number, or the area's lone number
/// when the icon beside it was not recognised.
struct LiveBadge;

impl crate::analysis::Analyzer for LiveBadge {
    type Output = LiveReading;

    fn kind(&self) -> crate::analysis::AnalyzerKind {
        crate::analysis::AnalyzerKind::ScanBadge
    }

    fn event(&self) -> &'static str {
        "scan-live"
    }

    fn read(&self, cut: crate::analysis::Cut, cx: &crate::analysis::Ctx) -> Result<Option<LiveReading>, String> {
        let started = Instant::now();
        let cap = &cut.crop;
        let reader = cx.ocr.reader();
        let badges = find_badges(&reader, cap);
        // Only when the icon was not found: a read of the area costs a
        // few hundred milliseconds, against two for the pixel scan, and
        // there is nothing to gain by it when the badge is already in hand.
        let without_icon = badges
            .is_empty()
            .then(|| {
                let lines = cx.ocr.lines(cap, crate::analysis::Charset::Text).ok()?;
                signature_in_text(&lines, cap)
            })
            .flatten();
        // A reading without a signature is not sent: the window keeps the last
        // one that had one, because a badge that drifted out of the area for a
        // moment must not blank it.
        let Some(signature) = badges.first().map(|b| b.value).or(without_icon) else { return Ok(None) };
        log::debug!("live scan: signature {signature} in {} ms", started.elapsed().as_millis());
        Ok(Some(LiveReading {
            at: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
            signature: Some(signature),
            // Named from whichever reading was had: a signature with no
            // icon behind it is still a signature, and a window that
            // printed the number and then said nothing about the mineral
            // would be the same silence in a new place.
            matches: crate::sigs::lookup(cx.app, signature),
            badges,
            region_px: (cap.origin.0 as i32, cap.origin.1 as i32, cap.width as i32, cap.height as i32),
            elapsed_ms: started.elapsed().as_millis(),
        }))
    }

    /// News is a different signature, or a different answer about it — the
    /// table can arrive after the first reading did.
    fn differs(&self, before: &LiveReading, now: &LiveReading) -> bool {
        before.signature != now.signature
            || before.matches.len() != now.matches.len()
            || before.matches.iter().zip(&now.matches).any(|(a, b)| a.name != b.name || a.kind != b.kind || a.count != b.count)
    }

    fn failed(&self, app: &AppHandle, error: &str) {
        log::warn!("live scan: {error}");
        status(app, "error", format!("live: {error}"), None);
    }

    fn recovered(&self, app: &AppHandle) {
        // Clear the error the window is showing, or its red accent would
        // outlive the hiccup.
        status(app, "idle", "", None);
    }

    fn ended(&self, app: &AppHandle, handle: crate::analysis::Handle, why: &str) {
        log::info!("live scan: {why}");
        status(app, "error", "Screen reading was switched off.", None);
        let state = app.state::<ScanState>();
        let mut live = state.live.lock_or_recover();
        if *live == Some(handle) {
            *live = None;
            let _ = app.emit("scan-live-state", false);
        }
        log::info!("live scan loop ended");
    }
}

#[tauri::command]
pub fn scan_live_toggle(app: AppHandle) -> bool {
    live_toggle(&app)
}

/// The scan window's own start button: screen reading if it is off, with the
/// window picked in the card on Windows, then the live scan.
#[tauri::command]
pub async fn scan_start(app: AppHandle, window: Option<String>) -> Result<bool, String> {
    if !crate::reading::state(&app).on {
        let reading = crate::reading::start(app.clone(), window).await;
        let shown = match &reading {
            Ok(r) => r.clone(),
            Err(e) => crate::reading::Reading { error: Some(e.clone()), ..crate::reading::state(&app) },
        };
        let _ = app.emit("screen-reading", &shown);
        reading?;
    }
    Ok(live_start(&app))
}

#[tauri::command]
pub fn scan_live_running(app: AppHandle) -> bool {
    live_running(&app)
}

#[tauri::command]
pub fn scan_region_get(app: AppHandle) -> ScanRegion {
    current_region(&app)
}

#[tauri::command]
pub fn scan_region_set(app: AppHandle, region: ScanRegion) -> Result<ScanRegion, String> {
    let mut prefs = crate::load_client_prefs(&app);
    prefs.scan_region = Some(region);
    crate::save_client_prefs(&app, &prefs)?;
    log::info!("scan region set to {region:?}");
    region_changed(&app);
    Ok(region)
}

#[tauri::command]
pub async fn scan_now(app: AppHandle) -> Result<ScanResult, String> {
    scan(app).await
}

#[tauri::command]
pub fn scan_last(app: AppHandle) -> Option<ScanResult> {
    app.state::<ScanState>().last.lock_or_recover().clone()
}

#[cfg(test)]
mod tests {
    /// Whether a pair of model files loads in this build's reader:
    /// `STARBUDDY_OCR_DET=… STARBUDDY_OCR_REC=… cargo test models_load -- --ignored`.
    /// What to run before pointing the hosted manifest at new models.
    #[test]
    #[ignore]
    fn models_load() {
        let det = PathBuf::from(std::env::var("STARBUDDY_OCR_DET").expect("STARBUDDY_OCR_DET"));
        let rec = PathBuf::from(std::env::var("STARBUDDY_OCR_REC").expect("STARBUDDY_OCR_REC"));
        load_engine(&det, &rec).unwrap();
    }

    use super::*;

    #[test]
    fn a_tight_scan_area_is_given_room() {
        let near = |a: ScanRegion, b: ScanRegion| {
            [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].iter().all(|(a, b)| (a - b).abs() < 1e-5)
        };
        let least = ScanRegion::default();
        // Framed to the badge itself, 80×31 px of 3440×1440.
        let tight = ScanRegion { x: 0.4878, y: 0.3382, w: 0.0233, h: 0.0215 };
        assert!(near(tight.with_room(), ScanRegion { x: 0.39945, y: 0.27895, w: least.w, h: least.h }));
        // At the edge it moves in rather than shrink.
        let corner = ScanRegion { x: 0.97, y: 0.0, w: 0.03, h: 0.03 };
        assert!(near(corner.with_room(), ScanRegion { x: 1.0 - least.w, y: 0.0, w: least.w, h: least.h }));
        // A bigger one is the player's own, and the default is itself.
        let wide = ScanRegion { x: 0.1, y: 0.1, w: 0.6, h: 0.5 };
        assert!(near(wide.with_room(), wide));
        assert!(near(least.with_room(), least));
    }

    #[test]
    fn numbers_and_labels() {
        assert_eq!(numbers_in("MASS 4,120 kg · SIG 1850"), vec![4120.0, 1850.0]);
        // The reader gives the game's thousands comma back as a full stop
        // about as often as not, and a signature of 16,720 read as 16.72 is
        // thrown away for being too small to be one.
        assert_eq!(numbers_in("3.600 (18.0%)"), vec![3600.0, 18.0]);
        assert_eq!(numbers_in("? 16.720"), vec![16720.0], "a badge, icon and all");
        assert_eq!(numbers_in("221.180"), vec![221180.0]);
        assert_eq!(numbers_in("0.50"), vec![0.5], "a resistance is not five hundred");
        assert_eq!(numbers_in("0.500"), vec![0.5], "nor is it, written to three places");
        assert_eq!(numbers_in("1,234.56"), vec![1234.56]);
        let lines = vec![
            OcrLine { text: "SIGNATURE".into(), x: 0, y: 0, w: 10, h: 10 },
            OcrLine { text: "1850".into(), x: 0, y: 12, w: 10, h: 10 },
            OcrLine { text: "Mass 4,120".into(), x: 0, y: 24, w: 10, h: 10 },
        ];
        assert_eq!(labelled(&lines, &["SIGNATURE"]), Some(1850.0));
        assert_eq!(labelled(&lines, &["MASS"]), Some(4120.0));
        assert_eq!(labelled(&lines, &["RESISTANCE"]), None);
    }

    /// A frame is 512×201 of HUD; the badge's number sits near the middle.
    fn framed(lines: &[(&str, i32, i32)]) -> (Vec<OcrLine>, Captured) {
        let read = lines
            .iter()
            .map(|(text, x, y)| OcrLine { text: (*text).into(), x: *x, y: *y, w: 40, h: 14 })
            .collect();
        let cap = Captured {
            rgb: vec![0; 512 * 201 * 3],
            width: 512,
            height: 201,
            source: "test".into(),
            full_height: 1440,
            origin: (1024, 374),
        };
        (read, cap)
    }

    #[test]
    fn a_signature_is_read_without_its_icon_but_not_from_anything() {
        // What the player sees on the panel while the icon goes unrecognised,
        // spelled both ways the reader spells it, and with the icon itself
        // read as a character of its own.
        let (lines, cap) = framed(&[("11,700", 230, 95)]);
        assert_eq!(signature_in_text(&lines, &cap), Some(11700.0));
        let (lines, cap) = framed(&[("11.700", 230, 95)]);
        assert_eq!(signature_in_text(&lines, &cap), Some(11700.0));
        let (lines, cap) = framed(&[("? 16.720", 230, 95)]);
        assert_eq!(signature_in_text(&lines, &cap), Some(16720.0));

        // The nearest to the middle of the area wins, because that is where
        // the badge is printed and the rest of the HUD is not.
        let (lines, cap) = framed(&[("2,000", 240, 100), ("48,300", 10, 8)]);
        assert_eq!(signature_in_text(&lines, &cap), Some(2000.0));

        // A distance, a percentage and a speed are numbers too, and none of
        // them is a signature.
        let (lines, cap) = framed(&[("10.4km", 240, 100), ("98%", 250, 90), ("0 m/s", 230, 110)]);
        assert_eq!(signature_in_text(&lines, &cap), None, "only a bare number counts");

        // Nor is every bare number: a signature is thousands, not a tally.
        let (lines, cap) = framed(&[("23", 250, 100)]);
        assert_eq!(signature_in_text(&lines, &cap), None);

        // A digit the reader turned into a letter is not read as the number
        // that is left over: 16,720 misread is nothing, never 1672.
        let (lines, cap) = framed(&[("16,72O", 230, 95)]);
        assert_eq!(signature_in_text(&lines, &cap), None, "a misread digit reads as nothing");
        let (lines, cap) = framed(&[("l5,600", 230, 95)]);
        assert_eq!(signature_in_text(&lines, &cap), None);
        // And a number that never was one: groups have to be groups.
        let (lines, cap) = framed(&[("16,72", 230, 95)]);
        assert_eq!(signature_in_text(&lines, &cap), None);
    }

    /// Every scan-mode screenshot, scored against the value in its own name.
    ///
    ///     4.10.0-crusader_starrunner-scan_mode-6800-1.jpg      → 6800
    ///     4.10.0-crusader_starrunner-scan_mode-4612_11490_4193-3.jpg → three
    ///     4.10.0-argo_mole-scan_mode--none-2.png               → nothing to find
    ///
    ///     cargo test --release --lib scan_corpus -- --ignored --nocapture
    #[test]
    #[ignore]
    fn scan_corpus() {
        let models = test_models_dir();
        let text = engine_from_dir(&models).unwrap();
        let digits = digit_engine_from_dir(&models).unwrap();
        let reader = Reader { text: &text, digits: &digits };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../screenshots");
        let mut files: Vec<String> = std::fs::read_dir(&root)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
            .filter(|n| n.contains("scan_mode"))
            .collect();
        files.sort();

        let (mut right, mut missed, mut wrong) = (0, 0, 0);
        for file in &files {
            // The name says what is in the picture: "-6800-1", "-none-2",
            // or several joined by underscores.
            let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file);
            let part = stem.rsplit("scan_mode-").next().unwrap_or("");
            let wanted: Vec<f64> = part
                .trim_start_matches('-')
                .split(['-', '_'])
                .filter_map(|piece| piece.parse::<f64>().ok())
                .filter(|v| *v >= 500.0)
                .collect();

            let img = image::open(root.join(file)).unwrap().into_rgb8();
            // Every one of these is the game's own window — a 49-inch
            // ultrawide is one screen — so all of them are framed the way the
            // client frames what it reads, from a frame laid out the way the
            // stream sends one.
            let frame = crate::capture::Frame::from_rgb(img.as_raw(), img.width(), img.height());
            let framed = frame.crop_rgb(ScanRegion::default()).unwrap();
            let started = Instant::now();
            let badges = find_badges(&reader, &framed);
            for b in &badges {
                println!("     read {:?} at {},{} {}x{}", b.text, b.x, b.y, b.w, b.h);
            }
            let mut found: Vec<f64> = badges.iter().map(|b| b.value).collect();
            // As the live scan does: the area read as text when no badge was.
            if found.is_empty() {
                let lines = run_ocr(reader.text, &framed).unwrap();
                found.extend(signature_in_text(&lines, &framed));
            }

            let mut hits = 0;
            for want in &wanted {
                if found.contains(want) {
                    hits += 1;
                } else {
                    missed += 1;
                }
            }
            let extra = found.iter().filter(|v| !wanted.contains(v)).count();
            wrong += extra;
            right += hits;
            let verdict = if hits == wanted.len() && extra == 0 { "ok  " } else { "MISS" };
            println!(
                "{verdict} {file:52} want {wanted:?} found {found:?} ({} ms)",
                started.elapsed().as_millis()
            );
        }
        println!("\n{right} read, {missed} missed, {wrong} that were never there");
    }

    /// Real captures from screenshots/ — needs the OCR models, so it is
    /// opt-in:  cargo test --release --lib scan -- --ignored
    #[test]
    #[ignore]
    fn corpus_signatures() {
        let expected = [
            ("4.10.0-argo_mole-scanning_signature-a.jpg", 2000.0),
            ("4.10.0-argo_mole-scanning_signature-b.jpg", 15600.0),
            // Cyan HUD, whole 5120×1440 desktop with the game centred.
            ("4.10.0-anvil-f7c-m-scanning-signature.png", 10200.0),
        ];
        let models = test_models_dir();
        let text = engine_from_dir(&models).expect("OCR models present");
        let digits = digit_engine_from_dir(&models).expect("OCR models present");
        let engine = Reader { text: &text, digits: &digits };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../screenshots");
        for (file, want) in expected {
            let img = image::open(root.join(file)).unwrap().into_rgb8();
            let cap = Captured { rgb: img.as_raw().clone(), width: img.width(), height: img.height(), source: file.into(), full_height: img.height(), origin: (0, 0) };
            let result = analyze(&engine, &cap.clone(), Instant::now()).unwrap();
            assert_eq!(result.signature, Some(want), "{file}");
            assert_eq!(result.badges.len(), 1, "{file}: exactly one badge");

            // And again through the crop the client actually reads, which is
            // the one place a badge has to survive: whole-frame reads are a
            // debugging convenience, the framed area is the product.
            let frame = crate::capture::Frame::from_rgb(&cap.rgb, cap.width, cap.height);
            let framed = frame.crop_rgb(ScanRegion::default()).unwrap();
            let result = analyze(&engine, &framed, Instant::now()).unwrap();
            println!("{file}: framed {}×{} -> {:?}", framed.width, framed.height, result.signature);
            assert_eq!(result.signature, Some(want), "{file}, framed area");
        }
    }

    #[test]
    fn pin_template_scoring() {
        // The template itself scores 1, and a solid block half that. The
        // floor sits below a solid block on purpose: the same pin scores
        // anywhere from 0.45 to 0.89 depending on the ship whose HUD drew it,
        // so a score high enough to exclude a block would exclude a Pisces.
        // What tells a badge from a block is that a badge has a number beside
        // it — see PIN_MIN_SCORE.
        let (w, h) = (PIN_TEMPLATE[0].len(), PIN_TEMPLATE.len());
        let exact: Vec<bool> = PIN_TEMPLATE.iter().flat_map(|r| r.bytes().map(|c| c == b'#')).collect();
        assert!((pin_score_mask(&exact, w, h) - 1.0).abs() < 1e-6);
        assert!((pin_score_mask(&vec![true; 20 * 20], 20, 20) - 0.5).abs() < 0.01);
        assert!(pin_score_mask(&exact, w, h) > pin_score_mask(&vec![true; 20 * 20], 20, 20));
        // Resampling keeps the score: the template drawn at 2× still matches.
        let big: Vec<bool> = (0..h * 2).flat_map(|y| (0..w * 2).map(move |x| PIN_TEMPLATE[y / 2].as_bytes()[x / 2] == b'#')).collect();
        assert!(pin_score_mask(&big, w * 2, h * 2) > 0.99);
    }

    #[test]
    fn plates_are_found_by_their_outline() {
        // A dark frame with a lighter 80×19 plate, a brighter lit square on
        // it for the icon, and lit specks about it that are no plate.
        let (w, h) = (400u32, 120u32);
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        let mut paint = |x0: u32, y0: u32, pw: u32, ph: u32, c: [u8; 3]| {
            for y in y0..y0 + ph {
                for x in x0..x0 + pw {
                    let i = ((y * w + x) * 3) as usize;
                    rgb[i..i + 3].copy_from_slice(&c);
                }
            }
        };
        paint(0, 0, w, h, [8, 74, 66]);
        paint(150, 50, 80, 19, [51, 120, 112]);
        paint(155, 53, 13, 13, [100, 255, 240]);
        paint(40, 20, 12, 12, [100, 255, 240]);
        paint(300, 80, 30, 2, [100, 255, 240]);
        let cap = Captured { rgb, width: w, height: h, source: "test".into(), full_height: 1440, origin: (0, 0) };
        let plates = find_plates(&cap);
        assert_eq!(plates.len(), 1, "one plate");
        let p = &plates[0];
        assert!((p.x - 150).abs() <= 2 && (p.y - 50).abs() <= 2 && (p.w - 80).abs() <= 3 && (p.h - 19).abs() <= 2, "{},{} {}x{}", p.x, p.y, p.w, p.h);
        // The number starts past the icon, not at the plate's edge.
        let skip = icon_end(&cap, p);
        assert!((18..=26).contains(&skip), "skip {skip}");
    }

    #[test]
    fn a_digit_read_as_a_pin_is_part_of_the_number() {
        let badge = |x, y, value: f64| Badge { x, y, w: 20, h: 22, shape: 0.6, value, text: value.to_string() };
        // The real pin at 100, the "8" mistaken for one at 125, nearer the
        // middle so first; and an unrelated contact on another row.
        let found = within_one_number(vec![badge(125, 50, 570.0), badge(100, 50, 8570.0), badge(300, 200, 2000.0)], 150);
        let values: Vec<f64> = found.iter().map(|b| b.value).collect();
        assert_eq!(values, vec![8570.0, 2000.0]);
        // Two contacts side by side, further apart than a strip, are both kept.
        let found = within_one_number(vec![badge(100, 50, 4612.0), badge(400, 50, 11490.0)], 150);
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn badge_numbers() {
        assert_eq!(badge_number("V 15,600"), Some(15600.0));
        assert_eq!(badge_number("2,000"), Some(2000.0));
        assert_eq!(badge_number("15.600"), Some(15600.0));
        assert_eq!(badge_number("SCAN"), None);
        assert_eq!(badge_number("99%"), None);
        assert_eq!(badge_number("7.4km"), None);
        assert_eq!(badge_number("11.8 C"), None);
        assert_eq!(badge_number("104,500"), Some(104500.0), "two groups");
        assert_eq!(badge_number("960"), Some(960.0));
        // A digit the reader made out of the pin beside the number, fused to
        // the front of it. No signature is a million, so the range catches it.
        assert_eq!(badge_number("715,600"), None);
        assert_eq!(badge_number("1,234,500"), None);
        // The comma lost, or specks of the plate's edge read as dots.
        assert_eq!(badge_number("3400"), Some(3400.0));
        assert_eq!(badge_number(".2.000."), Some(2000.0));
        assert_eq!(badge_number("3,,400"), Some(3400.0));
        assert_eq!(badge_number("715600"), None);
        assert_eq!(badge_number("16.7"), None);
        assert!(is_hud(220, 120, 30)); // amber pin
        assert!(is_hud(64, 202, 202)); // cyan pin (F7C-M HUD)
        assert!(!is_hud(200, 200, 200)); // grey
        assert!(!is_hud(40, 70, 70)); // dark cockpit teal
    }
}
