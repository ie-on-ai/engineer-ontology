//! `onto upgrade` and `onto --upgrade`: the latest release checked and, with `--apply`, installed
//! by `frame::upgrade`. They need no repository. The release's JSON is read here, and the
//! archive's SHA-256 is taken with `sha2`.

use frame::upgrade::{self, ReleaseAsset, ReleaseInfo};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::ExitCode;

/// Checks the latest release and, with `apply`, installs it into `dir` or in place of this program.
/// The release is read from `ONTO_UPGRADE_URL`, else `ENGINEER_ONTOLOGY_UPGRADE_URL`, else the
/// releases API; the target is `ONTO_UPGRADE_TARGET`, else `ENGINEER_ONTOLOGY_UPGRADE_TARGET`,
/// else this system's.
pub fn run(apply: bool, json: bool, dir: Option<&Path>) -> ExitCode {
    let url = upgrade::first_env(&["ONTO_UPGRADE_URL", "ENGINEER_ONTOLOGY_UPGRADE_URL"]);
    let target = upgrade::first_env(&["ONTO_UPGRADE_TARGET", "ENGINEER_ONTOLOGY_UPGRADE_TARGET"]);
    let outcome = upgrade::run_upgrade(&upgrade::Ask {
        tool_name: "onto",
        current_version: env!("CARGO_PKG_VERSION"),
        release_url: url.as_deref().unwrap_or(upgrade::LATEST_RELEASE),
        target_override: target.as_deref(),
        apply,
        json,
        dest_dir: dir,
        parse_release,
        sha256_file,
    });
    use std::io::Write;
    let _ = std::io::stdout().write_all(outcome.stdout.as_bytes());
    eprint!("{}", outcome.stderr);
    if outcome.ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

/// A release as the releases API gives it: `tag_name`, `html_url` and each asset's `name` and
/// `browser_download_url`.
fn parse_release(text: &str) -> Result<ReleaseInfo, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON ({e})"))?;
    let tag = value.get("tag_name").and_then(Value::as_str).ok_or("no tag_name")?.to_string();
    let version = upgrade::parse_version(&tag)?;
    let html_url = value.get("html_url").and_then(Value::as_str).map(str::to_string);
    let assets = value
        .get("assets")
        .and_then(Value::as_array)
        .map(|assets| {
            assets
                .iter()
                .filter_map(|asset| {
                    let name = asset.get("name")?.as_str()?.to_string();
                    let download_url = asset.get("browser_download_url")?.as_str()?.to_string();
                    Some(ReleaseAsset { name, download_url })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(ReleaseInfo { tag, version, html_url, assets })
}

/// A file's SHA-256 in lowercase hex, read in pieces.
fn sha256_file(path: &Path) -> Result<String, String> {
    let unread = |e: std::io::Error| format!("the download cannot be read ({})", e.kind());
    let mut file = std::fs::File::open(path).map_err(unread)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).map_err(unread)?;
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
