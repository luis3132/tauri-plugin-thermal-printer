import Foundation
import CoreBluetooth

/// Sends a raw ESC/POS payload to a BLE printer, or reads its status, via CoreBluetooth.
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

  // Only when reading the status.
  private var onReplies: (([Int]) -> Void)?
  private var statusReader: StatusReader?
  private var pendingServices = 0
  private var pendingSubscriptions = 0
  private var subscribed = false

  private var payload = Data()
  private var chunks: ArraySlice<Data> = []
  private var firstChunkSent = false
  private var everythingSent = false
  private var completion: ((Error?) -> Void)?
  private var finished = false

  func printRawData(identifier: String, data: Data, completion: @escaping (Error?) -> Void) {
    connect(identifier, completion: completion) { printer in
      printer.payload = data
    }
  }

  /// Answers to the status requests (see `StatusReader`).
  func readStatus(identifier: String, completion: @escaping (Result<[Int], Error>) -> Void) {
    var replies: [Int] = []
    connect(
      identifier,
      completion: { error in
        if let error = error {
          completion(.failure(error))
        } else {
          completion(.success(replies))
        }
      }
    ) { printer in
      printer.onReplies = { replies = $0 }
    }
  }

  /// `prepare` runs on `queue` before connecting. `completion` is called by `finish`.
  private func connect(
    _ identifier: String,
    completion: @escaping (Error?) -> Void,
    prepare: @escaping (BLEPrinter) -> Void
  ) {
    guard let uuid = PrinterIdentifier.bleUUID(identifier) else {
      completion(Self.error("Invalid BLE identifier: \(identifier)"))
      return
    }

    queue.async {
      self.targetUUID = uuid
      prepare(self)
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
    let services = peripheral.services ?? []
    pendingServices = services.count
    for service in services {
      peripheral.discoverCharacteristics(nil, for: service)
    }
  }

  func peripheral(
    _ peripheral: CBPeripheral,
    didDiscoverCharacteristicsFor service: CBService,
    error: Error?
  ) {
    pendingServices -= 1
    if onReplies != nil {
      // Any service may be the one that answers, so wait for all of them.
      if pendingServices == 0 { subscribe(peripheral) }
      return
    }

    if writeCharacteristic != nil { return }
    if let error = error { finish(error); return }

    selectWriteCharacteristic(of: service)
    if let characteristic = writeCharacteristic {
      startWriting(peripheral, characteristic)
    }
  }

  private func selectWriteCharacteristic(of service: CBService) {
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
  }

  func peripheral(
    _ peripheral: CBPeripheral,
    didWriteValueFor characteristic: CBCharacteristic,
    error: Error?
  ) {
    if let error = error { finish(error); return }
    if statusReader != nil { return }
    writeNext(peripheral, characteristic)
  }

  // MARK: - Status

  /// Listens to a service that can both receive the requests and send the answers.
  private func subscribe(_ peripheral: CBPeripheral) {
    for service in peripheral.services ?? [] {
      let answers = (service.characteristics ?? []).filter {
        $0.properties.contains(.notify) || $0.properties.contains(.indicate)
      }
      selectWriteCharacteristic(of: service)
      if writeCharacteristic != nil && !answers.isEmpty {
        pendingSubscriptions = answers.count
        for characteristic in answers {
          peripheral.setNotifyValue(true, for: characteristic)
        }
        return
      }
      writeCharacteristic = nil
    }
    finish(Self.error("This BLE printer cannot report its status"))
  }

  func peripheral(
    _ peripheral: CBPeripheral,
    didUpdateNotificationStateFor characteristic: CBCharacteristic,
    error: Error?
  ) {
    if finished || statusReader != nil { return }
    pendingSubscriptions -= 1
    if error == nil { subscribed = true }
    if pendingSubscriptions > 0 { return }

    guard subscribed, let write = writeCharacteristic else {
      finish(error ?? Self.error("This BLE printer cannot report its status"))
      return
    }

    // From here on, the reader has its own timeouts.
    watchdog.cancel()
    let reader = StatusReader(
      queue: queue,
      send: { [weak self] request in
        guard let self = self else { return }
        peripheral.writeValue(request, for: write, type: self.writeType)
      },
      completion: { [weak self] replies in
        self?.onReplies?(replies)
        self?.finish(nil)
      })
    statusReader = reader
    reader.start()
  }

  func peripheral(
    _ peripheral: CBPeripheral,
    didUpdateValueFor characteristic: CBCharacteristic,
    error: Error?
  ) {
    if let value = characteristic.value { statusReader?.received(value) }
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
