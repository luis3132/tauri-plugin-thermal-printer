# Example tickets

Complete print jobs for common uses. Each one is a JSON file you can send to
[`print_thermal_printer`](../api.md#print_thermal_printer) as it is: change `printer` to
yours and print.

```ts
import { print_thermal_printer, type PrintJobRequest } from "tauri-plugin-thermal-printer";
import ticket from "./kitchen-order.json";

await print_thermal_printer({ ...(ticket as PrintJobRequest), printer: "TM-T20II" });
```

The `title` and `description` fields only describe the example and are ignored when
printing.

**About the previews:** they are drawn from the exact bytes the plugin sends to the printer,
by a test that fails if they get out of date. Real printers use their own fonts and spacing,
so expect small differences. Lines below a ticket, such as *Beeps twice*, are things the
printer does that do not show on paper.

- [Supermarket receipt (80 mm)](#supermarket-receipt-80-mm)
- [Restaurant bill (80 mm)](#restaurant-bill-80-mm)
- [Kitchen order (80 mm)](#kitchen-order-80-mm)
- [Coffee shop receipt with a logo (80 mm)](#coffee-shop-receipt-with-a-logo-80-mm)
- [Queue ticket (58 mm)](#queue-ticket-58-mm)
- [Parking ticket (80 mm)](#parking-ticket-80-mm)
- [Event ticket (80 mm)](#event-ticket-80-mm)
- [Bank transfer receipt (80 mm)](#bank-transfer-receipt-80-mm)
- [Product label (58 mm)](#product-label-58-mm)
- [Text styles (80 mm)](#text-styles-80-mm)
- [QR codes and barcodes (80 mm)](#qr-codes-and-barcodes-80-mm)

## Supermarket receipt (80 mm)

A long purchase receipt: store details, an item table, totals, payment and change, and a QR code and barcode to look the ticket up.

[`supermarket-receipt.json`](supermarket-receipt.json)

<img src="previews/supermarket-receipt.svg" alt="Preview of the supermarket receipt" width="365">

## Restaurant bill (80 mm)

The bill a waiter brings to the table: order number, dishes with prices, subtotal and a suggested tip.

[`restaurant-bill.json`](restaurant-bill.json)

<img src="previews/restaurant-bill.svg" alt="Preview of the restaurant bill" width="365">

## Kitchen order (80 mm)

An order sent to the kitchen printer: bold dishes with their notes, no prices, and a beep so the cooks notice it.

[`kitchen-order.json`](kitchen-order.json)

<img src="previews/kitchen-order.svg" alt="Preview of the kitchen order" width="365">

## Coffee shop receipt with a logo (80 mm)

A small receipt that starts with the shop's logo, sent as an image on every ticket. The image is converted to black and white with dithering, so the shading still shows.

[`coffee-shop-logo.json`](coffee-shop-logo.json)

<img src="previews/coffee-shop-logo.svg" alt="Preview of the coffee shop receipt with a logo" width="365">

## Queue ticket (58 mm)

A take-a-number ticket for a bank or office: a big turn number, the waiting time and a QR code to follow the queue.

[`queue-ticket.json`](queue-ticket.json)

<img src="previews/queue-ticket.svg" alt="Preview of the queue ticket" width="250">

## Parking ticket (80 mm)

The ticket given at a car park entrance: entry time, vehicle, rates and a barcode to scan when leaving.

[`parking-ticket.json`](parking-ticket.json)

<img src="previews/parking-ticket.svg" alt="Preview of the parking ticket" width="365">

## Event ticket (80 mm)

A concert ticket with the date, the seat in a two-column table, the holder, conditions and a QR code for the entrance.

[`event-ticket.json`](event-ticket.json)

<img src="previews/event-ticket.svg" alt="Preview of the event ticket" width="365">

## Bank transfer receipt (80 mm)

Proof of a bank transfer: accounts, amount, concept and reference numbers.

[`payment-receipt.json`](payment-receipt.json)

<img src="previews/payment-receipt.svg" alt="Preview of the bank transfer receipt" width="365">

## Product label (58 mm)

A shelf or product label with the name, model, price and an EAN-13 barcode.

[`product-label.json`](product-label.json)

<img src="previews/product-label.svg" alt="Preview of the product label" width="250">

## Text styles (80 mm)

Every text style side by side: sizes, fonts, bold, underline, inverted text and alignment. Print it to see how your printer renders each one.

[`text-styles.json`](text-styles.json)

<img src="previews/text-styles.svg" alt="Preview of the text styles" width="365">

## QR codes and barcodes (80 mm)

The codes most printers support: a QR code with a link and the common 1D barcodes, each with its digits printed below.

[`codes.json`](codes.json)

<img src="previews/codes.svg" alt="Preview of the QR codes and barcodes" width="365">

## Adding an example

1. Add a JSON file here with a `title`, a `description` and a complete print job.
2. Link it from this page.
3. Create its preview with `UPDATE_PREVIEWS=1 cargo test examples`, and look at it before
   committing.
