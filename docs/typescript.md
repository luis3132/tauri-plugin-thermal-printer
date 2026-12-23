# TypeScript helpers

The JS package has types for every print job, plus constants and builder functions so you
do not write the JSON by hand. Everything is imported from `tauri-plugin-thermal-printer`.

## Section builders

Each builder returns one section. They are equivalent to the JSON in the
[section reference](sections.md), which also shows the options of each one.

```ts
import {
  print_thermal_printer, type PrintJobRequest,
  title, subtitle, text, line, table, qr, numericBarcode, numericBarcodeData,
  feed, cut, beep, globalStyles,
} from "tauri-plugin-thermal-printer";

const job: PrintJobRequest = {
  printer: "TM-T20II",
  paper_size: "Mm80",
  options: { code_page: 0 },
  sections: [
    title("DEMO STORE"),
    subtitle("Receipt #A-1001", { align: "center" }),
    text("2025-03-30 14:22", { align: "center" }),
    line("="),
    globalStyles({ bold: true }),
    table(3, [[text("QTY"), text("ITEM"), text("TOTAL")]], { column_widths: [6, 30, 12] }),
    globalStyles({}),
    table(3, [
      [text("1"), text("Americano"), text("$2.50")],
      [text("2"), text("Croissant"), text("$7.00")],
    ], { column_widths: [6, 30, 12] }),
    line(),
    text("Total: $9.50", { bold: true, align: "right" }),
    qr("https://example.com/r/A-1001", { size: 6, align: "center" }),
    numericBarcode(numericBarcodeData("7501234567893"), "EAN13", { align: "center" }),
    feed(2),
    beep(),
    cut(),
  ],
};

await print_thermal_printer(job);
```

| Builder | Section | Defaults |
| --- | --- | --- |
| `title(text, styles?)` | [Title](sections.md#title) | |
| `subtitle(text, styles?)` | [Subtitle](sections.md#subtitle) | |
| `text(text, styles?)` | [Text](sections.md#text) | |
| `line(character?)` | [Line](sections.md#line) | `"-"` |
| `table(columns, body, options?)` | [Table](sections.md#table) | `truncate: true`, `word_wrap: false` |
| `globalStyles(styles)` | [GlobalStyles](sections.md#globalstyles) | |
| `reset()` | [GlobalStyles](sections.md#globalstyles) with `reset: true` | |
| `feed(value, type?)` | [Feed](sections.md#feed) | `"lines"` |
| `cut(mode?, feed?)` | [Cut](sections.md#cut) | `"partial"`, `4` |
| `beep(times?, duration?)` | [Beep](sections.md#beep) | `1`, `3` |
| `beep2(times?, duration?)` | [Beep2](sections.md#beep2) | `1`, `3` |
| `drawer(pin?, pulse_time?)` | [Drawer](sections.md#drawer) | `2`, `120` |
| `lineSpacing(value?)` | [LineSpacing](sections.md#linespacing) | printer default |
| `charSpacing(value)` | [CharSpacing](sections.md#charspacing) | |
| `position(value)` | [Position](sections.md#position) | |
| `tabStops(positions)` | [TabStops](sections.md#tabstops) | |
| `leftMargin(value)` | [LeftMargin](sections.md#leftmargin) | |
| `printAreaWidth(value)` | [PrintAreaWidth](sections.md#printareawidth) | |
| `qr(data, options?)` | [Qr](sections.md#qr) | `size: 6`, `error_correction: "M"`, `model: 2` |
| `numericBarcode`, `code39Barcode`, `codabarBarcode`, `asciiBarcode`, `gs1Barcode` | [Barcode](sections.md#barcode) | `width: 3`, `height: 80`, `text_position: "below"` |
| `barcode(data, type?, options?)` | [Barcode](sections.md#barcode), deprecated | `"CODE128"` |
| `dataMatrix(data, size?)` | [DataMatrix](sections.md#datamatrix) | `6` |
| `pdf417(data, options?)` | [Pdf417](sections.md#pdf417) | `columns: 0`, `rows: 0`, `width: 2`, `height: 3`, `error_correction: 2` |
| `aztec`, `gs1Databar2d`, `maxicode`, `composite` | [Advanced 2D codes](sections.md#advanced-2d-codes) | |
| `image(data, options?)` | [Image](sections.md#image) | `max_width: 0`, `align: "center"`, `dithering: true`, `size: "normal"` |
| `logo(key_code?, mode?)` | [Logo](sections.md#logo) | `1`, `"normal"` |
| `setLogo(data, options?)` | [Logo](sections.md#logo) with `set_logo` | `max_width: 0`, `dithering: true` |

## Constants

Instead of typing the strings, you can use these constants:

```ts
import { TEXT_ALIGN, TEXT_SIZE, BARCODE_TYPE, QR_ERROR_CORRECTION } from "tauri-plugin-thermal-printer";

text("Total", { align: TEXT_ALIGN.RIGHT, size: TEXT_SIZE.DOUBLE });
qr("https://example.com", { error_correction: QR_ERROR_CORRECTION.H });
```

| Constant | Values |
| --- | --- |
| `TEXT_ALIGN` | `LEFT` `CENTER` `RIGHT` |
| `TEXT_SIZE` | `NORMAL` `HEIGHT` `WIDTH` `DOUBLE` |
| `TEXT_FONT` | `A` `B` `C` |
| `BARCODE_TYPE` | `UPC_A` `UPC_E` `EAN13` `EAN8` `CODE39` `ITF` `CODABAR` `CODE93` `CODE128` `GS1_128` `GS1_DATABAR_OMNI` `GS1_DATABAR_TRUNCATED` `GS1_DATABAR_LIMITED` `GS1_DATABAR_EXPANDED` |
| `BARCODE_TEXT_POSITION` | `NONE` `ABOVE` `BELOW` `BOTH` |
| `QR_ERROR_CORRECTION` | `L` `M` `Q` `H` |
| `IMAGE_MODE` | `NORMAL` `DOUBLE_WIDTH` `DOUBLE_HEIGHT` `QUADRUPLE` |
| `CUT_MODE` | `FULL` `PARTIAL` |
| `ENCODE` | Every text encoding: see [Text encoding](text-encoding.md) |

Paper size constants and helpers are described in [Paper sizes](api.md#paper-sizes).

## Loading an example ticket

The [example tickets](examples/README.md) are complete print jobs in JSON. To print one from
your app, import it and set your printer:

```ts
import { print_thermal_printer, type PrintJobRequest } from "tauri-plugin-thermal-printer";
import receipt from "./supermarket-receipt.json";

await print_thermal_printer({ ...(receipt as PrintJobRequest), printer: "TM-T20II" });
```

The extra `title` and `description` fields are ignored when printing.
