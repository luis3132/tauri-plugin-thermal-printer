# Text encoding

Thermal printers do not understand Unicode. They print each byte with a character table
called a **code page**, and each printer model numbers its tables differently. The `options`
of a print job say which table to select and how to turn your text into bytes for it:

```ts
import { ENCODE } from "tauri-plugin-thermal-printer";

const options = {
  code_page: 16,                // ESC t 16: the table to select, from the printer's manual
  encode: ENCODE.WINDOWS_1252,  // how to convert the text for that table
  use_gbk: false,
};
```

| Field | Required | Description |
| --- | --- | --- |
| `code_page` | ✅ | The number sent with `ESC t` to select the printer's table. Look it up in your printer's manual: the same table can have different numbers on different models |
| `encode` | ❌ | How text is converted to bytes. Default `ENCODE.ACCENT_REMOVER` |
| `use_gbk` | ❌ | For characters `encode` cannot convert, try GBK (Chinese) before sending them as they are. Default `false` |

It applies to all text: `Title`, `Subtitle`, `Text` and `Table`.

## If you are not sure: remove the accents

The default, `ENCODE.ACCENT_REMOVER`, replaces accented and special letters with plain ones
that every printer has: `á → a`, `ñ → n`, `ß → ss`, `€ → EUR`. Combined with `code_page: 0`,
which is plain ASCII on nearly every printer, it prints readable text anywhere, only without
accents.

```ts
options: { code_page: 0 } // ACCENT_REMOVER is the default
```

## Printing accents and other alphabets

Choose the `encode` that matches the table you select with `code_page`. The values come from
the [`encoding_rs`](https://docs.rs/encoding_rs/latest/encoding_rs/#statics) library, with the
same uppercase names. Some common ones:

| Text | `encode` | Usual table on Epson printers |
| --- | --- | --- |
| Western European (Spanish, French, German…) | `ENCODE.WINDOWS_1252` | `code_page: 16` (WPC1252) |
| Cyrillic | `ENCODE.WINDOWS_1251` or `ENCODE.IBM866` | `46` (WPC1251) or `17` (PC866) |
| Simplified Chinese | `ENCODE.GBK` | Chinese printers usually use GBK by default |
| Japanese | `ENCODE.SHIFT_JIS` | Japanese models |

The table numbers are only a guide: **check your printer's manual**, or print a
[test page](api.md#test_thermal_printer) with different values until the accents come out
right.

## What happens with characters that cannot be converted

If `encode` cannot represent a character:

1. With `use_gbk: true`, it is converted to GBK if possible.
2. Otherwise its UTF-8 bytes are sent as they are, and the printer usually prints one or more
   wrong symbols for it.

No error is raised, so check a printed ticket after changing the encoding.
