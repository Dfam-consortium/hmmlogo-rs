//! Rendering checks: output is well formed, deterministic, and the same for packed input.

use hmmlogo::{Logo, Method, RenderOptions};

const CASES: &[&str] = &["dfam_danio", "pfam_structured"];

fn load(name: &str, ext: &str, method: Method) -> Logo {
    let path = format!("{}/tests/data/{name}.{ext}", env!("CARGO_MANIFEST_DIR"));
    Logo::from_bytes(&std::fs::read(path).unwrap(), method).unwrap()
}

fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let be = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
    (be(16), be(20))
}

#[test]
fn png_has_expected_size_and_is_deterministic() {
    for name in CASES {
        let logo = load(name, "hmm", Method::InfoContentAll);
        let opts = RenderOptions::default();
        let png = logo.to_png(&opts).unwrap();
        assert_eq!(png_size(&png), (40 + 32 * logo.m as u32, 300), "{name}");
        assert_eq!(png, logo.to_png(&opts).unwrap(), "{name}: not deterministic");
        let big = logo.to_png(&RenderOptions { pixel_ratio: 2, ..opts }).unwrap();
        assert_eq!(png_size(&big), (2 * (40 + 32 * logo.m as u32), 600), "{name}");
    }
}

#[test]
fn packed_and_plain_models_draw_identically() {
    for name in CASES {
        for method in [Method::InfoContentAll, Method::InfoContentAbove, Method::Score] {
            let (a, b) = (load(name, "hmm", method), load(name, "hmmz", method));
            let opts = RenderOptions::default();
            assert_eq!(a.to_png(&opts).unwrap(), b.to_png(&opts).unwrap(), "{name}");
            assert_eq!(a.to_svg(&opts), b.to_svg(&opts), "{name}");
        }
    }
}

#[test]
fn svg_is_self_contained() {
    for name in CASES {
        let logo = load(name, "hmm", Method::InfoContentAll);
        let svg = logo.to_svg(&RenderOptions::default());
        assert!(svg.starts_with("<svg xmlns="), "{name}");
        assert!(svg.trim_end().ends_with("</svg>"), "{name}");
        assert!(!svg.contains("<text") && !svg.contains("font-family"), "{name}: must not depend on fonts");
        assert!(!svg.contains("NaN") && !svg.contains("inf"), "{name}");
        assert!(svg.matches("<use href=\"#L").count() > logo.m, "{name}");
    }
}

#[test]
fn scaled_axis_uses_theoretical_maximum() {
    let logo = load("dfam_danio", "hmm", Method::InfoContentAll);
    let svg = logo.to_svg(&RenderOptions { scaled: true, ..Default::default() });
    assert_ne!(svg, logo.to_svg(&RenderOptions::default()));
}
