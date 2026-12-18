import Foundation

/// Pure parsing of the printer identifiers produced by `NetworkDiscovery` and
/// `BLEDiscovery`, kept free of CoreBluetooth/Network so it can be unit-tested.
///
/// Formats: `"BLE:<peripheral-uuid>"` (BLE) and `"<host>:<port>"` (network).
enum PrinterIdentifier {

  /// Transport an identifier is routed to.
  enum Transport: Equatable {
    case ble
    case network
  }

  enum NetworkError: Error, Equatable {
    /// No `:` separating host and port.
    case missingSeparator
    /// The part after the last `:` is not a port number (0–65535).
    case invalidPort
  }

  /// `nil` when the identifier matches no transport.
  static func route(_ identifier: String) -> Transport? {
    if identifier.hasPrefix("BLE:") { return .ble }
    if identifier.contains(":") { return .network }
    return nil
  }

  /// `"BLE:<uuid>"` → the peripheral UUID, or `nil` if it is not a valid UUID.
  static func bleUUID(_ identifier: String) -> UUID? {
    guard identifier.hasPrefix("BLE:") else { return nil }
    return UUID(uuidString: String(identifier.dropFirst("BLE:".count)))
  }

  /// `"192.168.1.50:9100"` → `("192.168.1.50", 9100)`. Splits on the last `:`.
  /// IPv6 addresses go in brackets, as in `"[fe80::1]:9100"`, but also work without them.
  static func networkEndpoint(_ identifier: String) -> Result<(host: String, port: UInt16), NetworkError> {
    guard let separator = identifier.lastIndex(of: ":") else {
      return .failure(.missingSeparator)
    }
    var host = String(identifier[identifier.startIndex..<separator])
    if host.hasPrefix("[") && host.hasSuffix("]") {
      host = String(host.dropFirst().dropLast())
    }
    guard let port = UInt16(identifier[identifier.index(after: separator)...]) else {
      return .failure(.invalidPort)
    }
    return .success((host: host, port: port))
  }
}

/// How a payload is split into writes.
enum PayloadChunks {

  /// Piece size for network printers: small enough to notice a stalled printer.
  static let networkSize = 16 * 1024

  /// Piece size for BLE: the characteristic's maximum write length, clamped to 20–180 bytes: 20 is the
  /// BLE 4.0 minimum, and many cheap printers drop data above ~180.
  static func bleSize(maximumWriteLength: Int) -> Int {
    max(20, min(maximumWriteLength, 180))
  }

  /// Splits `data` into consecutive pieces of at most `size` bytes.
  static func split(_ data: Data, size: Int) -> [Data] {
    precondition(size > 0, "chunk size must be positive")
    var chunks: [Data] = []
    var offset = 0
    while offset < data.count {
      let end = min(offset + size, data.count)
      // Index from startIndex: a Data slice does not start at 0.
      chunks.append(data.subdata(in: (data.startIndex + offset)..<(data.startIndex + end)))
      offset = end
    }
    return chunks
  }
}
