# Section reference

A ticket is a list of **sections** in the `sections` field of a
[print job](api.md#print_thermal_printer). Each section is an object with a single key, the
section type, and its options:

```json
{ "Text": { "text": "Hello", "styles": { "bold": true } } }
```

Every section also has a **helper** in the JS package that builds it for you:

```ts
import { text } from "tauri-plugin-thermal-printer";

text("Hello", { bold: true }); // same as the JSON above
```

Options with a fixed set of values (`align`, `size`, `barcode_type`…) ignore case. Any
other value, or a number outside the range given below, makes the whole job fail with an
error that says what is wrong: nothing is printed.

To see how sections look together, browse the [example tickets](examples/README.md).

## Contents

- **Text:** [Title](#title) · [Subtitle](#subtitle) · [Text](#text) · [Line](#line) ·
  [Table](#table)
- **Styles and layout:** [GlobalStyles](#globalstyles) · [LineSpacing](#linespacing) ·
  [CharSpacing](#charspacing) · [Position](#position) · [TabStops](#tabstops) ·
  [LeftMargin](#leftmargin) · [PrintAreaWidth](#printareawidth)
- **Paper and devices:** [Feed](#feed) · [Cut](#cut) · [Beep](#beep) · [Beep2](#beep2) ·
  [Drawer](#drawer)
- **Codes:** [Qr](#qr) · [Barcode](#barcode) · [DataMatrix](#datamatrix) ·
  [Pdf417](#pdf417) · [Aztec, Gs1Databar2d, MaxiCode and Composite](#advanced-2d-codes)
- **Images:** [Image](#image) · [Logo](#logo)

## How styles work

The `styles` of a `Title`, `Subtitle` or `Text` apply to that section only, and they
**replace** the current styles instead of adding to them: a field you leave out takes its
default value, not the one set by [GlobalStyles](#globalstyles). Leave `styles` out to use
the current global styles.

| Field | Values | Default |
| --- | --- | --- |
| `bold` | `true` / `false` | `false` |
| `underline` | `true` / `false` | `false` |
| `italic` | `true` / `false`. Many printers ignore it | `false` |
| `invert` | `true` / `false`: white text on black | `false` |
| `double_strike` | `true` / `false`: prints each dot twice. Looks bolder on generic printers whose `bold` is faint | `false` |
| `align` | `"left"`, `"center"`, `"right"` | `"left"` |
| `font` | `"A"`, `"B"`, `"C"`. Font B is narrower: more characters fit on a line | `"A"` |
| `size` | `"normal"`, `"height"` (double height), `"width"` (double width), `"double"` | `"normal"` |
| `rotate` | `true` / `false`: rotates the text 90° | `false` |
| `upside_down` | `true` / `false` | `false` |

Double width halves the characters per line: on 80 mm paper, 48 normal characters or 24
wide ones. Longer text continues on the next line.

---

## Text

### Title

Large centered text: double size and centered alignment are forced; the rest comes from
`styles` (or the current styles).

```json
{ "Title": { "text": "MY STORE" } }
```

- `text` (string, required)
- `styles` (object, optional): see [How styles work](#how-styles-work). `size` and `align`
  are ignored.

Because it is double width, a title fits half the usual characters: 24 on 80 mm paper, 16 on
58 mm. A longer one wraps.

```ts
title("MY STORE")
title("MY STORE", { underline: true })
```

### Subtitle

Bold, double-height text.

```json
{ "Subtitle": { "text": "Receipt #001" } }
```

- `text` (string, required)
- `styles` (object, optional): `size` and `bold` are ignored.

```ts
subtitle("Receipt #001")
subtitle("Receipt #001", { align: "center" })
```

### Text

A line of text. Text longer than the paper continues on the next line.

```json
{ "Text": { "text": "Total: $50.00", "styles": { "bold": true, "align": "right" } } }
```

- `text` (string, required). A `\t` jumps to the next [tab stop](#tabstops).
- `styles` (object, optional): see [How styles work](#how-styles-work).

```ts
text("Normal text")
text("Total: $50.00", { bold: true, align: "right" })
```

### Line

A separator: one character repeated across the paper.

```json
{ "Line": { "character": "=" } }
```

- `character` (string, required): only its first character is used.

The length follows the current global styles: half as many characters with double width,
more with font B.

```ts
line()      // "-"
line("=")
```

### Table

Text in columns. Cells that do not fit wrap down **inside their column**, so the columns
always stay aligned.

```json
{
  "Table": {
    "columns": 3,
    "column_widths": [6, 30, 12],
    "header": [{ "text": "QTY" }, { "text": "ITEM" }, { "text": "PRICE" }],
    "body": [
      [{ "text": "2" }, { "text": "Coffee" }, { "text": "$5.00" }],
      [{ "text": "1" }, { "text": "Croissant" }, { "text": "$2.50" }]
    ],
    "truncate": false
  }
}
```

- `columns` (number, required)
- `body` (array of rows, required): each row has exactly `columns` cells, and each cell is
  `{ "text": "..." }`.
- `truncate` (boolean, required): `true` cuts text that does not fit; `false` wraps it.
- `column_widths` (array of numbers, optional): the width of each column in characters.
  There must be one per column, and they must add up to the characters per line of the
  paper (48 on 80 mm, 32 on 58 mm; see [paper sizes](api.md#paper-sizes)). Without it, the
  width is split evenly.
- `header` (array of cells, optional): printed before the body, with `columns` cells.
- `word_wrap` (boolean, optional): when wrapping, keep whole words together instead of
  splitting them at any character. Default `false`.

> **Cell styles are ignored.** The whole table is printed with the current global
> styles, and cells are always aligned to the left. To make a header bold, wrap the table
> in [GlobalStyles](#globalstyles), or print the header as a separate one-row table.

```text
column_widths: [12, 36], a long text in the second column

word_wrap: false (default)               word_wrap: true
Coffee      Long description that does   Coffee      Long description that
            not fit in one line                      does not fit in one line
```

```ts
table(3, [[text("2"), text("Coffee"), text("$5.00")]], {
  header: [text("QTY"), text("ITEM"), text("PRICE")],
  column_widths: [6, 30, 12],
})
```

The `table()` helper sets `truncate: true` unless you pass `truncate: false`.

---

## Styles and layout

### GlobalStyles

Sets the styles for every section after it, until the next `GlobalStyles`. It takes the
same fields as [`styles`](#how-styles-work), and it also **replaces** the current styles:
fields left out go back to their default.

```json
{ "GlobalStyles": { "bold": true, "align": "center" } }
```

```ts
globalStyles({ bold: true, align: "center" })
```

**Reset:** `{ "GlobalStyles": { "reset": true } }` resets the printer (`ESC @`), sets the
code page again and ignores every other field of that section. Helper: `reset()`.

### LineSpacing

The distance between lines, in dots. Leave `value` out (or `null`) to go back to the
printer's default.

```json
{ "LineSpacing": { "value": 20 } }
```

```ts
lineSpacing(20)
lineSpacing()   // default
```

### CharSpacing

Extra space after each character, in dots (0–255).

```json
{ "CharSpacing": { "value": 3 } }
```

```ts
charSpacing(3)
```

### Position

Moves the next text to an absolute horizontal position, in dots from the left margin.

```json
{ "Position": { "value": 200 } }
```

```ts
position(200)
```

### TabStops

Sets where a `\t` in the text jumps to, in characters, in ascending order (up to 32; it
cannot be empty).

```json
{ "TabStops": { "positions": [10, 24] } }
```

```ts
tabStops([10, 24])
text("Item\tQty\tPrice")
```

### LeftMargin

The left margin, in dots.

```json
{ "LeftMargin": { "value": 60 } }
```

```ts
leftMargin(60)
```

### PrintAreaWidth

The width of the printable area, in dots.

```json
{ "PrintAreaWidth": { "value": 512 } }
```

```ts
printAreaWidth(512)
```

These layout commands are classic ESC/POS commands that nearly every printer supports.

---

## Paper and devices

### Feed

Feeds paper.

```json
{ "Feed": { "feed_type": "lines", "value": 3 } }
```

- `feed_type` (string, required): `"lines"` feeds `value` lines, `"dots"` feeds `value`
  dots, and `"line_feed"` sends `value` line breaks.
- `value` (number, required): 0–255.

```ts
feed(3)          // 3 lines
feed(24, "dots")
```

### Cut

Cuts the paper. The printer first feeds the last printed line past the cutter, so nothing
is cut off.

```json
{ "Cut": { "mode": "partial", "feed": 0 } }
```

- `mode` (string, required): `"partial"` leaves a small strip so the ticket does not fall,
  `"full"` cuts all the way. `"partial_alt"` and `"partial_alt2"` are kept for old tickets
  and behave like `"partial"` and `"full"`. Printers with only one kind of cutter use it
  for both.
- `feed` (number, required): extra paper to feed before cutting, in the printer's motion
  units (about a dot each). `0` is fine.

```ts
cut()                // partial, feed 4
cut("full", 0)
```

Nothing is cut unless you add a `Cut` section.

### Beep

Sounds the printer's buzzer with the Epson command (`ESC ( A`).

```json
{ "Beep": { "times": 2, "duration": 3 } }
```

- `times` (number, required): 1–9.
- `duration` (number, required): 1–9; higher is longer.

Values outside 1–9 are moved into that range. Many generic printers ignore this command:
use [Beep2](#beep2) instead.

```ts
beep(2, 3)
```

### Beep2

Sounds the buzzer with the generic command (`ESC B`), for printers that ignore `Beep`.

```json
{ "Beep2": { "times": 2, "duration": 3 } }
```

- `times` (number, required): 1–9.
- `duration` (number, required): 1–9; higher is longer.

Values outside 1–9 are moved into that range.

```ts
beep2(2, 3)
```

### Drawer

Opens the cash drawer connected to the printer.

```json
{ "Drawer": { "pin": 2, "pulse_time": 120 } }
```

- `pin` (number, required): `2` or `5`, the connector pin the drawer uses.
- `pulse_time` (number, required): how long to power the drawer, in milliseconds (up to
  510).

```ts
drawer()        // pin 2, 120 ms
drawer(5, 100)
```

---

## Codes

`Qr`, `Barcode` and the [advanced 2D codes](#advanced-2d-codes) take an optional `align`
(`"left"`, `"center"` or `"right"`). Without it they follow the current global alignment.

### Qr

```json
{ "Qr": { "data": "https://example.com", "size": 6, "error_correction": "M", "model": 2, "align": "center" } }
```

- `data` (string, required): cannot be empty. The longest text depends on
  `error_correction`: 7089 characters with `"L"`, 4296 with `"M"`, 2953 with `"Q"` and
  1817 with `"H"`.
- `size` (number, required): size of each square, 1–16. 5 or 6 is a good start.
- `error_correction` (string, required): `"L"`, `"M"`, `"Q"` or `"H"`. Higher levels can
  still be read when the code is damaged, but make it bigger.
- `model` (number, required): `1` or `2`. Use `2`.
- `align` (string, optional)

```ts
qr("https://example.com")
qr("https://example.com", { size: 6, error_correction: "M", align: "center" })
```

### Barcode

```json
{ "Barcode": { "data": "7501234567893", "barcode_type": "EAN13", "width": 3, "height": 80, "text_position": "below", "align": "center" } }
```

- `data` (string, required): cannot be empty.
- `barcode_type` (string, required): `"UPC-A"`, `"UPC-E"`, `"EAN13"`, `"EAN8"`,
  `"CODE39"`, `"ITF"`, `"CODABAR"`, `"CODE93"`, `"CODE128"`, `"GS1-128"`,
  `"GS1-DATABAR-OMNI"`, `"GS1-DATABAR-TRUNCATED"`, `"GS1-DATABAR-LIMITED"` or
  `"GS1-DATABAR-EXPANDED"`.
- `width` (number, required): width of the thinnest bar, 2–6.
- `height` (number, required): in dots, 1–255.
- `text_position` (string, required): where to print the data as text: `"none"`,
  `"above"`, `"below"` or `"both"`.
- `align` (string, optional)

`UPC-A`, `UPC-E`, `EAN13`, `EAN8`, `ITF` and the first three `GS1-DATABAR` types only accept
digits; other data is an error. A barcode wider than the paper is not printed by most
printers: lower `width` or use shorter data.

> The `GS1-*` types need printer support, which many entry-level printers lack.
> `GS1-128` and `GS1-DATABAR-EXPANDED` take GS1 data with application identifiers; the
> other `GS1-DATABAR` types take 13 digits.

Typed helpers group the barcode types by the characters they accept. The data must be
wrapped with the matching function, so passing it to the wrong kind of barcode is a compile
error. The wrappers do not check the characters themselves: the plugin does that when
printing.

```ts
import {
  numericBarcode, numericBarcodeData, code39Barcode, code39BarcodeData,
  codabarBarcode, codabarBarcodeData, asciiBarcode, gs1Barcode, gs1BarcodeData,
} from "tauri-plugin-thermal-printer";

numericBarcode(numericBarcodeData("0012345678905"), "EAN13", { height: 80 }) // digits; leading zeros are kept
code39Barcode(code39BarcodeData("ABC-123"))      // digits, A-Z and - . $ / + %
codabarBarcode(codabarBarcodeData("A1234B"))     // digits, - $ : / . + and A-D
asciiBarcode("Any ASCII", "CODE128")             // CODE93 and CODE128
gs1Barcode(gs1BarcodeData("(01)00012345678905"), "GS1-128")

// numericBarcode("123", "EAN13")  ❌ compile error: wrap it in numericBarcodeData()
```

The older `barcode(data, barcode_type, options)` still works but is deprecated: it accepts
any string.

### DataMatrix

```json
{ "DataMatrix": { "data": "A-1001", "size": 6 } }
```

- `data` (string, required)
- `size` (number, required): size of each square, 1–16.

```ts
dataMatrix("A-1001", 6)
```

### Pdf417

```json
{ "Pdf417": { "data": "A-1001|TOTAL=9.50", "columns": 0, "rows": 0, "width": 2, "height": 3, "error_correction": 2 } }
```

- `data` (string, required)
- `columns` (number, required): data columns, 1–30, or `0` for automatic.
- `rows` (number, required): 3–90, or `0` for automatic.
- `width` (number, required): module width, 2–8.
- `height` (number, required): module height, 2–8.
- `error_correction` (number, required): level 0–8.

```ts
pdf417("A-1001|TOTAL=9.50", { width: 2, height: 3, error_correction: 2 })
```

### Advanced 2D codes

`Aztec`, `Gs1Databar2d`, `MaxiCode` and `Composite` need printer firmware support, which
only some models have (for example the Epson TM-T88VI and newer). Most entry-level printers
skip them. `data` cannot be empty in any of them.

| Section | Example | Options |
| --- | --- | --- |
| `Aztec` | `{ "Aztec": { "data": "...", "mode": 0, "layers": 0, "size": 3, "error_correction": 23 } }` | `mode`: `0` full range, `1` compact. `layers`: 1–32, or `0` for automatic. `size`: 2–16. `error_correction`: 5–95 (% of the code) |
| `Gs1Databar2d` | `{ "Gs1Databar2d": { "data": "1234567890123", "databar_type": "STACKED-OMNI", "width": 2 } }` | `databar_type`: `"STACKED"`, `"STACKED-OMNI"` or `"EXPANDED-STACKED"`. `width`: 2–8 |
| `MaxiCode` | `{ "MaxiCode": { "data": "...", "mode": 4 } }` | `mode`: 2–6 (4 is the general one). Its size is fixed |
| `Composite` | `{ "Composite": { "data": "...", "symbol_type": 48, "width": 2 } }` | `symbol_type`: depends on the printer; check its ESC/POS manual. `width`: 2–8 |

```ts
aztec("data", { size: 3, error_correction: 23 })
gs1Databar2d("1234567890123", "STACKED-OMNI", { width: 2 })
maxicode("data", { mode: 4 })
composite("data", { symbol_type: 48, width: 2 })
```

---

## Images

### Image

Prints a picture. It is resized to fit, turned to black and white and sent with the ticket.

```json
{ "Image": { "data": "iVBORw0KGgo...", "max_width": 288, "align": "center", "dithering": true, "size": "normal" } }
```

- `data` (string, required): the image in base64 (PNG, JPEG…), with or without a
  `data:image/...;base64,` prefix. At most 16384 pixels per side and 256 MB once decoded.
- `max_width` (number, required): width in dots. `0`, or more than the paper's width,
  uses the paper's width.
- `align` (string, required): `"left"`, `"center"` or `"right"`.
- `dithering` (boolean, required): `true` simulates grays with dot patterns, best for
  photos and shading; `false` gives clean edges, best for text and line art.
- `size` (string, required): `"normal"`, `"double_width"`, `"double_height"` or
  `"quadruple"`.

```ts
image(base64Png, { max_width: 288, align: "center" })
```

### Logo

Prints a logo stored in the printer's memory, which is faster than sending an image on every
ticket.

```json
{ "Logo": { "key_code": 1, "mode": "normal" } }
```

- `key_code` (number, optional): the logo's slot, 1–255. Default `1`.
- `mode` (string, optional): `"normal"`, `"double_width"`, `"double_height"` or
  `"quadruple"`. Default `"normal"`.
- `set_logo` (image, optional): **stores** this image as logo `1` instead of printing.
  It takes the same fields as [Image](#image), all required. `key_code` and `mode` are
  then ignored.

```json
{ "Logo": { "set_logo": { "data": "iVBORw0KGgo...", "max_width": 0, "align": "left", "dithering": true, "size": "normal" } } }
```

> ⚠️ **Store the logo once, not on every ticket.** Storing writes to the printer's flash
> memory, which wears out after a limited number of writes; Epson, for example, advises
> against more than 10 a day. Store it when you set up the printer, and from then on print
> it with `logo()`. To print a different picture on each ticket, use [Image](#image).

The printer must have memory for logos (`FS q` / `FS p`); many generic ones do, some do not.
The image is resized to the paper's width and turned to black and white before it is
stored.

```ts
logo()                    // print logo 1
logo(1, "double_width")
setLogo(base64Png)        // store it, once
```
