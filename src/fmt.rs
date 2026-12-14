//! Number formats shared by the JSON and the drawings (they follow Bio::HMM::Logo).

/// `sprintf("%.<d>f")` of a float promoted to double, with Perl's spelling of infinities.
pub fn fixed(x: f64, decimals: usize) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Inf".into() } else { "-Inf".into() }
    } else {
        format!("{x:.decimals$}")
    }
}

/// A number as Perl's JSON encoders print it (`%.15g`); `null` if not finite.
pub fn number(x: f64) -> String {
    if !x.is_finite() {
        return "null".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    let sci = format!("{x:.14e}");
    let (mant, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let trim = |s: &str| -> String {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
    };
    if (-5..15).contains(&exp) {
        trim(&format!("{:.*}", (14 - exp).max(0) as usize, x))
    } else {
        format!("{}e{}{:02}", trim(mant), if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_like_perl() {
        assert_eq!(number(2.0), "2");
        assert_eq!(number(1.2), "1.2");
        assert_eq!(number(10.0), "10");
        assert_eq!(number(6.453114986419678), "6.45311498641968");
        assert_eq!(number(0.0), "0");
        assert_eq!(number(-1.0), "-1");
        assert_eq!(number(1e20), "1e+20");
        assert_eq!(number(f64::INFINITY), "null");
        assert_eq!(fixed(0.0625, 3), "0.062");
        assert_eq!(fixed(f64::NEG_INFINITY, 3), "-Inf");
    }
}
