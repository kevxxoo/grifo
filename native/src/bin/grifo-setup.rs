//! Instalador de Grifo como binario aparte (payload embebido por el workflow).
#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "../i18n.rs"]
mod i18n;
#[path = "../theme.rs"]
mod theme;
#[path = "../setup.rs"]
mod setup;
fn main() -> eframe::Result { setup::run() }
