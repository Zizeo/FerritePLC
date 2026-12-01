//! `FerritePLC-Installer`: installs the embedded `FerritePLC.exe` into
//! `C:\Program Files\FerritePLC`, configures the system environment and drops a
//! desktop shortcut.
//!
//! The manifest embedded by `build.rs` requests `requireAdministrator`, so Windows
//! shows the UAC prompt as soon as the program starts.
//!
//! Build order matters: the payload is copied into place by `build.rs`, which needs
//! the application to exist already:
//!
//! ```text
//! cargo build --release -p ferrite-gui       # produces target/release/FerritePLC.exe
//! cargo build --release -p ferrite-installer # embeds it
//! ```
//!
//! When the application was not built first, the embedded payload is a placeholder and
//! the installer falls back to the `FerritePLC.exe` sitting next to itself, which is
//! what a plain `cargo build --release` produces.

use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use ferrite_installer::{
    APP_EXE_NAME, DEFAULT_INSTALL_DIR, ENV_HOME, InstallError, SHORTCUT_NAME,
    configure_environment, create_desktop_shortcut, create_install_dir, is_placeholder,
    payload_bytes, public_desktop, write_app,
};

/// The application binary, embedded at compile time by `build.rs`.
const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app-payload.bin"));

const TOTAL_STEPS: usize = 4;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        usage();
        return ExitCode::SUCCESS;
    }

    let dry_run = args.iter().any(|arg| arg == "--dry-run");
    let no_pause = args.iter().any(|arg| arg == "--no-pause");

    let code = run(dry_run);

    // Double-clicking the .exe opens a console that would vanish before the result
    // could be read; keep it on screen when a human is looking at it.
    if !no_pause && io::stdin().is_terminal() {
        print!("\nPress Enter to close this window...");
        let _ = io::stdout().flush();
        let mut line = String::new();
        let _ = io::stdin().read_line(&mut line);
    }

    code
}

fn usage() {
    println!(
        "FerritePLC Installer {}\n\
         \n\
         Installs FerritePLC into {DEFAULT_INSTALL_DIR}, sets {ENV_HOME} and appends the\n\
         directory to the system Path, then creates a desktop shortcut.\n\
         \n\
         Usage: FerritePLC-Installer [--dry-run] [--no-pause]\n\
         \n\
         --dry-run Report the planned steps without touching the system.\n\
         --no-pause Do not wait for Enter before closing the console.",
        env!("CARGO_PKG_VERSION")
    );
}

fn run(dry_run: bool) -> ExitCode {
    println!("FerritePLC Installer {}", env!("CARGO_PKG_VERSION"));
    println!("Installing to {DEFAULT_INSTALL_DIR}");
    if dry_run {
        println!("Dry run: the system will not be modified.");
    }
    println!();

    let payload = match payload_bytes(PAYLOAD) {
        Ok(bytes) => bytes,
        Err(error) => return fail("Locate the FerritePLC application", &error),
    };
    if is_placeholder(PAYLOAD) {
        println!(
            "note: no application was embedded at build time; installing the \
             {APP_EXE_NAME} next to this installer"
        );
    }

    let install_dir = Path::new(DEFAULT_INSTALL_DIR);

    // 1. Install directory.
    announce(1, "Create the install directory");
    if dry_run {
        println!("skipped (dry run)");
    } else {
        match create_install_dir(install_dir) {
            Ok(()) => println!("done"),
            Err(error) => return fail("Create the install directory", &error),
        }
    }

    // 2. Application binary.
    announce(
        2,
        &format!("Install {APP_EXE_NAME} ({})", human_size(payload.len())),
    );
    if dry_run {
        println!("skipped (dry run)");
    } else {
        match write_app(&payload, install_dir) {
            Ok(exe) => println!("{}", exe.display()),
            Err(error) => return fail("Install the application", &error),
        }
    }

    // 3. Environment.
    announce(3, "Configure the system environment");
    if dry_run {
        println!("would set {ENV_HOME} and extend the system Path");
    } else {
        match configure_environment(install_dir) {
            Ok(true) => println!("{ENV_HOME} set, Path extended"),
            Ok(false) => println!("{ENV_HOME} set, Path already contains the directory"),
            Err(error) => return fail("Configure the system environment", &error),
        }
    }

    // 4. Shortcut.
    announce(4, "Create the desktop shortcut");
    if dry_run {
        println!(
            "would create {}",
            public_desktop().join(SHORTCUT_NAME).display()
        );
    } else {
        match create_desktop_shortcut() {
            Ok(link) => println!("{}", link.display()),
            Err(error) => return fail("Create the desktop shortcut", &error),
        }
    }

    println!();
    if dry_run {
        println!("Dry run complete: no changes were made.");
    } else {
        println!("Installation complete.");
        println!("Start FerritePLC from the desktop shortcut, or run:");
        println!(" {DEFAULT_INSTALL_DIR}\\{APP_EXE_NAME}");
        println!("Programs started from now on inherit {ENV_HOME} and the updated Path.");
    }
    ExitCode::SUCCESS
}

/// Prints `[n/4] title ... ` and leaves the line open for the result.
fn announce(step: usize, title: &str) {
    print!("[{step}/{TOTAL_STEPS}] {title} ... ");
    let _ = io::stdout().flush();
}

fn human_size(bytes: usize) -> String {
    format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
}

fn fail(step: &str, error: &InstallError) -> ExitCode {
    println!("failed");
    println!("\nStep '{step}' failed:\n{error}");
    if let Some(hint) = error.hint() {
        println!("\nHint: {hint}");
    }
    println!("\nThe installation was not completed.");
    ExitCode::FAILURE
}
