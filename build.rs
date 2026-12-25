//! Puts the icon and the details Windows shows into the exe. `tools/logo.js` makes the file.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/logo/hexlite.res");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins={}\\assets\\logo\\hexlite.res", env!("CARGO_MANIFEST_DIR"));
    }
}
