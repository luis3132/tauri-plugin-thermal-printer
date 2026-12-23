# How it works

The plugin turns a print job, written as JSON, into **ESC/POS**: the command language nearly
every thermal receipt printer understands. Then it sends those bytes to the printer in the
way each platform allows.

```text
Your app (JS/TS)
    │  print_thermal_printer(job)
    ▼
Rust core ── checks the job and builds the ESC/POS bytes (the same on every platform)
    │
    ├── "host:port" on desktop or Android ─────────► TCP connection to the printer
    ├── Linux / macOS ── CUPS (lp -o raw) ─────────► USB or network printer
    ├── Windows ──────── print spooler (RAW) ──────► USB or network printer
    ├── Android ──────── Kotlin ───────────────────► Bluetooth or USB printer
    └── iOS ──────────── Swift ────────────────────► network or BLE printer
```

## Building the ticket

`src/process/process_print.rs` goes through the sections in order and asks each one for its
commands, from the modules in `src/commands_esc_pos/`. It keeps track of the current
[global styles](sections.md#globalstyles), so each section only sends the style changes it
needs.

A ticket starts by resetting the printer (`ESC @`) and selecting the code page (`ESC t`).
Then each section adds its commands, for example:

| Section | Commands |
| --- | --- |
| Text with `bold` and `align: "center"` | `ESC E 1`, `ESC a 1`, the text, a line feed, and the commands that undo the styles |
| Qr | `GS ( k`: model, size, error correction, the data, then print |
| Barcode | `GS h` height, `GS w` width, `GS H` text position, `GS k` the data |
| Image | The picture turned to black and white, sent in bands with `GS v 0` |
| Cut | `GS V` |

The whole ticket is built and checked before anything is sent, so an invalid section means
nothing is printed.

## Sending it

| Where | Code | How |
| --- | --- | --- |
| Network printers (desktop, Android) | `src/network.rs` | A TCP connection to `host:port`, writing in small chunks so a printer that stops reading is noticed |
| Linux and macOS | `src/desktop_printers/unix_base.rs` | `lp -d <name> -o raw`; `lpstat` to list printers |
| Windows | `src/desktop_printers/windows.rs` | The Windows print spooler (`OpenPrinter`, `WritePrinter`) with the `RAW` data type |
| Android | `android/src/main/java/` | Bluetooth (RFCOMM) and USB (`bulkTransfer`); network discovery with NSD |
| iOS | `ios/Sources/` | Network (`NWConnection`) and BLE (CoreBluetooth); discovery with Bonjour |

On Android and iOS, jobs for the same printer wait in a queue (`src/printer_queue.rs`), so two
tickets sent at once do not mix on the paper.

## Reading the status

[`get_thermal_printer_status`](api.md#get_thermal_printer_status) sends the real-time status
requests `DLE EOT 1` to `4` and reads the answers. The Kotlin and Swift code only send and
receive bytes; `src/status.rs` interprets them the same way on every platform.

## The example previews

The previews in [`docs/examples`](examples/README.md) are not drawings: a test builds each
example with the plugin and draws the **bytes it would send to the printer**
(`src/test/preview.rs`). If an example or the plugin changes, the test fails until the
previews are updated:

```sh
UPDATE_PREVIEWS=1 cargo test examples
```

The preview understands the commands the plugin sends, but it is an approximation: real
printers use their own fonts and spacing. Codes it cannot draw, such as PDF417, and logos
stored in the printer appear as labelled boxes.
