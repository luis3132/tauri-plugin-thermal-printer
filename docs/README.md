# Documentation

| Page | What it covers |
| --- | --- |
| [Getting started](getting-started.md) | Install the plugin, allow its commands and print a first ticket. Setup for iOS and Android |
| [Platforms and connections](connections.md) | USB, network, Bluetooth and BLE on each platform, and what to pass as `printer` |
| [API reference](api.md) | The four functions, the print job, paper sizes, errors and job queues |
| [Section reference](sections.md) | Everything a ticket can contain: text, tables, styles, codes, images, cuts… |
| [Text encoding](text-encoding.md) | Code pages, and what to do when accents print wrong |
| [TypeScript helpers](typescript.md) | Builder functions and constants |
| [Example tickets](examples/README.md) | Complete tickets in JSON with a preview of each |
| [How it works](how-it-works.md) | From the JSON to ESC/POS bytes to the printer, and how the previews are made |

The [changelog](../CHANGELOG.md) lists the changes in each version.

## Upgrading from 1.x

Version 2.0 removed `PrinterOptions`: the `options` of a print job is now the
[code page](text-encoding.md) directly. The `cut_paper`, `beep` and `open_cash_drawer`
shortcuts were removed too: add [`Cut`](sections.md#cut), [`Beep`](sections.md#beep) or
[`Drawer`](sections.md#drawer) sections where you want them.
