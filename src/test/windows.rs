//! Unit tests for the Windows spooler backend. None of them prints anything.

use crate::desktop_printers::windows::{
    get_printers_info_win, print_raw_data_win, status_text, write_fully,
};
use std::io::{Error, ErrorKind};
use winapi::shared::winerror::{ERROR_INVALID_PRINTER_NAME, RPC_S_SERVER_UNAVAILABLE};
use winapi::um::winspool::*;

#[test]
fn single_status_bits_have_their_own_text() {
    assert_eq!(status_text(0), "Idle");
    assert_eq!(status_text(PRINTER_STATUS_OFFLINE), "Offline");
    assert_eq!(status_text(PRINTER_STATUS_PAPER_OUT), "Paper Out");
    assert_eq!(status_text(PRINTER_STATUS_PRINTING), "Printing");
    assert_eq!(status_text(PRINTER_STATUS_POWER_SAVE), "Unknown");
}

#[test]
fn combined_status_bits_report_the_most_important_one() {
    assert_eq!(
        status_text(PRINTER_STATUS_OFFLINE | PRINTER_STATUS_PAPER_OUT),
        "Offline"
    );
    assert_eq!(
        status_text(PRINTER_STATUS_ERROR | PRINTER_STATUS_PAPER_OUT),
        "Paper Out"
    );
    assert_eq!(
        status_text(PRINTER_STATUS_PRINTING | PRINTER_STATUS_TONER_LOW),
        "Printing"
    );
    assert_eq!(
        status_text(PRINTER_STATUS_POWER_SAVE | PRINTER_STATUS_PAUSED),
        "Paused"
    );
}

#[test]
fn partial_writes_continue_until_everything_is_sent() {
    let data: Vec<u8> = (0..=255).collect();
    let mut received = Vec::new();
    write_fully(&data, |rest| {
        let n = rest.len().min(100);
        received.extend_from_slice(&rest[..n]);
        Ok(n)
    })
    .unwrap();
    assert_eq!(received, data);
}

#[test]
fn a_write_without_progress_is_an_error() {
    let mut calls = 0;
    let err = write_fully(&[0; 10], |_| {
        calls += 1;
        Ok(if calls == 1 { 4 } else { 0 })
    })
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::WriteZero);
    assert!(err.to_string().contains("4 of 10 bytes"), "{err}");
}

#[test]
fn write_errors_keep_their_code() {
    let err = write_fully(&[0; 10], |_| Err(Error::from_raw_os_error(5))).unwrap_err();
    assert_eq!(err.raw_os_error(), Some(5));
}

/// Real spooler call: the error code must survive the cleanup. The second code is for
/// machines whose print spooler is stopped.
#[test]
fn unknown_printer_reports_the_windows_error() {
    let code = print_raw_data_win("no-such-printer-xyz", b"x")
        .unwrap_err()
        .raw_os_error()
        .unwrap() as u32;
    assert!(
        [ERROR_INVALID_PRINTER_NAME, RPC_S_SERVER_UNAVAILABLE].contains(&code),
        "unexpected error {code}"
    );
}

/// Real spooler call, with whatever printers the machine has.
#[test]
fn printers_are_listed_with_their_names() {
    match get_printers_info_win() {
        Ok(printers) => {
            println!("{printers:#?}");
            assert!(printers.iter().all(|printer| !printer.name.is_empty()));
        }
        Err(err) => assert_eq!(err.raw_os_error(), Some(RPC_S_SERVER_UNAVAILABLE as i32)),
    }
}
