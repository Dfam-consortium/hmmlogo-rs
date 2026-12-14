//! Reference outputs. The `.hmmlogo*.txt` files were printed by HMMER 3.4's own `hmmlogo`
//! program, so they are an independent check of the calculations. The `.json` files were
//! written by hmmlogo-rs 0.1.0 and guard against unintended changes to the JSON.

use hmmlogo::{Logo, Method};

macro_rules! case {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!("data/", $name, ".hmm")).as_slice(),
            include_bytes!(concat!("data/", $name, ".hmmz")).as_slice(),
            include_str!(concat!("data/", $name, ".hmmlogo.txt")),
            include_str!(concat!("data/", $name, ".hmmlogo_score.txt")),
            include_str!(concat!("data/", $name, ".json")),
        )
    };
}

/// (name, HMM text, hmmpack blob, hmmlogo output, hmmlogo --height_score output, JSON)
type Case = (&'static str, &'static [u8], &'static [u8], &'static str, &'static str, &'static str);

const CASES: [Case; 2] = [case!("dfam_danio"), case!("pfam_structured")];

#[test]
fn values_match_hmmer_hmmlogo() {
    for (name, text, _, all, score, _) in CASES {
        assert_eq!(Logo::from_bytes(text, Method::InfoContentAll).unwrap().to_hmmlogo_text(), all, "{name}");
        assert_eq!(Logo::from_bytes(text, Method::Score).unwrap().to_hmmlogo_text(), score, "{name}");
    }
}

#[test]
fn packed_and_plain_models_give_the_same_logo() {
    for (name, text, blob, ..) in CASES {
        for method in [Method::InfoContentAll, Method::InfoContentAbove, Method::Score] {
            let a = Logo::from_bytes(text, method).unwrap().to_json();
            let b = Logo::from_bytes(blob, method).unwrap().to_json();
            assert_eq!(a, b, "{name} {method:?}");
        }
    }
}

#[test]
fn json_is_stable() {
    for (name, text, _, _, _, json) in CASES {
        assert_eq!(Logo::from_bytes(text, Method::InfoContentAll).unwrap().to_json(), json.trim_end(), "{name}");
    }
}

#[test]
fn json_has_the_expected_fields() {
    let (_, text, ..) = CASES[0];
    let logo = Logo::from_bytes(text, Method::InfoContentAll).unwrap();
    let json = logo.to_json();
    for key in ["alphabet", "height_calc", "processing", "max_height_theory", "max_height_obs", "min_height_obs", "ali_map", "mmline", "insert_probs", "insert_lengths", "delete_probs", "probs_arr", "height_arr"] {
        assert!(json.contains(&format!("\"{key}\":")), "{key}");
    }
    assert!(json.starts_with("{\"alphabet\":\"dna\""));
    assert!(json.contains("\"max_height_theory\":2,"));
    assert_eq!(logo.ali_map.len(), logo.m);
    // the score method has an empty probability list and a placeholder theoretical height
    let score = Logo::from_bytes(text, Method::Score).unwrap().to_json();
    assert!(score.contains("\"probs_arr\":[],") && score.contains("\"max_height_theory\":-1,"));
}

#[test]
fn model_without_alignment_map_is_rejected() {
    let (_, text, ..) = CASES[0];
    let no_map = String::from_utf8(text.to_vec()).unwrap().replacen("MAP   yes", "MAP   no", 1);
    assert!(Logo::from_bytes(no_map.as_bytes(), Method::InfoContentAll).is_err());
    assert!(Logo::from_bytes(b"not a model", Method::InfoContentAll).is_err());
}
