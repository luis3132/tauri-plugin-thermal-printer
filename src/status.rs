//! Meaning of the real-time status (`DLE EOT n`). Reading it is up to each transport:
//! `src/network.rs`, `PrinterStatusReader.kt` and `StatusReader.swift`.

use std::io::{Error, ErrorKind, Result};

use crate::models::{PaperStatus, PrinterStatus};

/// Answers to `DLE EOT 1` to `DLE EOT 4`: printer, offline cause, error cause and paper.
/// `None` if that one was not answered.
pub(crate) type Replies = [Option<u8>; 4];

/// Every answer has these bits fixed, which tells it from other data sent by the printer.
#[cfg(not(target_os = "ios"))]
pub(crate) fn is_reply(byte: u8) -> bool {
    byte & 0b1001_0011 == 0b0001_0010
}

pub(crate) fn interpret(replies: Replies) -> Result<PrinterStatus> {
    if replies.iter().all(Option::is_none) {
        return Err(Error::new(
            ErrorKind::TimedOut,
            "The printer did not answer. It may not support status requests (DLE EOT)",
        ));
    }

    let [printer, offline, error, paper] = replies;
    let bits = |reply: Option<u8>, mask: u8| reply.map(|reply| reply & mask != 0);

    let stopped_without_paper = bits(offline, 0x20);
    let paper = match (bits(paper, 0x60), stopped_without_paper) {
        (Some(true), _) | (_, Some(true)) => Some(PaperStatus::Out),
        (Some(false), _) if bits(paper, 0x0C) == Some(true) => Some(PaperStatus::Low),
        (Some(false), _) => Some(PaperStatus::Ok),
        (None, _) => None,
    };

    // Cutter (0x08), unrecoverable (0x20) and auto-recoverable (0x40) errors.
    let error = match (bits(offline, 0x40), bits(error, 0x68)) {
        (None, None) => None,
        (offline, error) => Some(offline == Some(true) || error == Some(true)),
    };

    Ok(PrinterStatus {
        online: bits(printer, 0x08).map(|offline| !offline),
        paper,
        cover_open: bits(offline, 0x04),
        error,
    })
}
