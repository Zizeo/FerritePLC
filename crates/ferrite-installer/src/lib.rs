//! Install logic for `FerritePLC-Installer`, kept out of the binary so it can be
//! unit-tested (the path handling runs on every platform; the registry and shortcut
//! steps are Windows-only).
//!
//! The installer is a small console program. It does four things:
//!
//! 1. create `C:\Program Files\FerritePLC`,
//! 2. write the embedded `FerritePLC.exe` there,
//! 3. set `FERRITEPLC_HOME` and append the directory to the system `Path`,
//! 4. put a `FerritePLC.lnk` shortcut on the public desktop.

use std::fs;
use std::path::{Path, PathBuf};

/// File name of the installed application.
pub const APP_EXE_NAME: &str = "FerritePLC.exe";

/// Where the application is installed.
pub const DEFAULT_INSTALL_DIR: &str = r"C:\Program Files\FerritePLC";

/// System environment variable pointing at [`DEFAULT_INSTALL_DIR`].
pub const ENV_HOME: &str = "FERRITEPLC_HOME";

/// Shortcut name on the public desktop.
pub const SHORTCUT_NAME: &str = "FerritePLC.lnk";

/// Prefix of the placeholder payload written by `build.rs` when `FerritePLC.exe` was
/// not built before this crate.
pub const STUB_MARKER: &str = "FERRITEPLC-PAYLOAD-MISSING";

#[cfg(windows)]
const ENVIRONMENT_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";

/// What went wrong while installing.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(
        "Could not find the FerritePLC application.\n\
         This installer carries no embedded copy and there is no FerritePLC.exe next to it.\n\
         Build the application first, then the installer:\n \
         cargo build --release -p ferrite-gui\n \
         cargo build --release -p ferrite-installer"
    )]
    MissingPayload,

    #[error("Could not write {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Could not update the system environment: {0}")]
    Environment(String),

    #[error("Could not create the desktop shortcut: {0}")]
    Shortcut(String),

    #[error("This installer only runs on Windows.")]
    Unsupported,
}

impl InstallError {
    fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    /// Extra hint shown under the error, when the cause is recognisable.
    pub fn hint(&self) -> Option<&'static str> {
        match self {
            Self::Io { source, .. }
                if source.kind() == std::io::ErrorKind::PermissionDenied
                    || source.raw_os_error() == Some(5) =>
            {
                Some(
                    "The installer must run elevated. Start it again and accept the UAC prompt \
                     (\"Run as administrator\").",
                )
            }
            Self::Io { .. } => {
                Some("Close FerritePLC if it is running, then run the installer again.")
            }
            _ => None,
        }
    }
}

/// `true` when the embedded bytes are the build-time placeholder rather than an exe.
pub fn is_placeholder(payload: &[u8]) -> bool {
    payload.starts_with(STUB_MARKER.as_bytes())
}

/// `FerritePLC.exe` sitting next to the running installer, if there is one.
///
/// `FerritePLC-Installer` embeds the application at build time, which requires it to
/// be built first. A plain `cargo build --release` puts both binaries in the same
/// directory without guaranteeing that order, so the un-embedded case falls back to
/// the copy next to the installer. That keeps a single `cargo build --release`
/// usable, and an ordered build produces a self-contained installer.
pub fn sibling_application() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.parent()?.join(APP_EXE_NAME);
    (candidate != exe && candidate.is_file()).then_some(candidate)
}

/// The application bytes to install: the embedded payload when the build produced a
/// real one, otherwise the sibling executable next to this installer.
pub fn payload_bytes(payload: &[u8]) -> Result<Vec<u8>, InstallError> {
    if !is_placeholder(payload) {
        return Ok(payload.to_vec());
    }
    match sibling_application() {
        Some(path) => fs::read(&path).map_err(|error| InstallError::io(&path, error)),
        None => Err(InstallError::MissingPayload),
    }
}

/// Creates the install directory when missing.
pub fn create_install_dir(install_dir: &Path) -> Result<(), InstallError> {
    fs::create_dir_all(install_dir).map_err(|error| InstallError::io(install_dir, error))
}

/// Writes the application bytes and returns the installed path.
///
/// The bytes are staged next to the destination and renamed into place so a failed
/// copy cannot leave a truncated executable behind.
pub fn write_app(payload: &[u8], install_dir: &Path) -> Result<PathBuf, InstallError> {
    if is_placeholder(payload) {
        return Err(InstallError::MissingPayload);
    }
    create_install_dir(install_dir)?;

    let exe = install_dir.join(APP_EXE_NAME);
    let staging = install_dir.join(format!("{APP_EXE_NAME}.new"));

    fs::write(&staging, payload).map_err(|error| InstallError::io(&staging, error))?;
    if let Err(error) = fs::rename(&staging, &exe) {
        let _ = fs::remove_file(&staging);
        return Err(InstallError::io(&exe, error));
    }
    Ok(exe)
}

/// Appends `dir` to a `;`-separated `Path` value, unless it is already listed
/// (case-insensitively). Returns `None` when nothing needs to change.
pub fn append_path_entry(existing: &str, dir: &str) -> Option<String> {
    let wanted = normalize(dir);
    if existing
        .split(';')
        .any(|entry| !entry.trim().is_empty() && normalize(entry) == wanted)
    {
        return None;
    }

    let trimmed = existing.trim_end_matches(';').trim();
    Some(if trimmed.is_empty() {
        dir.to_string()
    } else {
        format!("{trimmed};{dir}")
    })
}

fn normalize(entry: &str) -> String {
    entry.trim().trim_end_matches('\\').to_ascii_lowercase()
}

/// Sets `FERRITEPLC_HOME` and appends the install directory to the system `Path`.
///
/// Returns `true` when `Path` gained an entry.
pub fn configure_environment(install_dir: &Path) -> Result<bool, InstallError> {
    #[cfg(windows)]
    {
        configure_environment_windows(install_dir)
    }
    #[cfg(not(windows))]
    {
        let _ = install_dir;
        Err(InstallError::Unsupported)
    }
}

#[cfg(windows)]
fn configure_environment_windows(install_dir: &Path) -> Result<bool, InstallError> {
    use winreg::enums::{
        HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_EXPAND_SZ, REG_SZ,
    };
    use winreg::{RegKey, RegValue};

    let home = install_dir.to_string_lossy().to_string();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let environment = hklm
        .open_subkey_with_flags(ENVIRONMENT_KEY, KEY_QUERY_VALUE | KEY_SET_VALUE)
        .map_err(|error| {
            InstallError::Environment(format!("opening {ENVIRONMENT_KEY}: {error}"))
        })?;

    environment
        .set_value(ENV_HOME, &home)
        .map_err(|error| InstallError::Environment(format!("setting {ENV_HOME}: {error}")))?;

    let path = match environment.get_raw_value("Path") {
        Ok(value) => value,
        Err(_) => {
            environment
                .set_value("Path", &home)
                .map_err(|error| InstallError::Environment(format!("creating Path: {error}")))?;
            return Ok(true);
        }
    };

    if path.vtype != REG_SZ && path.vtype != REG_EXPAND_SZ {
        return Err(InstallError::Environment(format!(
            "the system Path uses registry type {:?} which is not a string",
            path.vtype
        )));
    }

    let existing = decode_utf16(&path.bytes);
    let Some(updated) = append_path_entry(&existing, &home) else {
        return Ok(false);
    };

    // Keep the original value type: Path usually holds `%SystemRoot%`-style entries
    // that only expand when it stays REG_EXPAND_SZ.
    environment
        .set_raw_value(
            "Path",
            &RegValue {
                bytes: encode_utf16(&updated),
                vtype: path.vtype,
            },
        )
        .map_err(|error| InstallError::Environment(format!("updating Path: {error}")))?;

    Ok(true)
}

#[cfg(windows)]
fn decode_utf16(bytes: &[u8]) -> String {
    let (pairs, _remainder) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    String::from_utf16_lossy(&units)
        .trim_end_matches('\0')
        .to_string()
}

#[cfg(windows)]
fn encode_utf16(value: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = value.encode_utf16().flat_map(u16::to_le_bytes).collect();
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

/// Directory holding the public desktop (`%PUBLIC%\Desktop`).
pub fn public_desktop() -> PathBuf {
    std::env::var_os("PUBLIC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"))
        .join("Desktop")
}

/// Creates the desktop shortcut and returns its path.
pub fn create_desktop_shortcut() -> Result<PathBuf, InstallError> {
    let link = public_desktop().join(SHORTCUT_NAME);

    #[cfg(windows)]
    {
        let target = Path::new(DEFAULT_INSTALL_DIR).join(APP_EXE_NAME);
        let mut shell_link = mslnk::ShellLink::new(&target)
            .map_err(|error| InstallError::Shortcut(error.to_string()))?;
        shell_link.set_name(Some("FerritePLC".to_string()));
        shell_link.set_working_dir(Some(DEFAULT_INSTALL_DIR.to_string()));
        shell_link
            .create_lnk(&link)
            .map_err(|error| InstallError::Shortcut(format!("{}: {error}", link.display())))?;
        Ok(link)
    }
    #[cfg(not(windows))]
    {
        Err(InstallError::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_payload_is_detected() {
        assert!(is_placeholder(b"FERRITEPLC-PAYLOAD-MISSING: nope"));
        assert!(!is_placeholder(b"MZ\x90\x00"));
    }

    #[test]
    fn path_entry_is_appended() {
        let existing = r"C:\Windows\system32;C:\Windows";
        assert_eq!(
            append_path_entry(existing, DEFAULT_INSTALL_DIR).as_deref(),
            Some(r"C:\Windows\system32;C:\Windows;C:\Program Files\FerritePLC")
        );
    }

    #[test]
    fn path_entry_detection_is_case_insensitive_and_tolerates_whitespace() {
        let existing = r"C:\Windows;c:\program files\FERRITEPLC\ ;C:\Other";
        assert_eq!(
            append_path_entry(existing, r"C:\Program Files\FerritePLC"),
            None
        );
    }

    #[test]
    fn trailing_separators_are_collapsed_before_appending() {
        assert_eq!(
            append_path_entry(r"C:\Windows;;", DEFAULT_INSTALL_DIR).as_deref(),
            Some(r"C:\Windows;C:\Program Files\FerritePLC")
        );
    }

    #[test]
    fn empty_path_becomes_the_install_dir() {
        assert_eq!(
            append_path_entry("", DEFAULT_INSTALL_DIR).as_deref(),
            Some(DEFAULT_INSTALL_DIR)
        );
        assert_eq!(
            append_path_entry(" ", DEFAULT_INSTALL_DIR).as_deref(),
            Some(DEFAULT_INSTALL_DIR)
        );
    }

    #[test]
    fn a_similar_but_different_directory_is_still_appended() {
        let existing = r"C:\Program Files\FerritePLCOld";
        assert!(append_path_entry(existing, DEFAULT_INSTALL_DIR).is_some());
    }

    #[test]
    fn a_real_payload_is_used_as_is() {
        let bytes = match payload_bytes(b"MZ-real-payload") {
            Ok(bytes) => bytes,
            Err(error) => panic!("unexpected failure: {error}"),
        };
        assert_eq!(bytes, b"MZ-real-payload");
    }

    #[test]
    fn writing_the_app_creates_the_directory_and_the_file() {
        let root =
            std::env::temp_dir().join(format!("ferrite_installer_write_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("FerritePLC");

        let exe = match write_app(b"MZ-installer-test-payload", &dir) {
            Ok(exe) => exe,
            Err(error) => panic!("write_app failed: {error}"),
        };
        assert_eq!(exe, dir.join(APP_EXE_NAME));
        let written = match std::fs::read(&exe) {
            Ok(bytes) => bytes,
            Err(error) => panic!("reading the installed file failed: {error}"),
        };
        assert_eq!(written, b"MZ-installer-test-payload");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn writing_a_placeholder_fails_without_touching_disk() {
        let root =
            std::env::temp_dir().join(format!("ferrite_installer_stub_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        let error = match write_app(b"FERRITEPLC-PAYLOAD-MISSING: nope", &root) {
            Err(error) => error,
            Ok(_) => panic!("a placeholder payload must be refused"),
        };
        assert!(matches!(error, InstallError::MissingPayload));
        assert!(!root.join(APP_EXE_NAME).exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
