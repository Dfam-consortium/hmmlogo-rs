//! Geometry of the logo drawing, independent of the output format.
//!
//! The canvas is 300 units high and 32 units per model position, after a 40-unit left
//! margin: the same proportions as Skylign and Bio::HMM::Logo, so images fit the same
//! page layouts. Each letter is scaled so its outline is exactly as tall as its value.

use crate::fmt::{fixed, number};
use crate::{Alphabet, Logo, Method};

pub type Rgb = [u8; 3];

pub const HEIGHT: f64 = 300.0;
pub const COLUMN: f64 = 32.0;
pub const GUTTER: f64 = 40.0;
/// Top and bottom of the letter area.
const TOP: f64 = 16.0;
const BASE: f64 = 255.0;
const ROW: f64 = 15.0;

const GREY: Rgb = [0x99, 0x99, 0x99];
const DARK: Rgb = [0x66, 0x66, 0x66];
const WHITE: Rgb = [0xff, 0xff, 0xff];
const FAINT: Rgb = [0xdd, 0xdd, 0xdd];
const MASK: Rgb = [0xcc, 0xcc, 0xcc];

/// Options for PNG and SVG output.
#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    /// Scale the letter axis to the theoretical maximum height instead of the tallest
    /// observed stack (ignored for the score method).
    pub scaled: bool,
    /// Pixels per canvas unit for PNG output (1 = 300 pixels high, 2 = 600, ...).
    pub pixel_ratio: u32,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions { scaled: false, pixel_ratio: 1 }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum HAlign {
    Middle,
    End,
}

#[derive(Clone, Copy, PartialEq)]
pub enum VAlign {
    Top,
    Middle,
}

pub enum Item {
    /// Filled rectangle on whole-unit coordinates (drawn without antialiasing).
    Rect { x: f64, y: f64, w: f64, h: f64, color: Rgb },
    /// A logo letter whose outline exactly fills the box.
    Glyph { ch: char, x: f64, y: f64, w: f64, h: f64, color: Rgb },
    /// A label.
    Text { s: String, x: f64, y: f64, size: f64, halign: HAlign, valign: VAlign, color: Rgb },
}

pub struct Scene {
    pub width: f64,
    pub height: f64,
    /// Axes, rules and margin labels.
    pub global: Vec<Item>,
    /// Everything belonging to one model position.
    pub columns: Vec<Vec<Item>>,
}

fn hex(c: u32) -> Rgb {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

fn letter_color(alphabet: Alphabet, ch: u8) -> Rgb {
    let c = match alphabet {
        Alphabet::Amino => match ch {
            b'A' => 0xFF9966,
            b'C' => 0x009999,
            b'D' => 0xFF0000,
            b'E' => 0xCC0033,
            b'F' => 0x00FF00,
            b'G' => 0xf2f20c,
            b'H' => 0x660033,
            b'I' => 0xCC9933,
            b'K' => 0x663300,
            b'L' => 0xFF9933,
            b'M' => 0xCC99CC,
            b'N' => 0x336666,
            b'P' => 0x0099FF,
            b'Q' => 0x6666CC,
            b'R' => 0x990000,
            b'S' => 0x0000FF,
            b'T' => 0x00FFFF,
            b'V' => 0xFFCC33,
            b'W' => 0x66CC66,
            _ => 0x006600,
        },
        _ => match ch {
            b'A' => 0xcbf751,
            b'C' => 0x5ec0cc,
            b'G' => 0xffdf59,
            _ => 0xb51f16,
        },
    };
    hex(c)
}

/// Fill and text colour of a track cell: the first threshold the value passes wins.
fn cell(v: f64, passes: impl Fn(f64) -> [bool; 3], palette: [u32; 3]) -> (Rgb, Rgb) {
    let p = passes(v);
    if p[0] {
        (hex(palette[0]), WHITE)
    } else if p[1] {
        (hex(palette[1]), DARK)
    } else if p[2] {
        (hex(palette[2]), DARK)
    } else {
        (WHITE, DARK)
    }
}

const BLUES: [u32; 3] = [0x2171b5, 0x6baed6, 0xbdd7e7];
const REDS: [u32; 3] = [0xd7301f, 0xfc8d59, 0xfdcc8a];

pub fn scene(logo: &Logo, opts: &RenderOptions) -> Scene {
    let m = logo.m;
    let width = GUTTER + m as f64 * COLUMN;
    let symbols = logo.symbols();

    let (max_obs, _) = logo.observed_range();
    let mut max_height = max_obs.and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    if opts.scaled && logo.method != Method::Score {
        max_height = logo.max_height_theory as f64;
    }
    if !(max_height.is_finite() && max_height > 0.0) {
        max_height = 1.0;
    }
    let area = BASE - TOP;

    // ---- axes, rules and margin labels
    let mut global = Vec::new();
    let rule = |x: f64, y: f64, w: f64, h: f64| Item::Rect { x, y, w, h, color: GREY };
    let label = |s: &str, y: f64, size: f64, color: Rgb| Item::Text { s: s.to_string(), x: GUTTER - 7.0, y, size, halign: HAlign::End, valign: VAlign::Middle, color };
    global.push(rule(GUTTER, 0.0, width - GUTTER, 1.0));
    global.push(rule(GUTTER, 0.0, 1.0, HEIGHT));
    for (y, from) in [(BASE, GUTTER - 5.0), (BASE + ROW, GUTTER), (BASE + 2.0 * ROW, GUTTER)] {
        global.push(rule(from, y, width - from, 1.0));
    }
    global.push(rule(GUTTER - 5.0, TOP, 5.0, 1.0));
    global.push(rule(GUTTER - 5.0, (TOP + BASE) / 2.0, 5.0, 1.0));
    global.push(label(&fixed(max_height, 2), TOP, 10.0, DARK));
    global.push(label(&fixed(max_height / 2.0, 2), (TOP + BASE) / 2.0, 10.0, DARK));
    global.push(label("0", BASE, 10.0, DARK));
    global.push(label("bits", TOP + 14.0, 9.0, GREY));
    for (i, name) in ["occ", "ins", "len"].into_iter().enumerate() {
        global.push(label(name, BASE + ROW * i as f64 + 8.0, 9.0, GREY));
    }

    // ---- one group of items per model position
    let mut columns = Vec::with_capacity(m);
    for i in 0..m {
        let x0 = GUTTER + i as f64 * COLUMN;
        let mut items = Vec::new();
        items.push(rule(x0, 0.0, 1.0, 5.0));
        items.push(Item::Rect { x: x0, y: BASE, w: 1.0, h: 3.0 * ROW, color: FAINT });
        items.push(Item::Text { s: (i + 1).to_string(), x: x0 + COLUMN / 2.0, y: 4.0, size: 10.0, halign: HAlign::Middle, valign: VAlign::Top, color: GREY });

        // tracks: occupancy, insert probability, expected insert length
        let occ = fixed(logo.occupancy[i] as f64, 2);
        let ins = fixed(logo.insert_probs[i] as f64, 2);
        let len = number(fixed(logo.insert_lengths[i] as f64, 1).parse().unwrap_or(f64::NAN));
        let num = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
        let cells = [
            (occ.clone(), cell(num(&occ), |v| [v < 0.75, v < 0.85, v < 0.95], BLUES)),
            (ins.clone(), cell(num(&ins), |v| [v > 0.1, v > 0.05, v > 0.03], REDS)),
            (len.clone(), cell(num(&len), |v| [v > 9.0, v > 7.0, v > 4.0], REDS)),
        ];
        for (r, (text, (fill, ink))) in cells.iter().enumerate() {
            let y = BASE + 1.0 + ROW * r as f64;
            if *fill != WHITE {
                items.push(Item::Rect { x: x0 + 1.0, y, w: COLUMN - 1.0, h: ROW - 1.0, color: *fill });
            }
            items.push(Item::Text { s: text.clone(), x: x0 + COLUMN / 2.0 + 0.5, y: y + 7.0, size: 10.0, halign: HAlign::Middle, valign: VAlign::Middle, color: *ink });
        }
        // a likely insertion is marked by a line between this position and the next
        let ins_fill = cells[1].1.0;
        if ins_fill != WHITE {
            items.push(Item::Rect { x: x0 + COLUMN, y: TOP, w: 1.0, h: area, color: ins_fill });
        }

        // letters, smallest at the bottom
        if logo.mmline[i] {
            items.push(Item::Rect { x: x0 + 1.0, y: TOP, w: COLUMN - 1.0, h: area, color: MASK });
        } else {
            let row = &logo.heights[i * logo.k..(i + 1) * logo.k];
            let mut order: Vec<usize> = (0..logo.k).collect();
            order.sort_by(|&a, &b| row[a].partial_cmp(&row[b]).unwrap_or(std::cmp::Ordering::Equal).then(symbols[a].cmp(&symbols[b])));
            let mut stacked = 0.0;
            for j in order {
                let v = row[j] as f64;
                if v.is_finite() && v > 0.01 {
                    let h = v / max_height * area;
                    stacked += h;
                    items.push(Item::Glyph { ch: symbols[j] as char, x: x0 + 2.0, y: BASE - stacked, w: COLUMN - 3.0, h, color: letter_color(logo.alphabet, symbols[j]) });
                }
            }
        }
        columns.push(items);
    }
    Scene { width, height: HEIGHT, global, columns }
}

/// Position of a label's first glyph origin: (x, baseline y, units-to-canvas scale).
pub fn text_origin(font: &crate::font::Font, s: &str, x: f64, y: f64, size: f64, halign: HAlign, valign: VAlign) -> (f64, f64, f64) {
    let scale = size / font.units_per_em as f64;
    let advance: f64 = s.chars().map(|c| font.glyph(c).map_or(0.0, |g| g.advance as f64)).sum::<f64>() * scale;
    let digit = font.digit_height as f64 * scale;
    let x = match halign {
        HAlign::Middle => x - advance / 2.0,
        HAlign::End => x - advance,
    };
    let baseline = match valign {
        VAlign::Top => y + digit,
        VAlign::Middle => y + digit / 2.0,
    };
    (x, baseline, scale)
}
