use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::dist::{entitlements, sh};

const LOCAL_IDENTITY: &str = "ClaudeSessions Local Signing";

/// The local identity when `security find-identity` lists it, else `-` (ad-hoc).
/// The listing is taken without `-v`: an untrusted self-signed identity is missing from the valid ones.
fn identity_from(listing: &str) -> &str {
    if listing.contains(&format!("\"{LOCAL_IDENTITY}\"")) {
        LOCAL_IDENTITY
    } else {
        "-"
    }
}

/// The `codesign` arguments. Every identity, ad-hoc included, signs with the hardened runtime: the app holds the
/// Accessibility grant, which `DYLD_INSERT_LIBRARIES` would otherwise hand to injected code.
pub(crate) fn sign_args(root: &Path, identity: &str) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--force",
        "-s",
        identity,
        "--options",
        "runtime",
        "--entitlements",
    ]
    .map(OsString::from)
    .into();
    args.push(entitlements(root).into());
    args
}

/// Builds the release binary and wraps it into `target/bundle/ClaudeSessions.app` for the host target,
/// signed with the local identity from `signing.sh` when it exists, else ad-hoc.
pub fn run_bundle(root: &Path) -> Result<PathBuf, String> {
    sh(Command::new("cargo")
        .args(["build", "--release", "-p", "claude-sessions"])
        .current_dir(root))?;
    let app = root.join("target/bundle/ClaudeSessions.app");
    let _ = std::fs::remove_dir_all(&app);
    let macos = app.join("Contents/MacOS");
    std::fs::create_dir_all(&macos).map_err(|e| e.to_string())?;
    std::fs::copy(
        root.join("target/release/ClaudeSessions"),
        macos.join("ClaudeSessions"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::copy(
        root.join("crates/claude-sessions/resources/Info.plist"),
        app.join("Contents/Info.plist"),
    )
    .map_err(|e| e.to_string())?;
    let listing = Command::new("security")
        .args(["find-identity", "-p", "codesigning"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();
    let identity = identity_from(&listing);
    sh(Command::new("codesign")
        .args(sign_args(root, identity))
        .arg(&app))?;
    let signed = if identity == "-" { "ad-hoc" } else { identity };
    eprintln!("signed with: {signed}");
    Ok(app)
}

pub fn run() -> Result<(), String> {
    let root = crate::dist::root()?;
    let app = run_bundle(root)?;
    println!("{}", app.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{identity_from, sign_args};
    use std::path::Path;

    #[test]
    fn every_identity_signs_with_the_hardened_runtime() {
        let args = sign_args(Path::new("/w"), "ClaudeSessions Local Signing");
        let text: Vec<_> = args.iter().map(|a| a.to_string_lossy()).collect();
        assert_eq!(
            text[3..],
            [
                "--options",
                "runtime",
                "--entitlements",
                "/w/crates/claude-sessions/resources/ClaudeSessions.entitlements"
            ]
        );
        assert_eq!(
            sign_args(Path::new("/w"), "-"),
            [
                "--force",
                "-s",
                "-",
                "--options",
                "runtime",
                "--entitlements",
                "/w/crates/claude-sessions/resources/ClaudeSessions.entitlements"
            ]
        );
    }

    #[test]
    fn picks_the_local_identity() {
        let present = "  1) 0123ABCD \"ClaudeSessions Local Signing\" (CSSMERR_TP_NOT_TRUSTED)\n     1 identities found\n";
        assert_eq!(identity_from(present), "ClaudeSessions Local Signing");
        assert_eq!(identity_from(""), "-");
        let others = "  1) 0123ABCD \"Apple Development: someone\"\n  2) 4567EF \"ClaudeSessions Local Signing 2\"\n";
        assert_eq!(identity_from(others), "-");
    }
}
