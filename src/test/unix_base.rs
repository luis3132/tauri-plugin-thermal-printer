//! Unit tests for the CUPS backend's error reporting. They run `sh` in place of
//! `lp`/`lpstat`, so they need neither CUPS nor a printer.

use crate::desktop_printers::unix_base::{lpstat_stdout, pipe_to_command};
use std::io::ErrorKind;
use std::process::Command;

fn sh(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    command
}

#[test]
fn print_succeeds_when_the_command_reads_everything() {
    pipe_to_command(sh("test $(wc -c) -eq 300000"), &vec![0; 300_000]).unwrap();
}

#[test]
fn print_error_includes_the_reason() {
    let err = pipe_to_command(
        sh("cat >/dev/null; echo 'no such printer' >&2; exit 1"),
        b"x",
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("no such printer"), "{err}");
}

#[test]
fn print_error_is_not_hidden_by_a_broken_pipe() {
    // Larger than the pipe buffer, so the write fails once the command is gone.
    let err = pipe_to_command(
        sh("echo 'no such printer' >&2; exit 1"),
        &vec![0; 3_000_000],
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("no such printer"), "{err}");
}

#[test]
fn print_fails_if_the_command_ignores_part_of_the_data() {
    let err = pipe_to_command(sh("exit 0"), &vec![0; 3_000_000]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::BrokenPipe);
}

#[test]
fn missing_command_says_cups_is_not_installed() {
    let err = pipe_to_command(Command::new("no-such-lp-command"), b"x").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert!(err.to_string().contains("CUPS is not installed"), "{err}");
}

#[test]
fn lpstat_without_printers_is_an_empty_list() {
    let output = sh("echo 'lpstat: No destinations added.' >&2; exit 1")
        .output()
        .unwrap();
    assert_eq!(lpstat_stdout(output).unwrap(), "");
}

#[test]
fn lpstat_with_a_stopped_scheduler_is_an_error() {
    let output = sh("echo 'lpstat: Scheduler is not running.' >&2; exit 1")
        .output()
        .unwrap();
    let err = lpstat_stdout(output).unwrap_err().to_string();
    assert!(err.contains("Scheduler is not running"), "{err}");
}

#[test]
fn lpstat_output_is_returned() {
    let output = sh("echo 'printer POS is idle.'").output().unwrap();
    assert_eq!(lpstat_stdout(output).unwrap(), "printer POS is idle.\n");
}
