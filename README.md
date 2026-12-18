# hmmlogo-rs

Logos for HMMER3 profile HMMs: the JSON read by Skylign and Dfam's logo viewer, and the
logo itself as PNG or SVG. The input can be a plain HMMER3 file or a model compressed
with [hmmpack](https://crates.io/crates/hmmpack); both give identical output.

This is a Rust replacement for [HMM_Logos](https://github.com/Dfam-consortium/HMM_Logos)
(Jody Clements' Bio::HMM::Logo wrapped around HMMER). It is a single static program and
needs no HMMER, Perl, Imager or FreeType; the fonts are built in.

## Usage

```sh
cargo install hmmlogo-rs            # or, from a clone: cargo build --release

hmmlogo-rs json model.hmm  LOGO.json     # plain HMMER3 text
hmmlogo-rs json model.hmmz LOGO.json     # hmmpack blob
hmmlogo-rs png  model.hmm  LOGO.png
hmmlogo-rs png --scale 2 model.hmm LOGO@2x.png
hmmlogo-rs svg  model.hmm  LOGO.svg
hmmlogo-rs all  model.hmm                # LOGO.json and LOGO.png
cat model.hmm | hmmlogo-rs png - > LOGO.png
hmmlogo-rs text model.hmm                # same layout as HMMER's hmmlogo program
```

Options: `--method info_content_all|info_content_above|score`, `--scaled` (letter axis
runs to the theoretical maximum instead of the tallest stack), `--scale <n>` (PNG pixels
per unit, 1 to 8), `--prefix <p>` (file name for `all`). Without an output file the
result goes to standard output. If a text file holds several models, the first is used.

Two more programs take the place of the HMM_Logos scripts, with the same arguments and
output files:

```sh
genLogoImageAndJson model.hmm            # writes LOGO.json and LOGO.png here
webGenLogoImage < model.hmm > logo.png   # or: webGenLogoImage model.hmm > logo.png
```

As a library:

```rust
let logo = hmmlogo::Logo::from_bytes(&bytes, hmmlogo::Method::InfoContentAll)?;
let json = logo.to_json();
let png = logo.to_png(&hmmlogo::RenderOptions::default())?;
let svg = logo.to_svg(&hmmlogo::RenderOptions::default());
```

## The drawing

The image is 300 units high and 32 units per model position after a 40-unit margin, the
same as Bio::HMM::Logo, with the same letter colours and the same three rows under the
letters: occupancy, insert probability and expected insert length, shaded by the same
thresholds. Masked positions are grey. It is not a pixel copy of the Perl output:

- Each letter's outline is stretched to exactly its value, so stack heights can be read
  against the axis. The Perl code sized letters through a font size and per-letter
  correction factors, which left gaps and overlaps.
- The SVG draws letters and labels as outlines, so it looks the same everywhere and
  needs no fonts. Bio::HMM::Logo's SVG asked for Arial and differed from its PNG.
- The rows and axis carry labels, and `--scale` gives sharper PNGs for print or
  high-density screens.
- PNGs of long models are drawn in parallel.

## JSON fields

| Field | Content |
|---|---|
| `alphabet` | `dna`, `rna` or `aa` |
| `height_calc`, `processing` | method name; always `hmm` |
| `max_height_theory` | largest possible column height in bits (`-1` for `score`) |
| `max_height_obs`, `min_height_obs` | tallest and lowest letter stacks |
| `height_arr` | per position, `"letter:height"` strings sorted by height |
| `probs_arr` | per position, `"letter:probability"` strings (an empty list for `score`) |
| `insert_probs` | probability of an insertion after each position |
| `insert_lengths` | expected length of that insertion |
| `delete_probs` | match-state occupancy (the name is historical) |
| `mmline` | 1 where the model position is masked |
| `ali_map` | alignment column of each position |

Number formats follow Bio::HMM::Logo: values it stored as formatted strings are JSON
strings here too. Keys are written in a fixed order (Perl's order was arbitrary).

## Agreement with HMMER

HMMER computes these values in single precision. hmmlogo-rs performs the same
operations in the same order and precision, using the pinned `exp` and `log` from
hmmpack, so its output does not depend on the platform's math library.

Two independent checks, each with all three methods:

* `hmmlogo-rs --text` against HMMER 3.4's `hmmlogo` on 808 models (313 Dfam DNA, 495 Pfam
  protein): every output line identical.
* The JSON against the unmodified Bio::HMM::Logo Perl tool on 405 models (157 Dfam DNA,
  248 Pfam protein): identical content and value types for every model.

Differences from the Perl tool:

* An infinite expected insert length (an `i->i` probability of exactly 1) is written as
  `null`; Perl would have produced invalid JSON.
* Models without an alignment map (`MAP yes`) are rejected, as before.
* Keys are written in a fixed order; neither difference showed up in the models compared.

## Licence

BSD 3-Clause; see [LICENSE](LICENSE). The calculations are ported from HMMER, which is
distributed under the same licence. The colours and layout follow Bio::HMM::Logo; no
code is taken from it. The built-in fonts in `fonts/` are Adobe's Source Code Pro,
under the SIL Open Font License 1.1 (`fonts/OFL.txt`).
