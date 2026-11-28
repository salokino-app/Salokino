use std::{env, fs, path::PathBuf};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        setup_windows_libmpv();
    }
    tauri_build::build()
}

/// Links against the libmpv from `scripts/setup-libmpv.ps1` (or
/// `scripts/setup-libmpv.sh` when cross-building from Linux) and copies its DLL
/// next to the executable, so `pnpm desktop:dev` finds it. On Linux, libmpv
/// comes from the system through pkg-config.
fn setup_windows_libmpv() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let lib_dir = manifest.join("lib").join("windows");
    let dll = lib_dir.join("libmpv-2.dll");
    println!(
        "cargo:rerun-if-changed={}",
        lib_dir.join("VERSION").display()
    );

    if !dll.exists() {
        panic!(
            "libmpv is missing: run `powershell -ExecutionPolicy Bypass -File scripts/setup-libmpv.ps1` \
             from the repository root (`scripts/setup-libmpv.sh` when cross-building from Linux)"
        );
    }
    println!("cargo:rustc-link-search=native={}", lib_dir.display());

    // OUT_DIR is target/<profile>/build/<crate>-<hash>/out.
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    if let Some(profile_dir) = out_dir.ancestors().nth(3) {
        fs::copy(&dll, profile_dir.join("libmpv-2.dll")).expect("could not copy libmpv-2.dll");
    }
}
