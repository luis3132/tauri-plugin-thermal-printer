# API reference

Four functions, all imported from the JS package:

```ts
import {
  list_thermal_printers,
  get_thermal_printer_status,
  print_thermal_printer,
  test_thermal_printer,
} from "tauri-plugin-thermal-printer";
```

Each one needs its permission in your app's capabilities; `thermal-printer:default` grants
all four. See [Getting started](getting-started.md#3-allow-the-commands).

- [`list_thermal_printers`](#list_thermal_printers)
- [`get_thermal_printer_status`](#get_thermal_printer_status)
- [`print_thermal_printer`](#print_thermal_printer)
  - [Paper sizes](#paper-sizes)
- [`test_thermal_printer`](#test_thermal_printer)
- [Errors](#errors)
- [Several jobs at once](#several-jobs-at-once)

---

## `list_thermal_printers`

Lists the printers the app can use.

```ts
const printers = await list_thermal_printers();
```

```json
[
  { "name": "TM-T20II", "interface_type": "usb", "identifier": "//EPSON/TM-T20II", "status": "idle" },
  { "name": "Kitchen", "interface_type": "Network", "identifier": "192.168.1.100:9100", "status": "IDLE" }
]
```

Each `PrinterInfo` has:

- `name`: the printer's name. **On desktop, this is what you pass as `printer`.**
- `identifier`: **on Android and iOS, this is what you pass as `printer`.** On desktop it
  is the device or port the system uses, such as a CUPS device URI or a Windows port, and
  it cannot be used to print.
- `interface_type`: how it is connected, such as `"USB"`, `"Network"`, `"Bluetooth"` or
  `"BLE"`. The exact text depends on the platform.
- `status`: the state the system or the discovery reports, such as `"idle"`. To ask the
  printer itself, use [`get_thermal_printer_status`](#get_thermal_printer_status).

What gets listed depends on the platform: printers installed in CUPS or Windows on desktop,
and paired, connected or discovered printers on Android and iOS. Network printers you print
to directly (`"host:port"`) are **not listed on desktop**. See
[Connections](connections.md).

It throws if the system's print service is unavailable (for example CUPS is not running).
Having no printers is not an error: you get an empty list.

---

## `get_thermal_printer_status`

Asks the printer whether it is ready, has paper or has its cover open. It takes the same
value as the `printer` field of a print job.

```ts
const status = await get_thermal_printer_status("192.168.1.100:9100");
if (status.paper === "out") alert("The printer is out of paper");
```

```json
{ "online": true, "paper": "ok", "cover_open": false, "error": false }
```

- `online` (boolean | null): ready to print. `false` if, for example, it has no paper or its
  cover is open.
- `paper` (`"ok"` | `"low"` | `"out"` | null): printers without a near-end sensor never
  report `"low"`.
- `cover_open` (boolean | null)
- `error` (boolean | null): a fault, such as a jammed cutter or an overheated head.

A field is `null` when the printer does not answer that question: many generic printers
only answer some of them. If it answers none, the call throws.

| Connection | Available |
| --- | --- |
| Network, as `"host:port"` | Every platform |
| Bluetooth and USB (Android), BLE (iOS) | If the printer can send data back |
| Printers installed in CUPS or Windows | No: the system does not let apps read from them. Use `status` from `list_thermal_printers` |

If the printer is busy with a job from this app, the call waits for it to finish.

---

## `print_thermal_printer`

Prints a ticket. It resolves once the job has been sent, to the printer or to the system's
print queue, and throws if anything fails.

```ts
import { print_thermal_printer, title, text, cut, type PrintJobRequest } from "tauri-plugin-thermal-printer";

const job: PrintJobRequest = {
  printer: "TM-T20II",
  paper_size: "Mm80",
  options: { code_page: 0 },
  sections: [title("MY STORE"), text("Thank you!"), cut()],
};

await print_thermal_printer(job);
```

A `PrintJobRequest` has:

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `printer` | string | ✅ | On desktop, the printer's `name`; on Android and iOS, its `identifier` (both from `list_thermal_printers`). On every platform, `"host:port"` prints directly to a network printer. See [Connections](connections.md) |
| `paper_size` | string | ✅ | The paper width: see [Paper sizes](#paper-sizes) |
| `options` | object | ✅ | The code page and how text is encoded: see [Text encoding](text-encoding.md) |
| `sections` | array | ✅ | What to print: see the [section reference](sections.md). Cannot be empty |

The JSON files in the [examples](examples/README.md) are complete print jobs you can send as
they are, after changing `printer`.

### Paper sizes

| `paper_size` | Paper | Characters per line (font A) | Width in dots |
| --- | --- | --- | --- |
| `"Mm40"` | 40 mm | 21 | 256 |
| `"Mm44"` | 44 mm | 24 | 288 |
| `"Mm58"` | 58 mm, the usual small size | 32 | 384 |
| `"Mm72"` | 72 mm | 42 | 512 |
| `"Mm80"` | 80 mm, the usual large size | 48 | 576 |
| `"Mm104"` | 104 mm | 62 | 752 |

The JS package exports the same values:

```ts
import {
  PAPER_SIZE_CHARS_PER_LINE, PAPER_SIZE_PIXELS_WIDTH, DEFAULT_PAPER_SIZE,
  getPaperSizeCharsPerLine, getPaperSizePixelsWidth,
} from "tauri-plugin-thermal-printer";

PAPER_SIZE_CHARS_PER_LINE["Mm58"]; // 32
getPaperSizePixelsWidth("Mm58");   // 384
DEFAULT_PAPER_SIZE;                // "Mm80"
```

Use them to size [table columns](sections.md#table) and [images](sections.md#image).

---

## `test_thermal_printer`

Prints a test page that shows what the printer can do. Useful to try a new printer or a code
page.

```ts
await test_thermal_printer({
  printer_info: {
    printer: "TM-T20II",
    paper_size: "Mm80",
    options: { code_page: 0 },
    sections: [], // ignored
  },
  include_barcode_types: true,
  test_cash_drawer: false,
});
```

`printer_info` is a [print job](#print_thermal_printer) whose `sections` are ignored. The
rest are optional switches:

| Option | Default | Prints |
| --- | --- | --- |
| `include_text` | `true` | A header and some plain text |
| `include_custom_text` / `custom_text` | `false` / `null` | Your own text |
| `include_text_styles` | `true` | Bold, underline and inverted text |
| `include_alignment` | `true` | Left, center and right |
| `include_columns` | `true` | A table |
| `include_separators` | `true` | Separator lines |
| `include_barcode` | `true` | A barcode |
| `include_barcode_types` | `false` | One barcode of each type |
| `include_qr` | `true` | A QR code |
| `include_image` / `image_base64` | `false` / `null` | Your image |
| `include_beep` | `true` | A beep |
| `test_cash_drawer` | `false` | Opens the cash drawer |
| `cut_paper` | `true` | Cuts at the end |
| `test_feed` | `true` | Paper feed |
| `test_all_fonts` | `false` | Fonts A, B and C |
| `test_invert` | `false` | Inverted text |
| `test_rotate` | `false` | Rotated text |
| `test_double_strike` | `false` | Double-strike text |
| `test_spacing` | `false` | Line and character spacing |
| `test_positioning` | `false` | Tab stops, position and margins |
| `test_beep2` | `false` | The generic beep |
| `test_logo` | `false` | Stores `image_base64` as the printer's logo and prints it. It writes to the printer's flash memory: see [Logo](sections.md#logo) |

---

## Errors

Every function throws a **string** that says what went wrong. Wrap the calls in
`try/catch`:

```ts
try {
  await print_thermal_printer(job);
} catch (error) {
  // For example:
  // "Printer not specified"
  // "Barcode type 'EAN13' only accepts numeric digits"
  // "QR data length 5000 exceeds maximum 4296 for error correction level 'M'"
  // "Table row 2 has 2 cells but 3 columns declared"
  // "column_widths sum (45) must equal paper chars_per_line (48)"
  // "Invalid align 'centre': expected one of 'left', 'center', 'right'"
  // "Invalid QR size 20: expected 1 to 16"
  console.error("Print failed:", error);
}
```

The whole ticket is checked before anything is sent, so an invalid section means nothing
is printed.

## Several jobs at once

On Android and iOS, jobs sent to the same printer at the same time print one after another,
in the order they were sent, and a status request waits for the job in progress. Network
printers on desktop use the same queue. A job fails with
`"The printer is still busy with a previous job"` if the one printing does not finish within
5 minutes.

Printers installed in CUPS or Windows use the system's print queue instead.
