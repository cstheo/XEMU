//! Build script.
//!
//! 1. Emit the linker-script flag and rerun-on-change directives for the
//!    bare-metal link.
//! 2. Wire the `X_GUEST=<path-to-.bin>` Makefile variable through to
//!    `include_bytes!(env!("XVISOR_GUEST_BIN"))` in `vm/loader.rs`, mirroring
//!    xemu's `FILE=` convention.

use std::{env, path::PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let linker_script = manifest_dir.join("linker.ld");
    let trap_asm = manifest_dir.join("src/hal/arch/riscv/trap/trap.S");

    println!("cargo:rustc-link-arg=-T{}", linker_script.display());
    println!("cargo:rerun-if-changed={}", linker_script.display());
    println!("cargo:rerun-if-changed={}", trap_asm.display());

    // Guest blob wiring.
    let x_guest = env::var("X_GUEST").unwrap_or_else(|_| "guests/hello.bin".into());
    let abs: PathBuf = if std::path::Path::new(&x_guest).is_absolute() {
        PathBuf::from(&x_guest)
    } else {
        manifest_dir.join(&x_guest)
    };
    let abs_str = abs
        .to_str()
        .expect("X_GUEST path is not valid UTF-8")
        .to_owned();
    println!("cargo:rustc-env=XVISOR_GUEST_BIN={}", abs_str);
    println!("cargo:rerun-if-env-changed=X_GUEST");
    println!("cargo:rerun-if-changed={}", abs_str);
}
