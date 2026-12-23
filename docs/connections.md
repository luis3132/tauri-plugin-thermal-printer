# Platforms and connections

| Connection | Linux | macOS | Windows | Android | iOS |
| --- | --- | --- | --- | --- | --- |
| USB | ✅ through CUPS | ✅ through CUPS | ✅ through Windows | ✅ | ❌ |
| Network | ✅ | ✅ | ✅ | ✅ | ✅ |
| Bluetooth Classic | ❌ | ❌ | ❌ | ✅ | ❌ |
| Bluetooth Low Energy (BLE) | ❌ | ❌ | ❌ | ❌ | ✅ |

iOS does not let apps use Bluetooth Classic (it requires Apple's MFi certification) or USB
printers, so only the network and BLE are possible there.

The `printer` field of a print job decides where the ticket goes, so pass exactly the value
described below for each case.

## Network printers, on every platform

Set `printer` to `"host:port"`, usually port **9100** (RAW / JetDirect):

```ts
await print_thermal_printer({ ...job, printer: "192.168.1.100:9100" });
```

The plugin opens a connection to the printer and sends the ticket directly, without the
system's print service. The host can be:

- an IPv4 address: `"192.168.1.100:9100"`
- a host name: `"printer.local:9100"`
- an IPv6 address in brackets: `"[fe80::1]:9100"`

A printer that stops accepting data in the middle of a job fails after 20 seconds instead of
leaving the call waiting forever. On desktop and Android, one that does not answer at all
fails after 5 seconds.

On Android and iOS, `list_thermal_printers` finds network printers on the local network by
itself (mDNS / Bonjour). **On desktop they are not listed**: your app has to know the address,
for example by letting the user type it.

## Desktop: printers installed in the system

On Linux and macOS the plugin prints through CUPS (`lp`), and on Windows through the print
spooler. In both cases the ticket is sent raw, without the system's drivers changing it.
Install the printer in the system first, then:

- `list_thermal_printers` lists it.
- Print with its **`name`**, not its `identifier`.

A network printer can also be installed in the system and used by name like any other.

## Android

| Connection | What to pass as `printer` | How it is found |
| --- | --- | --- |
| Bluetooth | The MAC address, `"AA:BB:CC:DD:EE:FF"`. The paired name also works | Printers paired in the Android Bluetooth settings |
| USB | `"VID:<vendorId>/PID:<productId>"`, in decimal | Printers connected by USB OTG |
| Network | `"host:port"` | Discovered on the local network (NSD / mDNS) |

Use the `identifier` returned by `list_thermal_printers`.

- **Bluetooth:** pair the printer in the Android settings first. The plugin asks for the
  Bluetooth permission when it needs it (Android 12 and later).
- **USB:** the first time, Android asks the user to allow access to the printer. This
  dialog cannot be skipped.
- Use one identifier per printer: the name and the MAC address of the same printer count as
  two printers, so their jobs are not queued together.

## iOS

| Connection | What to pass as `printer` | How it is found |
| --- | --- | --- |
| Network | `"host:port"` | Discovered on the local network (Bonjour) |
| BLE | `"BLE:<uuid>"`. iOS shows a UUID, never the MAC address | Scanned with CoreBluetooth |

BLE only works with printers that have Bluetooth Low Energy. The app must declare why it
uses Bluetooth and the local network in its `Info.plist`: see
[Getting started](getting-started.md#ios).

## Printer status by connection

[`get_thermal_printer_status`](api.md#get_thermal_printer_status) needs the printer to answer
back, so it works over the network everywhere, and over Bluetooth, USB and BLE when the
printer supports it. It does not work with printers installed in CUPS or Windows.
