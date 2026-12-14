//! PNG output. The canvas is drawn in vertical tiles on several threads, then written
//! row by row, so very long models do not need one enormous drawing surface.

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};

use crate::font::{self, Outline, Seg};
use crate::layout::{COLUMN, GUTTER, Item, RenderOptions, Rgb, Scene, text_origin};
use crate::{Error, Result};

/// Width in pixels and RGB rows of one rendered tile.
type Tile = (usize, Vec<u8>);

/// Model positions per tile.
const TILE_COLUMNS: usize = 128;

fn paint(color: Rgb, aa: bool) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(color[0], color[1], color[2], 255);
    p.anti_alias = aa;
    p
}

/// Fill an outline after mapping font units to canvas units: X = ax*x + bx, Y = ay*y + by.
fn fill_outline(pm: &mut Pixmap, g: &Outline, map: [f64; 4], color: Rgb, ratio: f32) {
    let [ax, bx, ay, by] = map;
    let px = |x: f32| (ax * x as f64 + bx) as f32;
    let py = |y: f32| (ay * y as f64 + by) as f32;
    let mut pb = PathBuilder::new();
    for s in &g.segs {
        match *s {
            Seg::Move(x, y) => pb.move_to(px(x), py(y)),
            Seg::Line(x, y) => pb.line_to(px(x), py(y)),
            Seg::Quad(x1, y1, x, y) => pb.quad_to(px(x1), py(y1), px(x), py(y)),
            Seg::Cubic(x1, y1, x2, y2, x, y) => pb.cubic_to(px(x1), py(y1), px(x2), py(y2), px(x), py(y)),
            Seg::Close => pb.close(),
        }
    }
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, &paint(color, true), FillRule::Winding, Transform::from_scale(ratio, ratio), None);
    }
}

/// Draw one item into a tile whose left edge is at canvas x = `x0` and which is `tw` wide.
fn draw(pm: &mut Pixmap, item: &Item, x0: f64, tw: f64, height: f64, ratio: f32) {
    match item {
        Item::Rect { x, y, w, h, color } => {
            let (l, r) = ((x - x0).max(0.0), (x + w - x0).min(tw));
            let (t, b) = (y.max(0.0), (y + h).min(height));
            if r > l && b > t {
                if let Some(rect) = Rect::from_ltrb(l as f32, t as f32, r as f32, b as f32) {
                    pm.fill_rect(rect, &paint(*color, false), Transform::from_scale(ratio, ratio), None);
                }
            }
        }
        Item::Glyph { ch, x, y, w, h, color } => {
            let Some(g) = font::letter().glyph(*ch) else { return };
            let [bx0, by0, bx1, by1] = g.bbox.map(|v| v as f64);
            if *h <= 0.0 || bx1 <= bx0 || by1 <= by0 {
                return;
            }
            let (sx, sy) = (w / (bx1 - bx0), h / (by1 - by0));
            fill_outline(pm, g, [sx, x - x0 - bx0 * sx, -sy, y + by1 * sy], *color, ratio);
        }
        Item::Text { s, x, y, size, halign, valign, color } => {
            let f = font::label();
            let (mut cx, baseline, scale) = text_origin(f, s, *x, *y, *size, *halign, *valign);
            for c in s.chars() {
                if let Some(g) = f.glyph(c) {
                    fill_outline(pm, g, [scale, cx - x0, -scale, baseline], *color, ratio);
                    cx += g.advance as f64 * scale;
                }
            }
        }
    }
}

/// Render tile `t` and return its pixels as RGB rows.
fn tile(scene: &Scene, t: usize, ratio: u32) -> Option<Tile> {
    let first = t * TILE_COLUMNS;
    let last = (first + TILE_COLUMNS).min(scene.columns.len());
    // tile 0 also holds the left margin
    let x0 = if t == 0 { 0.0 } else { GUTTER + first as f64 * COLUMN };
    let x1 = GUTTER + last as f64 * COLUMN;
    let tw = x1 - x0;
    let (pw, ph) = ((tw as u32) * ratio, (scene.height as u32) * ratio);
    let mut pm = Pixmap::new(pw, ph)?;
    pm.fill(tiny_skia::Color::WHITE);
    // neighbours can reach one unit into this tile
    for col in &scene.columns[first.saturating_sub(1)..(last + 1).min(scene.columns.len())] {
        for item in col {
            draw(&mut pm, item, x0, tw, scene.height, ratio as f32);
        }
    }
    for item in &scene.global {
        draw(&mut pm, item, x0, tw, scene.height, ratio as f32);
    }
    let mut rgb = Vec::with_capacity(pw as usize * ph as usize * 3);
    for p in pm.data().chunks_exact(4) {
        rgb.extend_from_slice(&p[..3]);
    }
    Some((pw as usize, rgb))
}

pub fn png(scene: &Scene, opts: &RenderOptions) -> Result<Vec<u8>> {
    let err = |m: &str| Error::Unsupported(format!("cannot render image: {m}"));
    let ratio = opts.pixel_ratio.clamp(1, 8);
    let ntiles = scene.columns.len().div_ceil(TILE_COLUMNS).max(1);
    let next = AtomicUsize::new(0);
    let nthreads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(ntiles);
    let mut tiles: Vec<(usize, Option<Tile>)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..nthreads)
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let t = next.fetch_add(1, Ordering::Relaxed);
                        if t >= ntiles {
                            return out;
                        }
                        out.push((t, tile(scene, t, ratio)));
                    }
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    tiles.sort_by_key(|t| t.0);
    let tiles: Vec<Tile> = tiles.into_iter().map(|t| t.1.ok_or_else(|| err("image too large"))).collect::<Result<_>>()?;

    let width: usize = tiles.iter().map(|t| t.0).sum();
    let height = scene.height as usize * ratio as usize;
    if width > i32::MAX as usize {
        return Err(err("image too wide for PNG"));
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width as u32, height as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header().map_err(|e| err(&e.to_string()))?;
        let mut stream = writer.stream_writer().map_err(|e| err(&e.to_string()))?;
        for y in 0..height {
            for (tw, rgb) in &tiles {
                stream.write_all(&rgb[y * tw * 3..(y + 1) * tw * 3]).map_err(|e| err(&e.to_string()))?;
            }
        }
        stream.finish().map_err(|e| err(&e.to_string()))?;
    }
    Ok(out)
}
