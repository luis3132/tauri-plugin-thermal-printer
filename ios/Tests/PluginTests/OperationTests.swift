import Network
import XCTest

@testable import tauri_plugin_thermal_printer

/// Like the real operations, it only calls back if something keeps it alive.
private final class FakeOperation {
  func start(after seconds: TimeInterval, completion: @escaping (String) -> Void) {
    DispatchQueue.global().asyncAfter(deadline: .now() + seconds) { [weak self] in
      if self != nil { completion("done") }
    }
  }
}

final class InFlightTests: XCTestCase {

  func testConcurrentOperationsAllComplete() {
    let inFlight = InFlight()
    let done = expectation(description: "every operation completes")
    done.expectedFulfillmentCount = 3

    for delay in [0.2, 0.1, 0.0] {
      inFlight.run(FakeOperation(), start: { $0.start(after: delay, completion: $1) }) {
        (output: String) in
        XCTAssertEqual(output, "done")
        done.fulfill()
      }
    }

    wait(for: [done], timeout: 5)
    XCTAssertEqual(inFlight.count, 0)
  }

  func testReleasesTheOperationWhenItCompletes() {
    let inFlight = InFlight()
    weak var released: FakeOperation?
    let done = expectation(description: "completes")
    autoreleasepool {
      let operation = FakeOperation()
      released = operation
      inFlight.run(operation, start: { $0.start(after: 0.1, completion: $1) }) { (_: String) in
        done.fulfill()
      }
    }
    XCTAssertNotNil(released)

    wait(for: [done], timeout: 5)
    let gone = expectation(
      for: NSPredicate { _, _ in released == nil }, evaluatedWith: NSObject())
    wait(for: [gone], timeout: 5)
  }
}

final class WatchdogTests: XCTestCase {

  func testRestartingPostponesTheTimeout() {
    let queue = DispatchQueue(label: "watchdog.tests")
    let watchdog = Watchdog(queue: queue)
    let replaced = expectation(description: "a replaced timeout does not fire")
    replaced.isInverted = true
    let fired = expectation(description: "the last timeout fires")
    queue.sync {
      watchdog.restart(after: 0.2) { replaced.fulfill() }
      watchdog.restart(after: 0.5) { fired.fulfill() }
    }
    wait(for: [fired], timeout: 5)
    wait(for: [replaced], timeout: 0.1)
  }

  func testCancelStopsTheTimeout() {
    let queue = DispatchQueue(label: "watchdog.tests")
    let watchdog = Watchdog(queue: queue)
    let fired = expectation(description: "does not fire")
    fired.isInverted = true
    queue.sync {
      watchdog.restart(after: 0.1) { fired.fulfill() }
      watchdog.cancel()
    }
    wait(for: [fired], timeout: 0.5)
  }
}

/// A printer on localhost: accepts connections and collects what each one sends.
private final class FakeNetworkPrinter {
  enum Behavior {
    case reads(after: TimeInterval)
    case neverReads
    /// Answers each `DLE EOT n` with what the closure gives for `n`.
    case reportsStatus((UInt8) -> Data)
  }

  private let queue = DispatchQueue(label: "fake.printer")
  private let listener: NWListener
  private var connections: [NWConnection] = []
  private(set) var port: UInt16 = 0

  init(_ behavior: Behavior, onJob: @escaping (Data) -> Void = { _ in }) throws {
    listener = try NWListener(using: .tcp, on: .any)
    let ready = DispatchSemaphore(value: 0)
    listener.stateUpdateHandler = { state in
      if case .ready = state { ready.signal() }
    }
    listener.newConnectionHandler = { [weak self] connection in
      guard let self = self else { return }
      self.connections.append(connection)
      connection.start(queue: self.queue)
      switch behavior {
      case .reads(let delay):
        self.queue.asyncAfter(deadline: .now() + delay) {
          self.receive(connection, Data(), onJob)
        }
      case .neverReads:
        break
      case .reportsStatus(let answer):
        self.answerStatus(connection, answer)
      }
    }
    listener.start(queue: queue)
    guard ready.wait(timeout: .now() + 5) == .success, let port = listener.port else {
      throw NSError(domain: "FakeNetworkPrinter", code: -1, userInfo: nil)
    }
    self.port = port.rawValue
  }

  private func receive(_ connection: NWConnection, _ received: Data, _ onJob: @escaping (Data) -> Void) {
    connection.receive(minimumIncompleteLength: 1, maximumLength: 1 << 20) { data, _, isComplete, error in
      let soFar = received + (data ?? Data())
      if isComplete || error != nil {
        onJob(soFar)
      } else {
        self.receive(connection, soFar, onJob)
      }
    }
  }

  private func answerStatus(_ connection: NWConnection, _ answer: @escaping (UInt8) -> Data) {
    connection.receive(minimumIncompleteLength: 3, maximumLength: 3) { request, _, _, _ in
      guard let request = request, request.count == 3 else { return }
      XCTAssertEqual(Array(request.prefix(2)), [0x10, 0x04])
      connection.send(content: answer(Array(request)[2]), completion: .contentProcessed { _ in })
      self.answerStatus(connection, answer)
    }
  }

  func stop() {
    queue.sync {
      listener.cancel()
      connections.forEach { $0.cancel() }
    }
  }
}

final class NetworkPrinterTests: XCTestCase {

  func testTwoPrintsAtOnceBothArriveComplete() throws {
    let jobs = [Data(repeating: 1, count: 300_000), Data(repeating: 2, count: 200_000)]
    let received = expectation(description: "both jobs arrive complete")
    received.expectedFulfillmentCount = 2
    let printer = try FakeNetworkPrinter(.reads(after: 0)) { job in
      XCTAssertTrue(jobs.contains(job), "incomplete job: \(job.count) bytes")
      received.fulfill()
    }
    defer { printer.stop() }

    let inFlight = InFlight()
    let printed = expectation(description: "both prints resolve")
    printed.expectedFulfillmentCount = 2
    for job in jobs {
      inFlight.run(
        NetworkPrinter(),
        start: { $0.printRawData(identifier: "127.0.0.1:\(printer.port)", data: job, completion: $1) }
      ) { (error: Error?) in
        XCTAssertNil(error)
        printed.fulfill()
      }
    }
    wait(for: [printed, received], timeout: 20)
  }

  func testAJobLongerThanTheConnectionTimeoutIsNotCut() throws {
    let job = Data(repeating: 7, count: 20_000_000)
    let received = expectation(description: "the job arrives complete")
    let printer = try FakeNetworkPrinter(.reads(after: 1.5)) { data in
      XCTAssertEqual(data.count, job.count)
      received.fulfill()
    }
    defer { printer.stop() }

    let printed = expectation(description: "the print resolves")
    let network = NetworkPrinter(connectTimeout: 1, stallTimeout: 10)
    network.printRawData(identifier: "127.0.0.1:\(printer.port)", data: job) { error in
      XCTAssertNil(error)
      printed.fulfill()
    }
    wait(for: [printed, received], timeout: 60)
  }

  func testAPrinterThatStopsReadingFailsInsteadOfHanging() throws {
    let printer = try FakeNetworkPrinter(.neverReads)
    defer { printer.stop() }

    let failed = expectation(description: "the print fails")
    let network = NetworkPrinter(connectTimeout: 5, stallTimeout: 1)
    network.printRawData(
      identifier: "127.0.0.1:\(printer.port)", data: Data(count: 50_000_000)
    ) { error in
      XCTAssertEqual(error?.localizedDescription, "The network printer stopped accepting data")
      failed.fulfill()
    }
    wait(for: [failed], timeout: 30)
  }
}

final class StatusTests: XCTestCase {

  /// Reads the status of a printer that answers with what `answers` has for each request.
  private func read(_ answers: [UInt8: [UInt8]]) -> [Int] {
    let queue = DispatchQueue(label: "status.tests")
    let done = expectation(description: "completes")
    var result: [Int] = []
    var reader: StatusReader?
    reader = StatusReader(
      queue: queue,
      replyTimeout: 0.1,
      send: { request in
        let answer = Data(answers[Array(request)[2]] ?? [])
        queue.async { reader?.received(answer) }
      },
      completion: { replies in
        result = replies
        done.fulfill()
      })
    queue.async { reader?.start() }
    wait(for: [done], timeout: 5)
    return queue.sync { result }
  }

  func testReturnsTheAnswersInOrder() {
    XCTAssertEqual(read([1: [0x16], 2: [0x12], 3: [0x12], 4: [0x72]]), [0x16, 0x12, 0x12, 0x72])
  }

  func testUnansweredRequestsDoNotStopTheRest() {
    XCTAssertEqual(read([1: [0x12], 4: [0x1E]]), [0x12, -1, -1, 0x1E])
  }

  func testIgnoresOtherDataFromThePrinter() {
    let noisy: [UInt8] = [0x11, 0x14, 0x00, 0x12]
    XCTAssertEqual(read([1: noisy, 2: noisy, 3: noisy, 4: noisy]), [0x12, 0x12, 0x12, 0x12])
  }

  func testReadsTheStatusOfANetworkPrinter() throws {
    let answers: [UInt8] = [0x1A, 0x16, 0x12, 0x72]
    let printer = try FakeNetworkPrinter(
      .reportsStatus { request in Data([answers[Int(request) - 1]]) })
    defer { printer.stop() }

    let done = expectation(description: "completes")
    let network = NetworkPrinter()
    network.readStatus(identifier: "127.0.0.1:\(printer.port)") { result in
      XCTAssertEqual(try? result.get(), [0x1A, 0x16, 0x12, 0x72])
      done.fulfill()
    }
    wait(for: [done], timeout: 20)
  }
}
