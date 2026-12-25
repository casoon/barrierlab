//! Visual regression check of two PNG files.
//!
//! ```sh
//! cargo run -p pixel-diff --features png --example compare -- \
//!     baseline.png current.png [diff.png]
//! ```
//!
//! Exit code 0: at most [`MAX_DIFF_RATIO`] of the pixels differ, 1: more do,
//! 2: the comparison could not run.

use std::error::Error;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pixel_diff::png_codec::{decode_png, encode_png};
use pixel_diff::{DiffOptions, RgbaImage, diff};

/// Share of differing pixels up to which the check passes (0.1 %).
const MAX_DIFF_RATIO: f64 = 0.001;

fn load(path: &Path) -> Result<RgbaImage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode_png(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes the report to `out` and returns whether the check passed.
fn compare(
    baseline: &Path,
    current: &Path,
    diff_path: Option<&Path>,
    out: &mut impl Write,
) -> Result<bool, Box<dyn Error>> {
    let (a, b) = (load(baseline)?, load(current)?);
    let options = DiffOptions {
        cluster_distance: Some(8),
        compute_ssim: true,
        emit_diff_image: diff_path.is_some(),
        ..DiffOptions::default()
    };
    let result = diff(a.as_view(), b.as_view(), &options)?;

    writeln!(
        out,
        "changed pixels: {} of {}",
        result.diff_pixels, result.total_pixels
    )?;
    writeln!(out, "anti-aliased pixels: {}", result.aa_pixels)?;
    writeln!(out, "ratio: {:.6}", result.diff_ratio)?;
    if let Some(ssim) = result.ssim {
        writeln!(out, "SSIM: {ssim:.6}")?;
    }
    for c in &result.clusters {
        writeln!(out, "cluster: x={} y={} {}x{}", c.x, c.y, c.width, c.height)?;
    }
    if let (Some(path), Some(image)) = (diff_path, &result.diff_image) {
        std::fs::write(path, encode_png(image.as_view())?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(result.diff_ratio <= MAX_DIFF_RATIO)
}

fn main() -> ExitCode {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let (baseline, current, diff_path) = match args.as_slice() {
        [a, b] => (a, b, None),
        [a, b, d] => (a, b, Some(d.as_path())),
        _ => {
            eprintln!("usage: compare <baseline.png> <current.png> [diff.png]");
            return ExitCode::from(2);
        }
    };
    match compare(baseline, current, diff_path, &mut io::stdout()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("compare: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white 200x100 image, optionally with a black 20x10 block at (40, 20).
    fn png(block: bool) -> Vec<u8> {
        let mut image = RgbaImage::new(200, 100, vec![255; 200 * 100 * 4]).unwrap();
        if block {
            for y in 20..30 {
                for x in 40..60 {
                    let i = (y * 200 + x) * 4;
                    image.data[i..i + 3].fill(0);
                }
            }
        }
        encode_png(image.as_view()).unwrap()
    }

    #[test]
    fn reports_the_changed_block() {
        let dir = std::env::temp_dir().join(format!("pixel-diff-compare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let [a, b, d] = ["baseline.png", "current.png", "diff.png"].map(|n| dir.join(n));
        std::fs::write(&a, png(false)).unwrap();
        std::fs::write(&b, png(true)).unwrap();

        let mut out = Vec::new();
        assert!(!compare(&a, &b, Some(&d), &mut out).unwrap());
        print!("{}", String::from_utf8_lossy(&out));
        assert_eq!(load(&d).unwrap().width, 200);
        assert!(compare(&a, &a, None, &mut io::sink()).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
