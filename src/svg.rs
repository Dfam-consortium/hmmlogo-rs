//! SVG output. Letters and labels are drawn from glyph outlines defined once and reused,
//! so the file needs no fonts and letters keep their exact heights at any zoom.

use std::collections::BTreeSet;
use std::fmt::Write;

use crate::font::{self, Outline, Seg};
use crate::layout::{Item, Rgb, Scene, text_origin};

fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

fn color(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Path data after mapping font units: X = ax*x + bx, Y = ay*y + by.
fn path(g: &Outline, map: [f64; 4], digits: usize) -> String {
    let [ax, bx, ay, by] = map;
    let p = |x: f32, y: f32| {
        let f = |v: f64| {
            let s = format!("{v:.digits$}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        format!("{} {}", f(ax * x as f64 + bx), f(ay * y as f64 + by))
    };
    let mut d = String::new();
    for s in &g.segs {
        match *s {
            Seg::Move(x, y) => write!(d, "M{}", p(x, y)),
            Seg::Line(x, y) => write!(d, "L{}", p(x, y)),
            Seg::Quad(x1, y1, x, y) => write!(d, "Q{} {}", p(x1, y1), p(x, y)),
            Seg::Cubic(x1, y1, x2, y2, x, y) => write!(d, "C{} {} {}", p(x1, y1), p(x2, y2), p(x, y)),
            Seg::Close => write!(d, "Z"),
        }
        .unwrap();
    }
    d
}

pub fn write(scene: &Scene) -> String {
    let items = || scene.columns.iter().flatten().chain(&scene.global);
    let (mut letters, mut chars) = (BTreeSet::new(), BTreeSet::new());
    for item in items() {
        match item {
            Item::Glyph { ch, .. } => {
                letters.insert(*ch);
            }
            Item::Text { s, .. } => chars.extend(s.chars()),
            Item::Rect { .. } => {}
        }
    }
    let (lf, tf) = (font::letter(), font::label());
    let mut out = String::with_capacity(scene.columns.len() * 1500 + 4096);
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n<defs>\n",
        w = n(scene.width),
        h = n(scene.height)
    );
    // logo letters: outline normalised to a unit box, y down
    for &c in &letters {
        if let Some(g) = lf.glyph(c) {
            let [x0, y0, x1, y1] = g.bbox.map(|v| v as f64);
            if x1 > x0 && y1 > y0 {
                let (sx, sy) = (1.0 / (x1 - x0), 1.0 / (y1 - y0));
                let _ = writeln!(out, "<path id=\"L{}\" d=\"{}\"/>", c as u32, path(g, [sx, -x0 * sx, -sy, y1 * sy], 4));
            }
        }
    }
    // label characters: one em = one unit, baseline at y = 0
    for &c in &chars {
        if let Some(g) = tf.glyph(c) {
            let s = 1.0 / tf.units_per_em as f64;
            let _ = writeln!(out, "<path id=\"T{}\" d=\"{}\"/>", c as u32, path(g, [s, 0.0, -s, 0.0], 4));
        }
    }
    let _ = write!(out, "</defs>\n<rect width=\"{}\" height=\"{}\" fill=\"#ffffff\"/>\n<g shape-rendering=\"crispEdges\">\n", n(scene.width), n(scene.height));
    for item in items() {
        if let Item::Rect { x, y, w, h, color: c } = item {
            let _ = writeln!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", n(*x), n(*y), n(*w), n(*h), color(*c));
        }
    }
    out.push_str("</g>\n");
    for item in items() {
        match item {
            Item::Glyph { ch, x, y, w, h, color: c } => {
                if *h > 0.0 && lf.glyph(*ch).is_some() {
                    let _ = writeln!(out, "<use href=\"#L{}\" transform=\"translate({} {}) scale({} {})\" fill=\"{}\"/>", *ch as u32, n(*x), n(*y), n(*w), n(*h), color(*c));
                }
            }
            Item::Text { s, x, y, size, halign, valign, color: c } => {
                let (mut cx, baseline, scale) = text_origin(tf, s, *x, *y, *size, *halign, *valign);
                let _ = write!(out, "<g fill=\"{}\">", color(*c));
                for ch in s.chars() {
                    if let Some(g) = tf.glyph(ch) {
                        let _ = write!(out, "<use href=\"#T{}\" transform=\"translate({} {}) scale({})\"/>", ch as u32, n(cx), n(baseline), n(*size));
                        cx += g.advance as f64 * scale;
                    }
                }
                out.push_str("</g>\n");
            }
            Item::Rect { .. } => {}
        }
    }
    out.push_str("</svg>\n");
    out
}
