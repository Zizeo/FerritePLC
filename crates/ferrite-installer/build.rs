//! Build script for `FerritePLC-Installer`.
//!
//! Two jobs:
//!
//! 1. Copy the already-built `FerritePLC.exe` next to this crate's `OUT_DIR` so the
//!    installer can embed it with `include_bytes!`. Cargo cannot order two binaries
//!    of the same `cargo build`, so the application must exist before this crate is
//!    compiled: `cargo build --release -p ferrite-gui` first (or use
//!    `scripts/build-release.ps1`, which does the whole sequence). When it is missing
//!    a clearly-marked placeholder is embedded instead, so the build still succeeds
//!    and the installer refuses to install at runtime with an actionable message.
//!
//! 2. Embed the Windows manifest that forces `requireAdministrator` plus the version
//!    information and icon of the installer.

use std::path::{Path, PathBuf};

const APP_EXE_NAME: &str = "FerritePLC.exe";
const STUB_MARKER: &str = "FERRITEPLC-PAYLOAD-MISSING";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=installer.manifest");
    println!("cargo:rerun-if-env-changed=FERRITEPLC_APP_BIN");

    embed_windows_resources();

    let out_dir = match std::env::var_os("OUT_DIR").map(PathBuf::from) {
        Some(dir) => dir,
        None => return,
    };
    // `<target>[/<triple>]/<profile>/build/<pkg>-<hash>/out`. The directory named
    // `build` is the reliable marker: an explicit `--target` inserts a level, so plain
    // ancestor counting resolves to `.../<triple>` there (it did on the Windows
    // runner, which embedded the placeholder instead of the application).
    let profile_dir = out_dir
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| out_dir.ancestors().nth(3).map(Path::to_path_buf))
        .unwrap_or_else(|| out_dir.clone());

    let payload_out = out_dir.join("app-payload.bin");
    match locate_application(&profile_dir) {
        Some(app) => {
            println!("cargo:rerun-if-changed={}", app.display());
            copy_if_changed(&app, &payload_out);
            println!(
                "cargo:warning=embedding {} into FerritePLC-Installer",
                app.display()
            );
        }
        None => {
            // Watch the profile directory so a later `cargo build` picks the payload up
            // once the application exists.
            println!("cargo:rerun-if-changed={}", profile_dir.display());
            let stub = format!(
                "{STUB_MARKER}: FerritePLC.exe was not built before this crate.\n\
Build the application first, or ship it next to this installer:\n\
cargo build --release -p ferrite-gui\n\
cargo build --release -p ferrite-installer\n"
            );
            let _ = std::fs::write(&payload_out, stub);
            println!(
                "cargo:warning=FerritePLC.exe not found in {} (OUT_DIR={}): the installer will \
look for a copy next to itself at run time. Build it first for a self-contained \
installer: cargo build --release -p ferrite-gui",
                profile_dir.display(),
                out_dir.display()
            );
        }
    }
}

/// `FERRITEPLC_APP_BIN` wins, then `<target>/<profile>/FerritePLC.exe`.
fn locate_application(target_dir: &Path) -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("FERRITEPLC_APP_BIN") {
        let explicit = PathBuf::from(explicit);
        if explicit.is_file() {
            return Some(explicit);
        }
    }
    let candidate = target_dir.join(APP_EXE_NAME);
    candidate.is_file().then_some(candidate)
}

fn copy_if_changed(source: &Path, destination: &Path) {
    let up_to_date = match (std::fs::metadata(source), std::fs::metadata(destination)) {
        (Ok(src), Ok(dst)) => src.len() == dst.len() && dst.modified().ok() >= src.modified().ok(),
        _ => false,
    };
    if !up_to_date {
        let _ = std::fs::copy(source, destination);
    }
}

#[cfg(windows)]
fn embed_windows_resources() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string());
    let manifest = Path::new(&manifest_dir).join("installer.manifest");
    let icon = Path::new(&manifest_dir)
        .join("../../assets/ferrite.ico")
        .canonicalize()
        .ok()
        .filter(|path| path.is_file());

    let mut res = winresource::WindowsResource::new();
    if let Some(icon) = icon.as_deref().and_then(Path::to_str) {
        res.set_icon(icon);
    }
    res.set("FileDescription", "FerritePLC Installer");
    res.set("ProductName", "FerritePLC");
    res.set("OriginalFilename", "FerritePLC-Installer.exe");

    if let Err(error) = res.compile() {
        println!("cargo:warning=failed to embed the installer resources: {error}");
    }

    // The UAC manifest is passed to the linker for the binary target only (`test =
    // false` on `[[bin]]` keeps it away from the test harness), so `cargo test` can
    // still run the library tests without an elevation prompt.
    //
    // link.exe always contributes its own `asInvoker` snippet; `MANIFESTUAC` makes
    // that snippet request elevation as well (mt.exe refuses to merge snippets whose
    // `level` differs), and `MANIFESTINPUT` adds the rest of the manifest.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        && let Some(manifest) = manifest.to_str()
    {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
        );

        // link.exe takes the value verbatim: quoting it makes it look for a file whose
        // name contains quote characters, and a path with spaces needs escaping it does
        // not do. Skip the extra fragment there; UAC is still requested.
        if manifest.contains(' ') {
            println!(
                "cargo:warning=installer.manifest lives under a path with spaces ({manifest}); \
 embedding only the UAC fragment"
            );
        } else {
            println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{manifest}");
        }
    }
}

#[cfg(not(windows))]
fn embed_windows_resources() {
    // The installer only produces a real executable on Windows.
}
