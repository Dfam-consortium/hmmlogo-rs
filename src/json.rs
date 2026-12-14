//! JSON output in the layout of `Bio::HMM::Logo::hmmToLogo`, including its number
//! formats: values that Perl stored as formatted strings are JSON strings here too.

use std::fmt::Write;

use crate::fmt::{fixed, number};
use crate::{Logo, Method};

/// One row as `"X:0.123"` strings, sorted by value and then by letter.
fn row(out: &mut String, symbols: &[u8], vals: &[f32]) {
    let mut order: Vec<usize> = (0..vals.len()).collect();
    order.sort_by(|&a, &b| vals[a].partial_cmp(&vals[b]).unwrap_or(std::cmp::Ordering::Equal).then(symbols[a].cmp(&symbols[b])));
    out.push('[');
    for (n, &j) in order.iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        let _ = write!(out, "\"{}:{}\"", symbols[j] as char, fixed(vals[j] as f64, 3));
    }
    out.push(']');
}

fn list(out: &mut String, key: &str, items: impl Iterator<Item = String>) {
    let _ = write!(out, "\"{key}\":[");
    for (n, s) in items.enumerate() {
        if n > 0 {
            out.push(',');
        }
        out.push_str(&s);
    }
    out.push_str("],");
}

pub fn write(logo: &Logo, processing: &str) -> String {
    let symbols = logo.alphabet.symbols();
    let k = logo.k;
    let (max_obs, min_obs) = logo.observed_range();

    let mut out = String::with_capacity(logo.m * k * 24);
    out.push('{');
    let _ = write!(out, "\"alphabet\":\"{}\",", logo.alphabet.name());
    let _ = write!(out, "\"height_calc\":\"{}\",", logo.method.name());
    let _ = write!(out, "\"processing\":\"{processing}\",");
    let _ = write!(out, "\"max_height_theory\":{},", if logo.method == Method::Score { "-1".into() } else { number(logo.max_height_theory as f64) });
    let _ = write!(out, "\"max_height_obs\":{},", max_obs.map_or("0".into(), |s| format!("\"{s}\"")));
    let _ = write!(out, "\"min_height_obs\":\"{}\",", min_obs.unwrap_or("0".into()));
    list(&mut out, "ali_map", logo.ali_map.iter().map(|v| v.to_string()));
    list(&mut out, "mmline", logo.mmline.iter().map(|&b| if b { "1".into() } else { "0".into() }));
    list(&mut out, "insert_probs", logo.insert_probs.iter().map(|&v| format!("\"{}\"", fixed(v as f64, 2))));
    list(&mut out, "insert_lengths", logo.insert_lengths.iter().map(|&v| number(fixed(v as f64, 1).parse().unwrap_or(f64::NAN))));
    list(&mut out, "delete_probs", logo.occupancy.iter().map(|&v| format!("\"{}\"", fixed(v as f64, 2))));
    let mut rows = |key: &str, vals: &[f32]| {
        let _ = write!(out, "\"{key}\":[");
        for (i, r) in vals.chunks_exact(k).enumerate() {
            if i > 0 {
                out.push(',');
            }
            row(&mut out, symbols, r);
        }
        out.push_str("],");
    };
    // For the score method Perl still emits the key, with an empty list.
    rows("probs_arr", logo.probs.as_deref().unwrap_or(&[]));
    rows("height_arr", &logo.heights);
    out.pop();
    out.push('}');
    out
}
