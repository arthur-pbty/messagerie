//! Installe l'app Windows, la remplace et l'enlève. Voir `windows/mod.rs`.
#![windows_subsystem = "windows"]

#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() {
    windows::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Ce programme installe l'app Windows : il ne sert que sous Windows.");
}
