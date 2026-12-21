use crate::models::{PaperStatus, PrinterStatus};
use crate::status::{interpret, is_reply};
use serde_json::json;
use std::io::ErrorKind;

const IDLE: Option<u8> = Some(0x12);

fn status(replies: [Option<u8>; 4]) -> PrinterStatus {
    interpret(replies).unwrap()
}

#[test]
fn a_ready_printer() {
    // 0x16: the drawer pin is high, which is not a problem.
    let status = status([Some(0x16), IDLE, IDLE, IDLE]);
    assert_eq!(
        serde_json::to_value(status).unwrap(),
        json!({ "online": true, "paper": "ok", "cover_open": false, "error": false })
    );
}

#[test]
fn an_open_cover() {
    let status = status([Some(0x1A), Some(0x16), IDLE, IDLE]);
    assert_eq!(status.online, Some(false));
    assert_eq!(status.cover_open, Some(true));
    assert_eq!(status.error, Some(false));
}

#[test]
fn paper_states() {
    let paper = |offline, paper| status([IDLE, offline, IDLE, paper]).paper;
    assert_eq!(paper(IDLE, Some(0x1E)), Some(PaperStatus::Low));
    assert_eq!(paper(IDLE, Some(0x72)), Some(PaperStatus::Out));
    assert_eq!(paper(IDLE, Some(0x7E)), Some(PaperStatus::Out));
    // Some printers only report it as the reason for being offline.
    assert_eq!(paper(Some(0x32), None), Some(PaperStatus::Out));
    assert_eq!(paper(Some(0x32), IDLE), Some(PaperStatus::Out));
    assert_eq!(paper(IDLE, None), None);
}

#[test]
fn errors() {
    let error = |offline, error| status([IDLE, offline, error, IDLE]).error;
    for cause in [0x1A, 0x32, 0x52] {
        assert_eq!(error(IDLE, Some(cause)), Some(true), "{cause:#X}");
    }
    assert_eq!(error(Some(0x52), None), Some(true));
    assert_eq!(error(None, IDLE), Some(false));
    assert_eq!(error(None, None), None);
}

#[test]
fn unanswered_parts_are_null() {
    let value = serde_json::to_value(status([IDLE, None, None, None])).unwrap();
    assert_eq!(
        value,
        json!({ "online": true, "paper": null, "cover_open": null, "error": null })
    );
}

#[test]
fn no_answer_at_all_is_an_error() {
    let err = interpret([None; 4]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::TimedOut);
}

#[test]
fn replies_are_told_from_other_data() {
    for reply in [0x12, 0x16, 0x1A, 0x1E, 0x32, 0x52, 0x72, 0x7E] {
        assert!(is_reply(reply), "{reply:#X}");
    }
    // XON, XOFF, start of an automatic status report, text.
    for other in [0x00, 0x0F, 0x10, 0x11, 0x13, 0x14, b'A', 0xFF] {
        assert!(!is_reply(other), "{other:#X}");
    }
}
