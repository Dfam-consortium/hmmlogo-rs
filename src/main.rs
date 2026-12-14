use std::io::{Read, Write};
use std::process::ExitCode;

use hmmlogo::{Logo, Method, RenderOptions};

const USAGE: &str = "\
hmmlogo-rs - logos for HMMER3 profile HMMs

usage: hmmlogo-rs <command> [options] <model> [output]

The model may be HMMER3 text or an hmmpack blob; use - to read standard input.
If a text file holds several models, the first is used. Without an output file
the result goes to standard output.

commands:
  json     logo data as JSON (Skylign / Bio::HMM::Logo layout)
  png      logo image
  svg      logo image as scalable vector graphics
  all      write <prefix>.json and <prefix>.png (prefix defaults to LOGO)
  text     logo values in the layout of HMMER's hmmlogo program

options:
  --method <m>   info_content_all (default), info_content_above or score
  --scaled       scale the letter axis to the theoretical maximum height
  --scale <n>    pixels per unit for png (default 1 = 300 pixels high)
  --prefix <p>   output name for `all` (default LOGO)
";

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn read(path: &str) -> Res<Vec<u8>> {
    if path == "-" {
        let mut v = Vec::new();
        std::io::stdin().read_to_end(&mut v)?;
        Ok(v)
    } else {
        Ok(std::fs::read(path).map_err(|e| format!("{path}: {e}"))?)
    }
}

fn emit(path: Option<&String>, data: &[u8]) -> Res<()> {
    match path {
        Some(p) => std::fs::write(p, data).map_err(|e| format!("{p}: {e}"))?,
        None => std::io::stdout().write_all(data)?,
    }
    Ok(())
}

fn run() -> Res<()> {
    let mut method = Method::InfoContentAll;
    let mut opts = RenderOptions::default();
    let mut prefix = "LOGO".to_string();
    let mut words = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--method" => {
                let m = value("--method")?;
                method = Method::from_name(&m).ok_or(format!("unknown method {m}"))?;
            }
            "--scaled" => opts.scaled = true,
            "--scale" => {
                opts.pixel_ratio = value("--scale")?.parse().ok().filter(|n| (1..=8).contains(n)).ok_or("--scale must be 1 to 8")?;
            }
            "--prefix" => prefix = value("--prefix")?,
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("hmmlogo-rs {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ if a.starts_with("--") => return Err(format!("unknown option {a}").into()),
            _ => words.push(a),
        }
    }
    let (Some(command), Some(input)) = (words.first(), words.get(1)) else {
        eprint!("{USAGE}");
        return Err("expected a command and a model".into());
    };
    if words.len() > 3 {
        return Err("too many arguments".into());
    }
    let logo = Logo::from_bytes(&read(input)?, method)?;
    let out = words.get(2);
    match command.as_str() {
        "json" => emit(out, (logo.to_json() + "\n").as_bytes()),
        "text" => emit(out, logo.to_hmmlogo_text().as_bytes()),
        "png" => emit(out, &logo.to_png(&opts)?),
        "svg" => emit(out, logo.to_svg(&opts).as_bytes()),
        "all" => {
            std::fs::write(format!("{prefix}.json"), logo.to_json() + "\n")?;
            std::fs::write(format!("{prefix}.png"), logo.to_png(&opts)?)?;
            Ok(())
        }
        c => Err(format!("unknown command {c}").into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hmmlogo-rs: {e}");
            ExitCode::FAILURE
        }
    }
}
