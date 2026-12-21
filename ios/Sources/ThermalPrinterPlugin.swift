import SwiftRs
import Tauri
import UIKit
import WebKit

class PrintRawArgs: Decodable {
  let identifier: String
  /// Final ESC/POS payload, Base64-encoded by the Rust side (see `src/mobile.rs`).
  let data: String
}

class ReadStatusArgs: Decodable {
  let identifier: String
}

/// iOS transport layer for the thermal-printer plugin.
///
/// The ESC/POS bytes are generated in Rust (shared with every platform); this plugin only
/// routes the final payload to the printer. iOS only allows two viable transports for
/// generic ESC/POS printers:
///   - **Network / WiFi**: RAW/JetDirect TCP socket (port 9100). Discovery via Bonjour.
///   - **BLE**: CoreBluetooth for BLE-capable printers.
/// Bluetooth Classic (SPP) and USB are not available to third-party iOS apps.
class ThermalPrinterPlugin: Plugin {

  // Each call gets its own discovery/printer object, retained here until it finishes.
  private let inFlight = InFlight()

  // ─────────────────────────────────────────────────────────────
  // list_thermal_printers — Network (Bonjour) + BLE (CoreBluetooth)
  // ─────────────────────────────────────────────────────────────

  @objc public func list_thermal_printers(_ invoke: Invoke) throws {
    let lock = NSLock()
    var results: [[String: Any]] = []
    let group = DispatchGroup()

    group.enter()
    inFlight.run(NetworkDiscovery(), start: { $0.discover(completion: $1) }) {
      (printers: [[String: Any]]) in
      lock.lock(); results.append(contentsOf: printers); lock.unlock()
      group.leave()
    }

    group.enter()
    inFlight.run(BLEDiscovery(), start: { $0.discover(completion: $1) }) {
      (printers: [[String: Any]]) in
      lock.lock(); results.append(contentsOf: printers); lock.unlock()
      group.leave()
    }

    group.notify(queue: .main) {
      invoke.resolve(["printers": results])
    }
  }

  // ─────────────────────────────────────────────────────────────
  // print_raw_data — routes by identifier format
  // ─────────────────────────────────────────────────────────────

  @objc public func print_raw_data(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(PrintRawArgs.self)

    guard let data = Data(base64Encoded: args.data) else {
      invoke.reject("Invalid print data encoding")
      return
    }

    let identifier = args.identifier

    let completion: (Error?) -> Void = { error in
      if let error = error {
        invoke.reject("Print error: \(error.localizedDescription)")
      } else {
        invoke.resolve()
      }
    }

    switch PrinterIdentifier.route(identifier) {
    case .ble:
      inFlight.run(
        BLEPrinter(),
        start: { $0.printRawData(identifier: identifier, data: data, completion: $1) },
        completion: completion)
    case .network:
      inFlight.run(
        NetworkPrinter(),
        start: { $0.printRawData(identifier: identifier, data: data, completion: $1) },
        completion: completion)
    case nil:
      invoke.reject("Unrecognized printer identifier: \(identifier)")
    }
  }

  // ─────────────────────────────────────────────────────────────
  // read_status — answers to DLE EOT 1-4, interpreted in Rust
  // ─────────────────────────────────────────────────────────────

  @objc public func read_status(_ invoke: Invoke) throws {
    let identifier = try invoke.parseArgs(ReadStatusArgs.self).identifier

    let completion: (Result<[Int], Error>) -> Void = { result in
      switch result {
      case .success(let replies):
        invoke.resolve(["replies": replies])
      case .failure(let error):
        invoke.reject("Status error: \(error.localizedDescription)")
      }
    }

    switch PrinterIdentifier.route(identifier) {
    case .ble:
      inFlight.run(
        BLEPrinter(),
        start: { $0.readStatus(identifier: identifier, completion: $1) },
        completion: completion)
    case .network:
      inFlight.run(
        NetworkPrinter(),
        start: { $0.readStatus(identifier: identifier, completion: $1) },
        completion: completion)
    case nil:
      invoke.reject("Unrecognized printer identifier: \(identifier)")
    }
  }
}

@_cdecl("init_plugin_thermal_printer")
func initPlugin() -> Plugin {
  return ThermalPrinterPlugin()
}
