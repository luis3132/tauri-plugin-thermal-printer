# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- The documentation moved from the README to pages in
  [`docs/`](https://github.com/luis3132/tauri-plugin-thermal-printer/tree/main/docs), and the
  README is now a short introduction.
- The example tickets are JSON files in
  [`docs/examples`](https://github.com/luis3132/tauri-plugin-thermal-printer/tree/main/docs/examples),
  each with a preview drawn from the bytes the plugin really sends. A test checks that every
  example is accepted and that its preview is up to date.

### Fixed

- Documentation that did not match the plugin:
  - The JS package was imported as `tauri-plugin-thermal-printer-api` in some snippets; it
    is `tauri-plugin-thermal-printer`.
  - `paper_size` and a table's `truncate` were described as optional; both are required.
  - Table cell styles were shown in examples, but they are ignored: the whole table uses the
    current global styles.
  - A `Beep` `duration` was described in milliseconds; it is 1–9.
  - A `Cut` `feed` was described in lines; it is in the printer's motion units.
  - The `set_logo` example lacked the required `align` and `size`.
  - No `Cut` is added automatically, and there is no `options.cut_paper`.
  - Titles fit half as many characters per line: one example wrapped.
  - Several `test_thermal_printer` options were missing.

## [2.2.0] - 2026-12-21

### Added

- `get_thermal_printer_status(printer)`: asks the printer whether it is online, has
  paper, has its cover open or has a fault. Works over the network on every platform,
  and over Bluetooth, USB (Android) and BLE (iOS) if the printer can send data back.
  Apps that list permissions one by one need
  `thermal-printer:allow-get-thermal-printer-status`.
- Linux, macOS and Windows: a `printer` like `"192.168.1.50:9100"` prints directly over
  the network, without installing it in CUPS or Windows first. It already worked on
  Android and iOS.
- Host names (`"printer.local:9100"`) and IPv6 addresses in brackets
  (`"[fe80::1]:9100"`) work on every platform. Android only accepted IPv4.

### Changed

- Android: network printing now shares the desktop implementation. A printer that stops
  accepting data makes the print fail after 20 s, instead of leaving it stuck.
- Options with a fixed set of values (`align`, `font`, text and image `size`, cut and
  logo `mode`, `feed_type`, `barcode_type`, `text_position`, `databar_type` and QR
  `error_correction`) now reject unknown values with an error that lists the accepted
  ones. Before, a typo printed with a default value and no warning. **Tickets that
  relied on that now fail.** Upper and lower case are accepted in all of them.
- Numbers outside the documented range (code `size`, `width`, `model`, `columns`,
  `error_correction`…, logo `key_code` and drawer `pin`) are also rejected, instead of
  being replaced with a default. The README said a barcode `width` of 1 was valid; the
  range is 2–6, and 1 was already being replaced with 3.
- Images over 16384 pixels per side, or over 256 MB once decoded, are rejected with a
  clear error. A small file can declare huge dimensions and use up the memory.

### Fixed

- Android/iOS: jobs sent at the same time to the same printer are printed one after
  another, in order, instead of competing for the connection or mixing on paper.
- Printing and listing printers no longer hold one of the app's async worker
  threads while they wait for the printer: the work now runs on the runtime's
  blocking thread pool.
- Linux/macOS: a failed print now reports the reason given by `lp` (for example
  "The printer or class does not exist") instead of only its exit status or
  "Broken pipe".
- Linux/macOS: listing printers returns an error when the CUPS scheduler is not
  running, instead of an empty list. Having no printers is still an empty list.
- Linux/macOS: if CUPS is not installed, the error says so.
- Android USB: a printer that stops accepting data no longer leaves the print
  stuck forever; it fails and reports how many bytes were sent.
- Windows: print errors keep the real Windows error; cleaning up could overwrite it.
- Windows: a partial write continues with the rest of the job, or fails, instead of
  being reported as a successful print.
- Windows: a printer with several conditions at once (for example offline and out of
  paper) reports the most important one instead of "Unknown".
- Windows: shared network printers the user is connected to are now listed.
- Windows: listing printers returns an error when the print spooler is stopped,
  instead of an empty list.
- iOS: `list_thermal_printers` only worked once; later calls never resolved.
- iOS: starting a print while another was running left the first call pending forever.
- iOS: long jobs are no longer cut by a fixed time limit (20 s over BLE, 10 s over the
  network). A print now fails only if the printer makes no progress for 20 s.
- iOS BLE: data is no longer lost when the system's write queue is full, and a printer
  that disconnects midway is reported right away.

## [2.1.6] - 2026-12-16

No changes to the public API or to how printing behaves.

### Changed

- Minimum supported Rust version is now **1.88** (was 1.77.2), as required by
  `image` 0.25 and `encoding_rs` 0.8.44.
- Dependencies updated: `image` 0.25, `base64` 0.23, `kamadak-exif` 0.6.
  The minimum `tauri` (2.9.5) and `@tauri-apps/api` (2.10.1) are unchanged, so
  apps are not forced onto a newer Tauri.
- Android: `androidx.core:core-ktx` 1.13.1 (was 1.9.0), the newest version that
  does not require apps to raise `compileSdk` or their Android Gradle plugin.
- Android: the plugin no longer declares `appcompat` and `material`, which it
  never used. Tauri apps already include both.
- Android: the standalone Gradle setup uses AGP 8.13.0 and Kotlin 2.2.10, so the
  plugin builds on its own again with current Tauri. Inside an app, the app's
  AGP and Kotlin are used, as before.

### Removed

- The unused `printers` crate dependency on Linux and macOS.
- Dead code: an unused PowerShell printer struct on Windows, an always-true
  platform check on mobile, and the platform-specific desktop printer code that
  was compiled into mobile builds without being used.

### Internal

- GitHub Actions CI: rustfmt, clippy (`-D warnings`) and tests on Linux, Windows
  and macOS; Android library build; iOS check (including the Swift package); JS
  type-check and build. It also runs on release tags and checks that the tag
  matches the version in `Cargo.toml` and `package.json`.
- `cargo fmt` across the crate and all clippy warnings fixed.
- `android/.gradle/` and `android/local.properties` are no longer tracked.
- Native unit tests for Android (Kotlin) and iOS (Swift).

## [2.1.5] - 2026-10-25

### Fixed

- Android Bluetooth: large jobs such as images printed only partially. Data is
  now written in chunks and the socket stays open until the printer confirms
  delivery (`DLE EOT 1` reply, or a size-based timeout).
- Images are sent as `GS v 0` in 24-row bands, so generic printers with small
  buffers start printing right away instead of printing in pieces or garbage.
- `table()` accepts the sections returned by `text()` as cells, as the README
  shows.
- Android: a paired Bluetooth printer can be addressed by its name when the
  identifier is not a MAC, USB or network address.

### Added

- Full example app in `examples/tauri-app` with sample receipts, images and the
  Android project.

## [2.1.4] - 2026-07-23

### Added

- NV logo: store an image in the printer's non-volatile memory (`setLogo`,
  `FS q`) and print it later (`logo`, `FS p`).
- Tables: `word_wrap` option to wrap cells by word instead of by character.

### Removed

- The template `ping` command and its permissions.

## [2.1.2] - 2026-07-18

### Added

- Barcodes: Aztec, GS1 DataBar 2D, MaxiCode and Composite symbols.
- Printer control: generic buzzer (`Beep2`), double-strike, line spacing,
  character spacing, absolute position, tab stops, left margin and print area
  width.

## [2.1.0] - 2026-07-17

### Added

- iOS support: discovery and printing over the network (Bonjour) and BLE.
- Android: network and USB printers, alongside Bluetooth.

Earlier versions are listed in the git history.

[Unreleased]: https://github.com/luis3132/tauri-plugin-thermal-printer/compare/2.2.0...HEAD
[2.2.0]: https://github.com/luis3132/tauri-plugin-thermal-printer/compare/2.1.6...2.2.0
[2.1.6]: https://github.com/luis3132/tauri-plugin-thermal-printer/compare/2.1.5...2.1.6
[2.1.5]: https://github.com/luis3132/tauri-plugin-thermal-printer/compare/2.1.4...2.1.5
[2.1.4]: https://github.com/luis3132/tauri-plugin-thermal-printer/compare/2.1.2...2.1.4
[2.1.2]: https://github.com/luis3132/tauri-plugin-thermal-printer/compare/2.1.0...2.1.2
[2.1.0]: https://github.com/luis3132/tauri-plugin-thermal-printer/releases/tag/2.1.0
