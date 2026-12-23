# Tauri Plugin thermal-printer

[![crates.io](https://img.shields.io/crates/v/tauri-plugin-thermal-printer.svg)](https://crates.io/crates/tauri-plugin-thermal-printer)
[![npm](https://img.shields.io/npm/v/tauri-plugin-thermal-printer.svg)](https://www.npmjs.com/package/tauri-plugin-thermal-printer)
[![CI](https://github.com/luis3132/tauri-plugin-thermal-printer/actions/workflows/ci.yml/badge.svg)](https://github.com/luis3132/tauri-plugin-thermal-printer/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/LICENSE)

Print receipts, kitchen orders, labels and tickets on thermal printers from a
[Tauri 2](https://tauri.app) app, on desktop and mobile. You describe the ticket in JSON, or
with TypeScript helpers, and the plugin turns it into ESC/POS commands for the printer.

<p align="center">
  <img src="https://raw.githubusercontent.com/luis3132/tauri-plugin-thermal-printer/main/docs/examples/previews/coffee-shop-logo.svg" alt="Coffee shop receipt with a logo" width="270">
  <img src="https://raw.githubusercontent.com/luis3132/tauri-plugin-thermal-printer/main/docs/examples/previews/kitchen-order.svg" alt="Kitchen order" width="270">
  <img src="https://raw.githubusercontent.com/luis3132/tauri-plugin-thermal-printer/main/docs/examples/previews/codes.svg" alt="QR codes and barcodes" width="270">
</p>

- **Text** in several sizes and styles, **tables** whose columns stay aligned, separators.
- **QR codes, barcodes** and other 2D codes, **images** and logos.
- **Cut** the paper, **beep** and open the **cash drawer**.
- **Printer status:** paper out, cover open, errors.
- **Encodings** for accents and other alphabets.

| Platform | Supported |
| -------- | --------- |
| Linux    | ✅        |
| macOS    | ✅        |
| Windows  | ✅        |
| Android  | ✅        |
| iOS      | ? (Network + BLE) |

## Install

```sh
cargo add tauri-plugin-thermal-printer      # in src-tauri
npm install tauri-plugin-thermal-printer    # or pnpm, yarn, bun
```

Register the plugin in `src-tauri/src/lib.rs`:

```rust
tauri::Builder::default()
    .plugin(tauri_plugin_thermal_printer::init())
```

And allow its commands in `src-tauri/capabilities/default.json`:

```json
{ "permissions": ["core:default", "thermal-printer:default"] }
```

iOS apps also need some `Info.plist` keys: see
[Getting started](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/getting-started.md#ios).

## Print a ticket

```ts
import {
  list_thermal_printers, print_thermal_printer,
  title, text, line, qr, cut,
} from "tauri-plugin-thermal-printer";

const [printer] = await list_thermal_printers();

await print_thermal_printer({
  printer: printer.name,     // on Android and iOS: printer.identifier
  paper_size: "Mm80",
  options: { code_page: 0 },
  sections: [
    title("MY STORE"),
    text("Order #1001", { align: "center" }),
    line(),
    text("Total: $5.50", { bold: true, align: "right" }),
    qr("https://example.com/order/1001", { align: "center" }),
    cut(),
  ],
});
```

A network printer does not need to be installed: use its address, `"192.168.1.100:9100"`,
as `printer` on any platform.

## Documentation

| | |
| --- | --- |
| [Getting started](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/getting-started.md) | Installation, permissions, iOS and Android setup |
| [Platforms and connections](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/connections.md) | USB, network, Bluetooth and BLE, and what to pass as `printer` |
| [API reference](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/api.md) | The four functions, paper sizes and errors |
| [Section reference](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/sections.md) | Everything a ticket can contain |
| [Text encoding](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/text-encoding.md) | Code pages and accents |
| [TypeScript helpers](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/typescript.md) | Builders and constants |
| [How it works](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/how-it-works.md) | Architecture |

## Examples

[Example tickets](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/docs/examples/README.md)
for a supermarket, a restaurant, a kitchen, a queue, a car park, an event and more. Each one
is a JSON print job you can send as it is, with a preview.

The repository also has an example app in
[`examples/tauri-app`](https://github.com/luis3132/tauri-plugin-thermal-printer/tree/main/examples/tauri-app).

## Contributing

See [CONTRIBUTING.md](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/CONTRIBUTING.md)
and the [changelog](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/CHANGELOG.md).

## License

[MIT](https://github.com/luis3132/tauri-plugin-thermal-printer/blob/main/LICENSE)
