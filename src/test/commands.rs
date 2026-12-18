//! Unit tests for `run_blocking`, which keeps printer I/O off the async workers.

use crate::commands::run_blocking;
use crate::error::{Error, Result};
use std::thread;
use tauri::async_runtime::{block_on, spawn};

#[test]
fn run_blocking_returns_the_result() {
    assert_eq!(block_on(run_blocking(|| Ok(42))).unwrap(), 42);
}

#[test]
fn run_blocking_keeps_the_original_error() {
    let result: Result<()> = block_on(run_blocking(|| {
        Err(Error::Io(std::io::Error::other("printer on fire")))
    }));
    assert_eq!(result.unwrap_err().to_string(), "printer on fire");
}

#[test]
fn run_blocking_leaves_the_async_worker() {
    // Spawned so that the caller is a runtime worker, as in a real command.
    let (caller, worker) = block_on(spawn(async {
        let caller = thread::current().id();
        let worker = run_blocking(|| Ok(thread::current().id())).await.unwrap();
        (caller, worker)
    }))
    .unwrap();
    assert_ne!(caller, worker);
}

#[test]
fn run_blocking_turns_a_panic_into_an_error() {
    let result: Result<()> = block_on(run_blocking(|| panic!("boom")));
    let message = result.unwrap_err().to_string();
    assert!(message.starts_with("Printer task failed"), "{message}");
}
