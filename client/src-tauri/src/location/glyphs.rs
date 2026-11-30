//! EXPERIMENT: reads the `r_DisplayInfo` debug text in the game's top-right
//! corner by matching glyph shapes rather than with the OCR models.
//!
//! The debug text is a fixed monospace pixel font, right-aligned at the same
//! x on every line, pure white with a dark shadow. Neural OCR drops its minus
//! signs and mixes up `.` and `,`; a cell-by-cell comparison against stored
//! shapes reads it exactly, and in a few milliseconds.
//!
//! Two sizes are on screen: about 7.5 px a character (the `Zone:` lines) and
//! about 6.6 px (the `Current player location` line). The font does not scale
//! with the screen: 1080p and 1440p measure the same, pixel for pixel.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Columns sampled across one character cell.
pub const SUB: usize = 8;
/// Rows sampled down one line, from two above the cap line to the descenders.
pub const ROWS: usize = 13;
const CELL: usize = SUB * ROWS;

/// The two fonts, by their pitch in pixels.
pub const FONTS: [(&str, f32); 2] = [("A", 7.5), ("B", 6.61)];

/// How much of the top-right corner the debug text can occupy.
pub const CORNER_W: f32 = 700.0;
/// r_DisplayInfo 2 adds `CamDir` on top and more lines in the middle, which
/// pushes the location and planet lines down to about 280 px.
pub const CORNER_H: f32 = 340.0;

/// Stored glyph shapes: font → character → cell.
///
/// A font can have variants, `A~sharp`: the same font as another game draws
/// it. With FSR upscaling (and its sharpening) the text comes out heavier,
/// with a dark rim and a dotted zero, and reads badly against the plain
/// shapes (Simon's 5120×1440 at FSR 66%, 2026-11-30). Each line is read with
/// whichever of its font's sets fits it best.
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Templates(pub BTreeMap<String, BTreeMap<String, Vec<f32>>>);

impl Templates {
    pub fn builtin() -> Templates {
        serde_json::from_str::<Templates>(include_str!("glyphs.json")).unwrap_or_default().complete()
    }

    /// Variants take the characters they were never shown from their font.
    pub fn complete(mut self) -> Templates {
        let variants: Vec<String> = self.0.keys().filter(|k| k.contains('~')).cloned().collect();
        for v in variants {
            let base = v.split('~').next().unwrap_or_default().to_string();
            let Some(base) = self.0.get(&base).cloned() else { continue };
            let set = self.0.entry(v).or_default();
            for (ch, cell) in base {
                set.entry(ch).or_insert(cell);
            }
        }
        self
    }

    /// The sets `font` can be read with: its own and its variants.
    fn sets<'a>(&'a self, font: &'a str) -> impl Iterator<Item = &'a BTreeMap<String, Vec<f32>>> + 'a {
        self.0.iter().filter(move |(k, _)| k.as_str() == font || k.split_once('~').is_some_and(|(b, _)| b == font)).map(|(_, v)| v)
    }
}

/// How white-text-like each pixel of the corner is, 0..1.
pub struct Ink {
    w: usize,
    h: usize,
    v: Vec<f32>,
    /// Pixels per font pixel: 1 at every resolution measured so far.
    pub scale: f32,
}

impl Ink {
    /// `rgb` is the corner, packed RGB.
    pub fn new(rgb: &[u8], w: usize, h: usize) -> Ink {
        let px = |x: usize, y: usize| {
            let i = (y * w + x) * 3;
            (rgb[i], rgb[i + 1], rgb[i + 2])
        };
        let mut v = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let (r, g, b) = px(x, y);
                let mn = r.min(g).min(b) as i32;
                let mx = r.max(g).max(b) as i32;
                // Neutral and bright: the overlay is pure white, signs and
                // lights behind it are cream or orange.
                if mx - mn >= 30 || mn <= 110 {
                    continue;
                }
                // And with its own dark shadow, which falls one pixel down
                // and right: a bright background pixel beside a letter has
                // the letter there, not shadow.
                let mut dark = 255i32;
                for (dx, dy) in [(1i32, 1i32), (1, 0), (0, 1)] {
                    let xx = (x as i32 + dx).clamp(0, w as i32 - 1) as usize;
                    let yy = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                    let (r, g, b) = px(xx, yy);
                    dark = dark.min(r.max(g).max(b) as i32);
                }
                // On snow or cloud the background is nearly as white as the
                // text (243 against 255), and the pixels beside a shadow pass
                // the test above: the text must stand above what lies around
                // it, three pixels out (the median of eight, so a stroke or
                // its shadow there does not count).
                let mut ring = [0i32; 8];
                for (k, (dx, dy)) in [(-3i32, -3i32), (0, -3), (3, -3), (-3, 0), (3, 0), (-3, 3), (0, 3), (3, 3)].into_iter().enumerate() {
                    let xx = (x as i32 + dx).clamp(0, w as i32 - 1) as usize;
                    let yy = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                    let (r, g, b) = px(xx, yy);
                    ring[k] = r.min(g).min(b) as i32;
                }
                ring.sort_unstable();
                // Only where most of the ring is bright: on a dark background
                // a thick letter's own strokes would hide it.
                if ring[3] > 170 && mn < (ring[3] + ring[4]) / 2 + 6 {
                    continue;
                }
                let bright = ((mn - 110) as f32 / 120.0).min(1.0);
                let contrast = ((mn - dark - 40) as f32 / 100.0).clamp(0.0, 1.0);
                v[y * w + x] = bright * contrast;
            }
        }
        Ink { w, h, v, scale: 1.0 }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let (xi, yi) = (x.floor(), y.floor());
        if xi < 0.0 || yi < 0.0 || xi as usize + 1 >= self.w || yi as usize >= self.h {
            return 0.0;
        }
        let (tx, ty) = (x - xi, y - yi);
        let (xi, yi) = (xi as usize, yi as usize);
        let row = |y: usize| {
            let y = y.min(self.h - 1);
            self.v[y * self.w + xi] * (1.0 - tx) + self.v[y * self.w + xi + 1] * tx
        };
        row(yi) * (1.0 - ty) + row(yi + 1) * ty
    }

    /// The top of each text line, found from rows dense with ink.
    pub fn line_tops(&self) -> Vec<f32> {
        let s = self.scale;
        let dense = (15.0 * s) as usize;
        let counts: Vec<usize> = (0..self.h).map(|y| self.v[y * self.w..(y + 1) * self.w].iter().filter(|v| **v > 0.5).count()).collect();
        let mut tops = Vec::new();
        let mut y = 0;
        while y < self.h {
            if counts[y] > dense {
                let start = y;
                while y < self.h && counts[y] > dense {
                    y += 1;
                }
                if (y - start) as f32 >= 6.0 * s {
                    // Anchored on the baseline: the run ends there.
                    tops.push(y as f32 - 8.0 * s);
                }
            }
            y += 1;
        }
        tops
    }

    fn cell(&self, top: f32, left: f32, pitch: f32) -> [f32; CELL] {
        let mut c = [0.0; CELL];
        for j in 0..ROWS {
            let y = top + (j as f32 - 2.0) * self.scale;
            for i in 0..SUB {
                c[j * SUB + i] = self.at(left + (i as f32 + 0.5) * pitch / SUB as f32 - 0.5, y);
            }
        }
        c
    }

    /// Ink on the boundaries between cells, for a right edge and pitch. The
    /// grid that puts the least ink on its boundaries is the line's grid.
    fn boundary_ink(&self, top: f32, right: f32, pitch: f32) -> f32 {
        let mut s = 0.0;
        for k in 1..60 {
            let x = right - k as f32 * pitch;
            for j in 0..9 {
                s += self.at(x, top + j as f32 * self.scale);
            }
        }
        s
    }

    /// The font and grid of the line at `top`: (font, pitch, right edge).
    /// Each font's pitch is searched a little either side of its nominal value.
    pub fn fit(&self, top: f32) -> (&'static str, f32, f32) {
        let s = self.scale;
        let r0 = self.w as f32 - 6.0 * s;
        let mut best: Option<(f32, &'static str, f32, f32)> = None;
        let try_grid = |best: &mut Option<(f32, &'static str, f32, f32)>, font: &'static str, p: f32, r: f32| {
            let score = self.boundary_ink(top, r, p);
            if best.is_none_or(|b| score < b.0) {
                *best = Some((score, font, p, r));
            }
        };
        // Coarse: pitch in 0.02 steps, edge in 0.2.
        for (font, nominal) in FONTS {
            for dp in (-16..=16).step_by(2) {
                let p = (nominal + dp as f32 * 0.01) * s;
                for dr in -20..=20 {
                    try_grid(&mut best, font, p, r0 + dr as f32 * 0.2 * s);
                }
            }
        }
        // Fine, around the coarse best.
        if let Some((_, font, p0, rc)) = best {
            for dp in -2..=2 {
                for dr in -4..=4 {
                    try_grid(&mut best, font, p0 + dp as f32 * 0.01 * s, rc + dr as f32 * 0.05 * s);
                }
            }
        }
        let (_, font, p, r) = best.unwrap_or((0.0, "A", 7.5 * s, r0));
        (font, p, r)
    }

    /// Every non-blank cell of a line, right to left, with its index from the
    /// right, up to `gap` blanks in a row.
    fn cells(&self, top: f32, pitch: f32, right: f32, gap: usize) -> Vec<(usize, Option<[f32; CELL]>)> {
        let mut out = Vec::new();
        let mut blanks = 0;
        for k in 0..120 {
            let left = right - (k + 1) as f32 * pitch;
            if left < 1.0 {
                break;
            }
            let c = self.cell(top, left, pitch);
            if c.iter().sum::<f32>() < 0.8 {
                out.push((k, None));
                blanks += 1;
                if blanks >= gap {
                    break;
                }
            } else {
                blanks = 0;
                out.push((k, Some(c)));
            }
        }
        out
    }

    /// Read the line at `top`.
    ///
    /// Where the line says what its characters can be, they are read again
    /// against only those: after `Pos:` on a `Zone:` line only a number, a
    /// unit or a gap can stand, so a bright background cannot make `5` an `S`.
    pub fn read_line(&self, top: f32, templates: &Templates) -> String {
        let (font, pitch, right) = self.fit(top);
        let line = |gap: usize| -> Vec<Option<[f32; CELL]>> { self.cells(top, pitch, right, gap).into_iter().rev().map(|(_, c)| c).collect() };
        let dist = |t: &[f32], c: &[f32; CELL]| t.iter().zip(c.iter()).map(|(a, b)| (a - b) * (a - b)).sum::<f32>();
        // The set whose shapes lie closest to this line's.
        let first = line(3);
        let fit = |set: &BTreeMap<String, Vec<f32>>| -> f32 {
            first.iter().flatten().map(|c| set.values().map(|t| dist(t, c)).fold(f32::INFINITY, f32::min)).sum()
        };
        let Some(set) = templates.sets(font).min_by(|a, b| fit(a).total_cmp(&fit(b))) else { return String::new() };
        let best = |c: &[f32; CELL], allowed: &dyn Fn(char) -> bool| {
            set.iter()
                .filter_map(|(ch, t)| ch.chars().next().filter(|c| allowed(*c)).map(|ch| (ch, t)))
                .map(|(ch, t)| (ch, dist(t, c)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(ch, _)| ch)
                .unwrap_or('?')
        };
        // Cells `from..to` read again against only the allowed characters.
        let read = |cells: &[Option<[f32; CELL]>], allowed: &dyn Fn(char) -> bool, from: usize, to: usize, chars: &mut Vec<char>| {
            for (i, cell) in cells.iter().enumerate().take(to).skip(from) {
                chars[i] = match cell {
                    None => ' ',
                    Some(c) => best(c, allowed),
                };
            }
        };
        let mut cells = first.clone();
        let mut chars = vec![' '; cells.len()];
        read(&cells, &|_| true, 0, cells.len(), &mut chars);
        // `CamDir: %3d %3d %4d FOV: …` (r_DisplayInfo 2) pads its numbers:
        // up to four blanks in a row, where every other line stops at three.
        let camdir = chars.iter().collect::<String>().contains("Focal");
        if camdir {
            cells = line(5);
            chars = vec![' '; cells.len()];
            read(&cells, &|_| true, 0, cells.len(), &mut chars);
        }
        let text: String = chars.iter().collect();
        let lead = text.len() - text.trim_start().len();
        // `Zone:` mostly read, or (a streak of light across the label,
        // `Zonc.-`) a `Pos:` and a length at the end, which no other line has.
        let zone_line = text.trim_start().get(..5).is_some_and(|z| z.chars().zip("Zone:".chars()).filter(|(a, b)| a == b).count() >= 4)
            || (text.trim_start().starts_with('Z') && text.contains(" Pos: ") && text.trim_end().ends_with('m'));
        if zone_line {
            // `Pos:`, or on snow `Pgs:` / `P0s:`: a P and a colon three on.
            let at = text[lead..].rfind("Pos:").or_else(|| {
                let t: Vec<char> = text[lead..].chars().collect();
                (5..t.len().saturating_sub(3)).rev().find(|&i| t[i] == 'P' && t[i + 3] == ':' && (t[i + 1] == 'o' || t[i + 2] == 's'))
            });
            if let Some(at) = at {
                // A line of this shape says `Zone: <name> Pos: <x> <y> <z>`;
                // the name is letters, digits, `_` and `-`, the rest numbers.
                for (i, ch) in "Zone: ".chars().enumerate() {
                    chars[lead + i] = ch;
                }
                for (i, ch) in "Pos:".chars().enumerate() {
                    chars[lead + at + i] = ch;
                }
                let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
                read(&cells, &name, lead + 6, lead + at.saturating_sub(1), &mut chars);
                // `SolarSystem_<digits>` names the shard: on snow `SglarSys_em`.
                let start = lead + 6;
                let solar = "SolarSystem";
                let looks = chars.get(start..start + solar.len()).is_some_and(|w| w.iter().zip(solar.chars()).filter(|(a, b)| **a == *b).count() >= 7);
                if looks && start + solar.len() + 1 < lead + at {
                    for (i, ch) in solar.chars().enumerate() {
                        chars[start + i] = ch;
                    }
                    chars[start + solar.len()] = '_';
                    read(&cells, &|c: char| c.is_ascii_digit(), start + solar.len() + 1, lead + at.saturating_sub(1), &mut chars);
                }
                let numeric = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | 'k' | 'm');
                read(&cells, &numeric, lead + at + 4, cells.len(), &mut chars);
            }
        }
        if camdir {
            // Between `CamDir:` and `FOV` only whole degrees stand.
            // The line starts `CamDir:`, seven cells, however they read
            // (`Ca:91-1` on a sharpened picture).
            let colon = lead + 6;
            if let Some(fov) = text.find("FO").filter(|&f| f > colon) {
                for (i, ch) in "CamDir:".chars().enumerate() {
                    chars[lead + i] = ch;
                }
                read(&cells, &|c: char| c.is_ascii_digit() || c == '-', colon + 1, fov, &mut chars);
                // A minus stands only before a digit: a streak of light
                // across the gaps reads `-134---0--151`.
                for i in colon + 1..fov {
                    if chars[i] == '-' && !chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
                        chars[i] = ' ';
                    }
                }
            }
        }
        chars.into_iter().collect::<String>().trim().to_string()
    }

    /// Read every line in the corner, top to bottom.
    pub fn read_all(&self, templates: &Templates) -> Vec<String> {
        self.line_tops().into_iter().map(|top| self.read_line(top, templates)).collect()
    }

    /// Training: add the cells of the line at `top`, whose text is `truth`, to `acc`.
    pub fn learn(&self, top: f32, truth: &str, acc: &mut BTreeMap<String, BTreeMap<String, Vec<Vec<f32>>>>) {
        let (font, pitch, right) = self.fit(top);
        for (k, ch) in truth.chars().rev().enumerate() {
            // `¤` marks a character the labeller is not sure of.
            if ch == ' ' || ch == '¤' {
                continue;
            }
            let c = self.cell(top, right - (k + 1) as f32 * pitch, pitch);
            acc.entry(font.to_string()).or_default().entry(ch.to_string()).or_default().push(c.to_vec());
        }
    }
}

/// Average what [`Ink::learn`] gathered into templates.
pub fn average(acc: BTreeMap<String, BTreeMap<String, Vec<Vec<f32>>>>) -> Templates {
    Templates(
        acc.into_iter()
            .map(|(font, chars)| {
                let chars = chars
                    .into_iter()
                    .map(|(ch, cells)| {
                        let n = cells.len() as f32;
                        let mut avg = vec![0.0; CELL];
                        for c in &cells {
                            for (a, v) in avg.iter_mut().zip(c) {
                                *a += v / n;
                            }
                        }
                        // Three decimals is plenty and keeps the file small.
                        (ch, avg.into_iter().map(|v| (v * 1000.0).round() / 1000.0).collect())
                    })
                    .collect();
                (font, chars)
            })
            .collect(),
    )
}

/// The corner of a frame the debug text lives in: (x, y, w, h) in frame pixels.
pub fn corner(frame_w: u32, frame_h: u32) -> (u32, u32, u32, u32) {
    let w = (CORNER_W as u32).min(frame_w);
    let h = (CORNER_H as u32).min(frame_h);
    (frame_w - w, 0, w, h)
}
