//! Drop-in replacement for HMM_Logos' `webGenLogoImage.pl`: reads one model from a file
//! or standard input and writes its logo PNG to standard output. No temporary file is
//! used. Also accepts hmmpack blobs.
#![allow(non_snake_case)]

use std::io::{Read, Write};
use std::process::ExitCode;

use hmmlogo::{Logo, Method, RenderOptions};

fn run(file: Option<&String>) -> Result<(), Box<dyn std::error::Error>> {
    let data = match file {
        Some(f) => std::fs::read(f).map_err(|e| format!("{f}: {e}"))?,
        None => {
            let mut v = Vec::new();
            std::io::stdin().read_to_end(&mut v)?;
            v
        }
    };
    let png = Logo::from_bytes(&data, Method::InfoContentAll)?.to_png(&RenderOptions::default())?;
    std::io::stdout().write_all(&png)?;
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() > 1 || args.first().is_some_and(|a| a == "-h" || a == "--help") {
        eprintln!("usage: webGenLogoImage [file.hmm | file.hmmz] > logo.png\n\nReads the model from standard input when no file is given.");
        return ExitCode::from(2);
    }
    match run(args.first()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("webGenLogoImage: {e}");
            ExitCode::FAILURE
        }
    }
}
