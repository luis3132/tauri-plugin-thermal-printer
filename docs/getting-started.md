# Getting started

Requirements: Tauri 2.9.5 or newer and Rust 1.88 or newer.

## 1. Install

In your app's Tauri folder (`src-tauri`), add the Rust crate:

```sh
cargo add tauri-plugin-thermal-printer
```

In your app, add the JS package with your package manager:

```sh
npm install tauri-plugin-thermal-printer
# or: pnpm add / yarn add / bun add tauri-plugin-thermal-printer
```

Use the same version of both.

## 2. Register the plugin

In `src-tauri/src/lib.rs`:

```rust
tauri::Builder::default()
    .plugin(tauri_plugin_thermal_printer::init())
    // ...
```

## 3. Allow the commands

Add the plugin's permissions to your capability file, usually
`src-tauri/capabilities/default.json`:

```json
{
  "permissions": [
    "core:default",
    "thermal-printer:default"
  ]
}
```

`thermal-printer:default` allows all four commands. To allow only some, list them one by one:

```json
"thermal-printer:allow-list-thermal-printers",
"thermal-printer:allow-print-thermal-printer",
"thermal-printer:allow-test-thermal-printer",
"thermal-printer:allow-get-thermal-printer-status"
```

## 4. Print

```ts
import {
  list_thermal_printers,
  print_thermal_printer,
  title, text, line, table, qr, cut,
} from "tauri-plugin-thermal-printer";

const printers = await list_thermal_printers();

await print_thermal_printer({
  printer: printers[0].name, // on Android and iOS, use printers[0].identifier
  paper_size: "Mm80",
  options: { code_page: 0 },
  sections: [
    title("MY STORE"),
    text("Order #1001", { align: "center" }),
    line(),
    table(2, [
      [text("Coffee"), text("$2.50")],
      [text("Croissant"), text("$3.00")],
    ], { column_widths: [36, 12] }),
    line(),
    text("Total: $5.50", { bold: true, align: "right" }),
    qr("https://example.com/order/1001", { align: "center" }),
    cut(),
  ],
});
```

To print to a network printer that is not installed in the system, use its address instead:
`printer: "192.168.1.100:9100"`. See [Connections](connections.md) for each platform.

From here:

- [Section reference](sections.md): everything a ticket can contain.
- [Examples](examples/README.md): complete tickets with a preview.
- [Text encoding](text-encoding.md): if accents or other characters print wrong.

## iOS

The app must explain why it uses Bluetooth and the local network, or iOS blocks them. Add
these keys to your app's `Info.plist`, in the Xcode project Tauri generates under
`src-tauri/gen/apple`, with your own wording:

```xml
<key>NSBluetoothAlwaysUsageDescription</key>
<string>Connect to Bluetooth thermal printers</string>
<key>NSLocalNetworkUsageDescription</key>
<string>Find thermal printers on the network</string>
<key>NSBonjourServices</key>
<array>
  <string>_pdl-datastream._tcp</string>
  <string>_printer._tcp</string>
  <string>_ipp._tcp</string>
</array>
```

## Android

Nothing to configure. The plugin asks for the Bluetooth permission when it needs it, and
Android asks the user before the first print to a USB printer. Apps must compile against
Android SDK 34 or newer, which Tauri does by default.

## Using a local copy of the plugin

To try changes to the plugin in your app:

```sh
git clone https://github.com/luis3132/tauri-plugin-thermal-printer
cd tauri-plugin-thermal-printer
npm install && npm run build
```

Then point your app at it. In `src-tauri/Cargo.toml`:

```toml
tauri-plugin-thermal-printer = { path = "../../tauri-plugin-thermal-printer" }
```

And in your app's `package.json`:

```json
"tauri-plugin-thermal-printer": "file:../tauri-plugin-thermal-printer"
```

The repository also has an example app in `examples/tauri-app`.
