//! Glyph outlines from the embedded Source Code Pro fonts (SIL Open Font License).

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

/// One glyph in font units (y up).
pub struct Outline {
    pub segs: Vec<Seg>,
    /// x_min, y_min, x_max, y_max of the outline.
    pub bbox: [f32; 4],
    pub advance: f32,
}

pub struct Font {
    pub units_per_em: f32,
    /// Height of a digit above the baseline, used to place labels consistently.
    pub digit_height: f32,
    glyphs: HashMap<char, Outline>,
}

impl Font {
    pub fn glyph(&self, c: char) -> Option<&Outline> {
        self.glyphs.get(&c)
    }
}

struct Collect(Vec<Seg>);

impl ttf_parser::OutlineBuilder for Collect {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Seg::Move(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Seg::Line(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.push(Seg::Quad(x1, y1, x, y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.push(Seg::Cubic(x1, y1, x2, y2, x, y));
    }
    fn close(&mut self) {
        self.0.push(Seg::Close);
    }
}

fn load(data: &'static [u8]) -> Font {
    let face = ttf_parser::Face::parse(data, 0).expect("embedded font is valid");
    let mut glyphs = HashMap::new();
    for c in ' '..='~' {
        let Some(id) = face.glyph_index(c) else { continue };
        let mut b = Collect(Vec::new());
        let bbox = face.outline_glyph(id, &mut b).map_or([0.0; 4], |r| [r.x_min as f32, r.y_min as f32, r.x_max as f32, r.y_max as f32]);
        glyphs.insert(c, Outline { segs: b.0, bbox, advance: face.glyph_hor_advance(id).unwrap_or(0) as f32 });
    }
    let digit_height = glyphs.get(&'0').map_or(0.0, |g| g.bbox[3]);
    Font { units_per_em: face.units_per_em() as f32, digit_height, glyphs }
}

/// Semibold face for labels.
pub fn label() -> &'static Font {
    static F: OnceLock<Font> = OnceLock::new();
    F.get_or_init(|| load(include_bytes!("../fonts/SourceCodePro-Semibold.ttf")))
}

/// Bold face for the logo letters.
pub fn letter() -> &'static Font {
    static F: OnceLock<Font> = OnceLock::new();
    F.get_or_init(|| load(include_bytes!("../fonts/SourceCodePro-Bold.ttf")))
}
