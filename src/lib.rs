//! Logo data for HMMER3 profile HMMs.
//!
//! Computes the values behind an HMM logo (letter heights, insert and occupancy tracks)
//! and writes them as the JSON that Skylign and Dfam's logo viewer read. The input may be
//! HMMER3 text or a blob written by `hmmpack`; both give identical output because
//! `hmmpack` restores every number exactly.
//!
//! The calculations follow HMMER's `hmmlogo.c` and `p7_hmm_CalculateOccupancy`, and the
//! JSON follows `Bio::HMM::Logo::hmmToLogo` (as packaged in Dfam's HMM_Logos). HMMER does
//! this arithmetic in single precision; the same operations are done here in the same
//! order and precision so that the rounded output matches.
//!
//! ```no_run
//! let data = std::fs::read("model.hmmz").unwrap();          // or model.hmm
//! let logo = hmmlogo::Logo::from_bytes(&data, hmmlogo::Method::InfoContentAll).unwrap();
//! println!("{}", logo.to_json());
//! ```

use hmmpack::Model;
use hmmpack::math::{exp, log};

mod fmt;
mod font;
mod json;
mod layout;
mod raster;
mod svg;

pub use layout::RenderOptions;

/// HMMER's `eslCONST_LOG2R` (1.44269504088896341): 1 / ln 2, the same double as `LOG2_E`.
const LOG2R: f64 = std::f64::consts::LOG2_E;

/// Swiss-Prot 50.8 amino acid background, as `p7_AminoFrequencies` (A..Y).
const AMINO_BG: [f32; 20] = [
    0.0787945, 0.0151600, 0.0535222, 0.0668298, 0.0397062, 0.0695071, 0.0229198, 0.0590092, 0.0594422, 0.0963728,
    0.0237718, 0.0414386, 0.0482904, 0.0395639, 0.0540978, 0.0683364, 0.0540687, 0.0673417, 0.0114135, 0.0304133,
];

#[derive(Debug)]
pub enum Error {
    /// The input could not be read as a model.
    Model(hmmpack::Error),
    /// The model lacks something the logo needs, or uses an unsupported layout.
    Unsupported(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Model(e) => write!(f, "{e}"),
            Error::Unsupported(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<hmmpack::Error> for Error {
    fn from(e: hmmpack::Error) -> Self {
        Error::Model(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn unsupported<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::Unsupported(msg.into()))
}

/// How letter heights are calculated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Column height is its relative entropy, split among all letters by probability.
    InfoContentAll,
    /// As above, but split only among letters more likely than background.
    InfoContentAbove,
    /// Each letter's height is its log-odds score in bits (can be negative).
    Score,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::InfoContentAll => "info_content_all",
            Method::InfoContentAbove => "info_content_above",
            Method::Score => "score",
        }
    }

    pub fn from_name(s: &str) -> Option<Method> {
        [Method::InfoContentAll, Method::InfoContentAbove, Method::Score].into_iter().find(|m| m.name() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alphabet {
    Rna,
    Dna,
    Amino,
}

impl Alphabet {
    /// Name used in the JSON (`rna`, `dna`, `aa`).
    pub fn name(self) -> &'static str {
        match self {
            Alphabet::Rna => "rna",
            Alphabet::Dna => "dna",
            Alphabet::Amino => "aa",
        }
    }

    fn symbols(self) -> &'static [u8] {
        match self {
            Alphabet::Rna => b"ACGU",
            Alphabet::Dna => b"ACGT",
            Alphabet::Amino => b"ACDEFGHIKLMNPQRSTVWY",
        }
    }
}

/// Logo values for one model. Per-position vectors have one entry per match state.
pub struct Logo {
    pub alphabet: Alphabet,
    pub method: Method,
    /// Alphabet size.
    pub k: usize,
    /// Model length.
    pub m: usize,
    /// Largest possible column height in bits (-1 for [`Method::Score`], as in Bio::HMM::Logo).
    pub max_height_theory: f32,
    /// M x K letter heights.
    pub heights: Vec<f32>,
    /// M x K match emission probabilities (not produced for [`Method::Score`]).
    pub probs: Option<Vec<f32>>,
    /// Relative entropy of each column in bits (zero for [`Method::Score`]).
    pub rel_ents: Vec<f32>,
    /// Probability of an insertion after each position.
    pub insert_probs: Vec<f32>,
    /// Expected length of that insertion, if it happens.
    pub insert_lengths: Vec<f32>,
    /// Probability that each match state is used. The JSON calls this `delete_probs`.
    pub occupancy: Vec<f32>,
    /// Positions masked in the model (`MM` annotation).
    pub mmline: Vec<bool>,
    /// Alignment column of each match state (`MAP` annotation).
    pub ali_map: Vec<i64>,
}

/// A stored value (-ln p scaled by 1e5, or -1 for `*`) as HMMER reads it:
/// `expf(-1.0 * atof(tok))`, i.e. the exponential of the argument rounded to single.
fn prob(v: i64) -> f32 {
    if v < 0 {
        return 0.0;
    }
    let arg = (-(v as f64 / 1e5)) as f32;
    exp(arg as f64) as f32
}

/// `eslCONST_LOG2R * log(x)` evaluated in double and stored in a float.
fn log2f(x: f32) -> f32 {
    (LOG2R * log(x as f64)) as f32
}

fn header_field<'a>(model: &'a Model, tag: &str) -> Option<&'a [u8]> {
    model.header.iter().find_map(|l| {
        let mut t = hmmpack::hmmio::tokens(l);
        (t.next() == Some(tag.as_bytes())).then(|| t.next()).flatten()
    })
}

impl Logo {
    /// Read a model from HMMER3 text or an hmmpack blob and compute its logo. If the text
    /// holds several models, the first is used.
    pub fn from_bytes(data: &[u8], method: Method) -> Result<Logo> {
        let first = if data.starts_with(b"HMMER3") { hmmpack::hmmio::split_models(data).first().copied().unwrap_or(data) } else { data };
        Logo::from_model(&hmmpack::load_model(first)?, method)
    }

    pub fn from_model(model: &Model, method: Method) -> Result<Logo> {
        let k = model.alpha.len();
        let m = model.ann.len();
        let alphabet = match header_field(model, "ALPH").map(|a| a.to_ascii_lowercase()).as_deref() {
            Some(b"dna") => Alphabet::Dna,
            Some(b"rna") => Alphabet::Rna,
            Some(b"amino") => Alphabet::Amino,
            _ => return unsupported("model has no supported ALPH line (DNA, RNA or amino)"),
        };
        if !model.alpha.iter().map(|a| a.as_slice()).eq(alphabet.symbols().iter().map(std::slice::from_ref)) {
            return unsupported("alphabet symbols do not match the ALPH line");
        }
        // Annotation columns after the match emissions depend on the file format version.
        let format = model.header.first().and_then(|l| l.strip_prefix(b"HMMER3/")).and_then(|l| l.first().copied());
        let (nfields, mm_col) = match format {
            // MAP, CONS, RF, MM, CS; CONS arrived in 3/e and MM in 3/f (HMMER p7_hmmfile.c).
            Some(b'f') => (5, Some(3)),
            Some(b'e') => (4, None),
            Some(b'a'..=b'd') => (3, None),
            _ => return unsupported("unsupported HMMER3 file format version"),
        };
        if model.ann.iter().any(|a| a.len() != nfields) {
            return unsupported("unexpected annotation fields on a match line");
        }
        if header_field(model, "MAP") != Some(b"yes") {
            return unsupported("model does not have an alignment map (required)");
        }
        let has_mm = header_field(model, "MM") == Some(b"yes");
        let mut ali_map = Vec::with_capacity(m);
        for a in &model.ann {
            let f = &a[0];
            if f.is_empty() || f.len() > 12 || !f.iter().all(u8::is_ascii_digit) {
                return unsupported("bad MAP value");
            }
            ali_map.push(f.iter().fold(0i64, |n, &b| n * 10 + (b - b'0') as i64));
        }
        let mmline = model.ann.iter().map(|a| has_mm && mm_col.is_some_and(|c| a[c] == b"m")).collect();

        let bg: Vec<f32> = match alphabet {
            Alphabet::Amino => AMINO_BG.to_vec(),
            _ => vec![1.0f32 / k as f32; k],
        };
        let mat: Vec<f32> = model.mat.iter().map(|&v| prob(v)).collect();

        // ---- letter heights (hmmlogo.c)
        let mut heights = vec![0.0f32; m * k];
        let mut rel_ents = vec![0.0f32; m];
        for i in 0..m {
            let p = &mat[i * k..(i + 1) * k];
            let h = &mut heights[i * k..(i + 1) * k];
            match method {
                Method::Score => {
                    for j in 0..k {
                        h[j] = log2f(p[j] / bg[j]);
                    }
                }
                Method::InfoContentAll | Method::InfoContentAbove => {
                    let mut re = 0.0f32;
                    let mut above = 0.0f32;
                    for j in 0..k {
                        if p[j] > 0.0 {
                            let logodds = log2f(p[j] / bg[j]);
                            re += p[j] * logodds;
                            if logodds > 0.0 {
                                above += p[j];
                            }
                        }
                    }
                    rel_ents[i] = re;
                    for j in 0..k {
                        h[j] = if method == Method::InfoContentAll {
                            re * p[j]
                        } else if p[j] > 0.0 && log2f(p[j] / bg[j]) > 0.0 {
                            re * p[j] / above
                        } else {
                            0.0
                        };
                    }
                }
            }
        }
        let max_height_theory = if method == Method::Score {
            -1.0
        } else {
            let min_p = bg.iter().fold(1.0f32, |a, &b| a.min(b));
            (LOG2R * log(1.0 / min_p as f64)) as f32
        };

        // ---- insert and occupancy tracks (hmmlogo_IndelValues, p7_hmm_CalculateOccupancy)
        // Transition order on each line: m->m m->i m->d i->m i->i d->m d->d.
        let t = |row: &[i64], x: usize| prob(row[x]);
        let node = |i: usize| &model.tr[(i - 1) * 7..i * 7]; // transitions out of node i (1-based)
        let mut insert_probs = vec![0.0f32; m];
        let mut insert_lengths = vec![0.0f32; m];
        for i in 1..m {
            insert_probs[i - 1] = t(node(i), 1);
            insert_lengths[i - 1] = 1.0f32 / (1.0f32 - t(node(i), 4));
        }
        let mut occupancy = vec![0.0f32; m];
        occupancy[0] = t(&model.tr0, 1) + t(&model.tr0, 0);
        for kk in 2..=m {
            let prev = occupancy[kk - 2];
            let n = node(kk - 1);
            let used = prev * (t(n, 0) + t(n, 1));
            // `(1.0 - mocc) * t` is evaluated in double in the C source
            occupancy[kk - 1] = (used as f64 + (1.0f64 - prev as f64) * t(n, 5) as f64) as f32;
        }

        Ok(Logo {
            alphabet,
            method,
            k,
            m,
            max_height_theory,
            heights,
            probs: (method != Method::Score).then_some(mat),
            rel_ents,
            insert_probs,
            insert_lengths,
            occupancy,
            mmline,
            ali_map,
        })
    }

    /// JSON in the layout of `Bio::HMM::Logo::hmmToLogoJson`.
    pub fn to_json(&self) -> String {
        json::write(self, "hmm")
    }

    /// The logo as a PNG image.
    pub fn to_png(&self, opts: &RenderOptions) -> Result<Vec<u8>> {
        raster::png(&layout::scene(self, opts), opts)
    }

    /// The logo as a self-contained SVG; letters and labels are vector outlines.
    pub fn to_svg(&self, opts: &RenderOptions) -> String {
        svg::write(&layout::scene(self, opts))
    }

    /// Tallest and lowest letter stacks as the JSON reports them (`None` if never above
    /// or below zero). As in Bio::HMM::Logo, each new extreme is rounded to three decimals
    /// before later columns are compared with it.
    pub fn observed_range(&self) -> (Option<String>, Option<String>) {
        let as_num = |s: &Option<String>| s.as_deref().map_or(0.0, |s| s.parse::<f64>().unwrap_or(if s.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY }));
        let (mut max_obs, mut min_obs): (Option<String>, Option<String>) = (None, None);
        for r in self.heights.chunks_exact(self.k) {
            let (mut pos, mut neg) = (0.0f64, 0.0f64);
            for &h in r {
                if h > 0.0 { pos += h as f64 } else { neg += h as f64 }
            }
            if pos > as_num(&max_obs) {
                max_obs = Some(fmt::fixed(pos, 3));
            }
            if neg < as_num(&min_obs) {
                min_obs = Some(fmt::fixed(neg, 3));
            }
        }
        (max_obs, min_obs)
    }

    /// Alphabet letters in model order.
    pub fn symbols(&self) -> &'static [u8] {
        self.alphabet.symbols()
    }

    /// The same values in the text layout printed by HMMER's `hmmlogo` program.
    pub fn to_hmmlogo_text(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        if self.method != Method::Score {
            let _ = writeln!(s, "max expected height = {:.2}", self.max_height_theory);
        }
        s.push_str("Residue heights\n");
        for i in 0..self.m {
            let _ = write!(s, "{}: ", i + 1);
            for j in 0..self.k {
                let _ = write!(s, "{:6.3} ", self.heights[i * self.k + j]);
            }
            if self.method != Method::Score {
                let _ = write!(s, " ({:6.3})", self.rel_ents[i]);
            }
            s.push('\n');
        }
        s.push_str("Indel values\n");
        for i in 0..self.m {
            let _ = writeln!(s, "{}: {:6.3} {:6.3} {:6.3}", i + 1, self.insert_probs[i], self.insert_lengths[i], self.occupancy[i]);
        }
        s
    }
}
