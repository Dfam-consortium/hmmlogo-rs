//! Drop-in replacement for HMM_Logos' `genLogoImageAndJson.pl`: writes LOGO.json and
//! LOGO.png for one model into the current directory. Also accepts hmmpack blobs.
#![allow(non_snake_case)]

use std::process::ExitCode;

use hmmlogo::{Logo, Method, RenderOptions};

fn run(file: &str) -> Result<(), Box<dyn std::error::Error>> {
    let logo = Logo::from_bytes(&std::fs::read(file).map_err(|e| format!("{file}: {e}"))?, Method::InfoContentAll)?;
    println!("Saving LOGO json as LOGO.json...");
    std::fs::write("LOGO.json", logo.to_json() + "\n").map_err(|_| "Could not open LOGO.json for writing!")?;
    println!("Saving LOGO image as LOGO.png...");
    std::fs::write("LOGO.png", logo.to_png(&RenderOptions::default())?).map_err(|_| "Could not open LOGO.png for writing!")?;
    println!("Done.");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [v] if v == "-version" || v == "--version" => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        [file] => match run(file) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("genLogoImageAndJson: {e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: genLogoImageAndJson [-version] <file.hmm | file.hmmz>\n\nWrites LOGO.json (Skylign data) and LOGO.png for one model to the current directory.");
            ExitCode::from(2)
        }
    }
}
