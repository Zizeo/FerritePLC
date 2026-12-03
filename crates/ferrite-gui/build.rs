fn main() {
    #[cfg(target_os = "windows")]
    {
        use std::path::Path;

        println!("cargo:rerun-if-changed=ferrite.manifest");

        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string());
        let ico_path = Path::new(&manifest_dir).join("assets/ferrite.ico");
        let fallback_path = Path::new(&manifest_dir).join("../../assets/ferrite.ico");

        let icon_to_use = if ico_path.exists() {
            Some(ico_path)
        } else if fallback_path.exists() {
            Some(fallback_path)
        } else {
            None
        };

        let mut res = winresource::WindowsResource::new();
        if let Some(path) = icon_to_use {
            if let Some(path_str) = path.to_str() {
                res.set_icon(path_str);
            } else {
                res.set_icon("assets/ferrite.ico");
            }
        }
        res.set(
            "FileDescription",
            "FerritePLC Studio — Industrial PLC IDE & Simulator",
        );
        res.set("ProductName", "FerritePLC Studio");
        res.set("OriginalFilename", "FerritePLC.exe");
        if let Err(e) = res.compile() {
            eprintln!("cargo:warning=Failed to compile Windows resource: {e}");
        }

        // The application runs elevated. The manifest is passed to the linker for the
        // binary only (`test = false` on `[[bin]]` keeps it off the test harness), and
        // `MANIFESTUAC` aligns link.exe's built-in `asInvoker` snippet with it.
        let manifest = Path::new(&manifest_dir).join("ferrite.manifest");
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
            && let Some(manifest) = manifest.to_str()
            && !manifest.contains(' ')
        {
            println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
            println!(
                "cargo:rustc-link-arg-bins=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
            );
            println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{manifest}");
        }
    }
}
