//! Test module root. Only declares the test submodules; the logic lives in the
//! individual files (e.g. `test.rs`).

mod commands;
mod network;
mod printer_queue;
mod status;
mod test;
#[cfg(all(desktop, not(target_os = "windows")))]
mod unix_base;
#[cfg(target_os = "windows")]
mod windows;
