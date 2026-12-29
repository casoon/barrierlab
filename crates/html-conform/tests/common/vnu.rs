//! Runs a Nu Html Checker jar from `xtask/.cache/` for the opt-in comparisons.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One release of the `vnu-jar` npm package.
pub struct Jar {
    file: &'static str,
    sha256: &'static str,
}

/// vnu 26.8.20, the version schema and corpus come from; same pin as
/// `xtask/compare-real-world.sh`.
pub const PINNED: Jar = Jar {
    file: "vnu.jar",
    sha256: "582b3506ab5bb76a7cb7c78930c427720856e79497084f69847a4ebf3f9d217f",
};

/// vnu 26.12.22. The pinned 26.8.20 calls every Content MathML element unknown.
pub const CONTENT_MATHML: Jar = Jar {
    file: "vnu-26.12.22.jar",
    sha256: "8698214009140805a6eecaebd0f978489814c7c7def7948fcbfa7fa4913c089b",
};

/// A working `java`: `$JAVA`, `java`, or Homebrew's openjdk.
fn find_java() -> Option<String> {
    let mut candidates = Vec::new();
    if let Ok(java) = std::env::var("JAVA") {
        candidates.push(java);
    }
    candidates.push("java".to_string());
    if let Ok(out) = Command::new("brew").args(["--prefix", "openjdk"]).output()
        && out.status.success()
    {
        let prefix = String::from_utf8_lossy(&out.stdout).trim().to_string();
        candidates.push(format!("{prefix}/bin/java"));
    }
    candidates.into_iter().find(|java| {
        Command::new(java)
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

fn sha256_of(path: &Path) -> Option<String> {
    for (tool, args) in [("sha256sum", vec![]), ("shasum", vec!["-a", "256"])] {
        if let Ok(out) = Command::new(tool).args(&args).arg(path).output()
            && out.status.success()
        {
            return String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                .map(str::to_string);
        }
    }
    None
}

/// vnu's messages per file, as in its JSON output. `Err` carries the NotRun reason.
pub fn messages(
    jar: &Jar,
    files: &[PathBuf],
) -> Result<BTreeMap<PathBuf, Vec<serde_json::Value>>, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("xtask/.cache")
        .join(jar.file);
    if !path.is_file() {
        return Err(format!("{} missing", path.display()));
    }
    match sha256_of(&path) {
        Some(sum) if sum == jar.sha256 => {}
        Some(sum) => {
            return Err(format!(
                "{} has sha256 {sum}, expected {}",
                jar.file, jar.sha256
            ));
        }
        None => return Err("no sha256sum/shasum to verify the jar".into()),
    }
    let java = find_java().ok_or("no working java")?;
    let output = Command::new(java)
        .arg("-jar")
        .arg(&path)
        .args(["--format", "json", "--stdout"])
        .args(files)
        .output()
        .map_err(|e| format!("could not start java: {e}"))?;
    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("vnu output is not JSON: {e}"))?;
    let mut by_file: BTreeMap<PathBuf, Vec<serde_json::Value>> = files
        .iter()
        .map(|file| (file.clone(), Vec::new()))
        .collect();
    for message in json["messages"]
        .as_array()
        .ok_or("vnu JSON has no messages")?
    {
        // vnu reports `file:/<path>`.
        if let Some(url) = message["url"].as_str() {
            let file = Path::new(url.strip_prefix("file:").unwrap_or(url));
            by_file
                .get_mut(file)
                .ok_or_else(|| format!("vnu message for an unknown file: {url}"))?
                .push(message.clone());
        }
    }
    Ok(by_file)
}
