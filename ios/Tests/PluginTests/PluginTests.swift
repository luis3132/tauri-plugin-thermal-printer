import XCTest

@testable import tauri_plugin_thermal_printer

final class PrinterIdentifierTests: XCTestCase {

  // MARK: route

  func testRoutesBLEIdentifiers() {
    XCTAssertEqual(
      PrinterIdentifier.route("BLE:5E3A1B2C-0000-4000-8000-00805F9B34FB"), .ble)
  }

  func testRoutesHostAndPortToNetwork() {
    XCTAssertEqual(PrinterIdentifier.route("192.168.1.50:9100"), .network)
    XCTAssertEqual(PrinterIdentifier.route("printer.local:9100"), .network)
  }

  func testRejectsIdentifiersWithoutATransport() {
    XCTAssertNil(PrinterIdentifier.route("PT-210"))
    XCTAssertNil(PrinterIdentifier.route(""))
  }

  // MARK: bleUUID

  func testParsesBLEPeripheralUUID() {
    let uuid = "5E3A1B2C-0000-4000-8000-00805F9B34FB"
    XCTAssertEqual(PrinterIdentifier.bleUUID("BLE:\(uuid)"), UUID(uuidString: uuid))
  }

  func testRejectsInvalidBLEIdentifiers() {
    XCTAssertNil(PrinterIdentifier.bleUUID("BLE:not-a-uuid"))
    XCTAssertNil(PrinterIdentifier.bleUUID("BLE:"))
    XCTAssertNil(PrinterIdentifier.bleUUID("5E3A1B2C-0000-4000-8000-00805F9B34FB"))
  }

  // MARK: networkEndpoint

  func testParsesNetworkHostAndPort() throws {
    let endpoint = try PrinterIdentifier.networkEndpoint("192.168.1.50:9100").get()
    XCTAssertEqual(endpoint.host, "192.168.1.50")
    XCTAssertEqual(endpoint.port, 9100)
  }

  func testSplitsOnTheLastColon() throws {
    let endpoint = try PrinterIdentifier.networkEndpoint("fe80::1:9100").get()
    XCTAssertEqual(endpoint.host, "fe80::1")
    XCTAssertEqual(endpoint.port, 9100)
  }

  func testRemovesTheBracketsOfIPv6Addresses() throws {
    let endpoint = try PrinterIdentifier.networkEndpoint("[fe80::1%en0]:9100").get()
    XCTAssertEqual(endpoint.host, "fe80::1%en0")
    XCTAssertEqual(endpoint.port, 9100)
  }

  func testRejectsMissingSeparator() {
    XCTAssertEqual(networkError("192.168.1.50"), .missingSeparator)
  }

  func testRejectsInvalidPorts() {
    XCTAssertEqual(networkError("192.168.1.50:"), .invalidPort)
    XCTAssertEqual(networkError("192.168.1.50:port"), .invalidPort)
    XCTAssertEqual(networkError("192.168.1.50:65536"), .invalidPort)
  }

  private func networkError(_ identifier: String) -> PrinterIdentifier.NetworkError? {
    if case .failure(let error) = PrinterIdentifier.networkEndpoint(identifier) {
      return error
    }
    return nil
  }
}

final class PayloadChunksTests: XCTestCase {

  func testChunkSizeIsClampedBetween20And180() {
    XCTAssertEqual(PayloadChunks.bleSize(maximumWriteLength: 0), 20)
    XCTAssertEqual(PayloadChunks.bleSize(maximumWriteLength: 20), 20)
    XCTAssertEqual(PayloadChunks.bleSize(maximumWriteLength: 100), 100)
    XCTAssertEqual(PayloadChunks.bleSize(maximumWriteLength: 512), 180)
  }

  func testSplitsIntoChunksKeepingEveryByteInOrder() {
    let data = Data((0..<250).map { UInt8($0 % 256) })
    let chunks = PayloadChunks.split(data, size: 100)
    XCTAssertEqual(chunks.map(\.count), [100, 100, 50])
    XCTAssertEqual(chunks.reduce(Data(), +), data)
  }

  func testExactMultipleHasNoEmptyTrailingChunk() {
    let chunks = PayloadChunks.split(Data(count: 40), size: 20)
    XCTAssertEqual(chunks.map(\.count), [20, 20])
  }

  func testEmptyPayloadHasNoChunks() {
    XCTAssertTrue(PayloadChunks.split(Data(), size: 20).isEmpty)
  }

  func testWorksOnDataSlicesThatDoNotStartAtZero() {
    let slice = Data([9, 9, 1, 2, 3, 4, 5]).dropFirst(2)
    let chunks = PayloadChunks.split(slice, size: 2)
    XCTAssertEqual(chunks, [Data([1, 2]), Data([3, 4]), Data([5])])
  }
}
