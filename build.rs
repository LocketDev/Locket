//! Puts the icon and the details Windows shows into the exe. `tools/logo.js` makes the file.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/logo/hexlite.res");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // Asked while running: a copy of the project elsewhere that builds into the same target leaves its own path behind.
        println!("cargo:rustc-link-arg-bins={}\\assets\\logo\\hexlite.res", std::env::var("CARGO_MANIFEST_DIR").unwrap());
        // No .pdb for local builds: its 98 MB made linking take more memory. Panics still say the file and line.
        if std::env::var_os("CARGO_FEATURE_DEV").is_some() {
            println!("cargo:rustc-link-arg=/DEBUG:NONE");
            println!("cargo:rustc-link-arg=/INCREMENTAL:NO");
        }
    }
}
