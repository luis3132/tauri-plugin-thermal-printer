import Foundation
import CoreBluetooth

/// Sends a raw ESC/POS payload to a BLE printer via CoreBluetooth.
///
/// The `identifier` must be `"BLE:<peripheral-uuid>"`, as produced by `BLEDiscovery`
/// (iOS exposes a per-device UUID, never the hardware MAC address).
///
/// Use one instance per job and retain it until `completion` is called (see `InFlight`).
///
/// > Note: the host app's `Info.plist` must declare `NSBluetoothAlwaysUsageDescription`.
final class BLEPrinter: NSObject, CBCentralManagerDelegate, CBPeripheralDelegate {

  private let queue = DispatchQueue(label: "com.luis3132.thermal_printer.ble.print")
  private lazy var watchdog = Watchdog(queue: queue)

  private var central: CBCentralManager?
  private var targetUUID: UUID?
  private var peripheral: CBPeripheral?
  private var writeCharacteristic: CBCharacteristic?
  private var writeType: CBCharacteristicWriteType = .withoutResponse

  private var payload = Data()
  private var chunks: ArraySlice<Data> = []
  private var firstChunkSent = false
  private var everythingSent = false
  private var completion: ((Error?) -> Void)?
  private var finished = false

  func printRawData(identifier: String, data: Data, completion: @escaping (Error?) -> Void) {
    guard let uuid = PrinterIdentifier.bleUUID(identifier) else {
      completion(Self.error("Invalid BLE identifier: \(identifier)"))
      return
    }

    queue.async {
      self.targetUUID = uuid
      self.payload = data
      self.completion = completion
      self.central = CBCentralManager(delegate: self, queue: self.queue)

      self.watchdog.restart(after: Self.connectTimeout) { [weak self] in
        self?.finish(Self.error("BLE connection timeout"))
      }
    }
  }

  private func finish(_ error: Error?) {
    if finished { return }
    finished = true
    watchdog.cancel()
    if let peripheral = peripheral {
      central?.cancelPeripheralConnection(peripheral)
    }
    central?.stopScan()
    completion?(error)
    completion = nil
  }

  // MARK: - CBCentralManagerDelegate

  func centralManagerDidUpdateState(_ central: CBCentralManager) {
    switch central.state {
    case .poweredOn:
      guard let uuid = targetUUID else { return }
      if let known = central.retrievePeripherals(withIdentifiers: [uuid]).first {
        peripheral = known
        known.delegate = self
        central.connect(known, options: nil)
      } else {
        central.scanForPeripherals(withServices: nil, options: nil)
      }
    case .unauthorized:
      finish(Self.error("Bluetooth permission not granted"))
    case .poweredOff:
      finish(Self.error("Bluetooth is turned off"))
    case .unsupported:
      finish(Self.error("BLE is not supported on this device"))
    default:
      break
    }
  }

  func centralManager(
    _ central: CBCentralManager,
    didDiscover peripheral: CBPeripheral,
    advertisementData: [String: Any],
    rssi RSSI: NSNumber
  ) {
    guard peripheral.identifier == targetUUID else { return }
    central.stopScan()
    self.peripheral = peripheral
    peripheral.delegate = self
    central.connect(peripheral, options: nil)
  }

  func centralManager(_ central: CBCentralManager, didConnect peripheral: CBPeripheral) {
    peripheral.discoverServices(nil)
  }

  func centralManager(
    _ central: CBCentralManager,
    didFailToConnect peripheral: CBPeripheral,
    error: Error?
  ) {
    finish(error ?? Self.error("Failed to connect to BLE printer"))
  }

  func centralManager(
    _ central: CBCentralManager,
    didDisconnectPeripheral peripheral: CBPeripheral,
    error: Error?
  ) {
    // Not a failure once the whole job is out: reporting one could make the app print it
    // again. (After `finish`, when we close the connection ourselves, this does nothing.)
    finish(everythingSent ? nil : error ?? Self.error("The BLE printer disconnected"))
  }

  // MARK: - CBPeripheralDelegate

  func peripheral(_ peripheral: CBPeripheral, didDiscoverServices error: Error?) {
    if let error = error { finish(error); return }
    for service in peripheral.services ?? [] {
      peripheral.discoverCharacteristics(nil, for: service)
    }
  }

  func peripheral(
    _ peripheral: CBPeripheral,
    didDiscoverCharacteristicsFor service: CBService,
    error: Error?
  ) {
    if writeCharacteristic != nil { return }
    if let error = error { finish(error); return }

    for characteristic in service.characteristics ?? [] {
      if characteristic.properties.contains(.writeWithoutResponse) {
        writeCharacteristic = characteristic
        writeType = .withoutResponse
        break
      } else if characteristic.properties.contains(.write) {
        writeCharacteristic = characteristic
        writeType = .withResponse
      }
    }

    if let characteristic = writeCharacteristic {
      startWriting(peripheral, characteristic)
    }
  }

  func peripheral(
    _ peripheral: CBPeripheral,
    didWriteValueFor characteristic: CBCharacteristic,
    error: Error?
  ) {
    if let error = error { finish(error); return }
    writeNext(peripheral, characteristic)
  }

  // MARK: - Writing

  private func startWriting(_ peripheral: CBPeripheral, _ characteristic: CBCharacteristic) {
    let mtu = peripheral.maximumWriteValueLength(for: writeType)
    chunks = PayloadChunks.split(payload, size: PayloadChunks.bleSize(maximumWriteLength: mtu))[...]

    restartStallTimeout()
    writeNext(peripheral, characteristic)
  }

  private func writeNext(_ peripheral: CBPeripheral, _ characteristic: CBCharacteristic) {
    if finished { return }

    // Without a response there is no ACK: iOS drops writes made while its queue is full,
    // so wait for room. The first write always goes out, since the flag may not be set
    // before it. Also checked after the last chunk, so that it leaves before we close.
    if writeType == .withoutResponse && firstChunkSent && !peripheral.canSendWriteWithoutResponse {
      scheduleNextWrite(peripheral, characteristic)
      return
    }

    // There was room, or the printer answered: the job is moving.
    restartStallTimeout()

    guard let chunk = chunks.popFirst() else {
      everythingSent = true
      // Allow the last packets to flush before tearing down the connection.
      queue.asyncAfter(deadline: .now() + 0.3) { [weak self] in self?.finish(nil) }
      return
    }

    peripheral.writeValue(chunk, for: characteristic, type: writeType)
    firstChunkSent = true

    // With a response, `didWriteValueFor` continues. Without one, keep a small gap too:
    // cheap printers lose data when it arrives at full speed.
    if writeType == .withoutResponse {
      scheduleNextWrite(peripheral, characteristic)
    }
  }

  private func scheduleNextWrite(_ peripheral: CBPeripheral, _ characteristic: CBCharacteristic) {
    queue.asyncAfter(deadline: .now() + Self.writeInterval) { [weak self] in
      self?.writeNext(peripheral, characteristic)
    }
  }

  private func restartStallTimeout() {
    watchdog.restart(after: Self.stallTimeout) { [weak self] in
      self?.finish(Self.error("The BLE printer stopped accepting data"))
    }
  }

  /// Limit to find the printer, connect and discover its characteristics.
  private static let connectTimeout: TimeInterval = 20.0
  /// Limit without any progress while writing, whatever the size of the job.
  private static let stallTimeout: TimeInterval = 20.0
  private static let writeInterval: TimeInterval = 0.02

  private static func error(_ message: String) -> NSError {
    NSError(domain: "BLEPrinter", code: -1, userInfo: [NSLocalizedDescriptionKey: message])
  }
}
