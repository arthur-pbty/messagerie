//! Joint au programme son icône, son nom, et ce que Windows doit savoir de lui.

use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=resources");
    if env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo le donne")).join("setup.res");
    let made = Command::new("llvm-rc")
        .args(["/C", "65001", "/FO"])
        .arg(&out)
        .arg("resources/setup.rc")
        .status();
    assert!(made.is_ok_and(|made| made.success()), "il manque llvm-rc : make windows-setup");
    println!("cargo:rustc-link-arg-bin=messagerie-setup={}", out.display());
    // Les bibliothèques qu'il charge en s'ouvrant ne viennent que de Windows.
    println!("cargo:rustc-link-arg-bin=messagerie-setup=/DEPENDENTLOADFLAG:0x800");
}
