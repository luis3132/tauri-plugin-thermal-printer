import Foundation
import Network

/// Sends a raw ESC/POS payload to a network printer, or reads its status, over a RAW/JetDirect TCP socket
/// (typically port 9100). The `identifier` must be `"<host>:<port>"`, as produced by
/// `NetworkDiscovery`.
///
/// Use one instance per job and retain it until `completion` is called (see `InFlight`).
final class NetworkPrinter {

  /// Serial: the connection's callbacks and the watchdog run here, one at a time.
  private let queue = DispatchQueue(label: "com.luis3132.thermal_printer.network.print")
  private lazy var watchdog = Watchdog(queue: queue)
  private let connectTimeout: TimeInterval
  private let stallTimeout: TimeInterval

  private var connection: NWConnection?
  private var chunks: ArraySlice<Data> = []
  private var statusReader: StatusReader?
  private var completion: ((Error?) -> Void)?

  /// - Parameters:
  ///   - connectTimeout: limit to connect to the printer.
  ///   - stallTimeout: limit for the printer to accept each piece of the job.
  init(connectTimeout: TimeInterval = 10, stallTimeout: TimeInterval = 20) {
    self.connectTimeout = connectTimeout
    self.stallTimeout = stallTimeout
  }

  func printRawData(identifier: String, data: Data, completion: @escaping (Error?) -> Void) {
    connect(
      identifier,
      onReady: { printer in
        printer.chunks = PayloadChunks.split(data, size: PayloadChunks.networkSize)[...]
        printer.sendNext()
      },
      completion: completion)
  }

  /// Answers to the status requests (see `StatusReader`).
  func readStatus(identifier: String, completion: @escaping (Result<[Int], Error>) -> Void) {
    var replies: [Int] = []
    connect(
      identifier,
      onReady: { printer in
        printer.startReadingStatus { replies = $0 }
      },
      completion: { error in
        if let error = error {
          completion(.failure(error))
        } else {
          completion(.success(replies))
        }
      })
  }

  /// Runs `onReady` on `queue` once connected. `completion` is called by `finish`.
  private func connect(
    _ identifier: String,
    onReady: @escaping (NetworkPrinter) -> Void,
    completion: @escaping (Error?) -> Void
  ) {
    let hostPart: String
    let portNumber: UInt16
    switch PrinterIdentifier.networkEndpoint(identifier) {
    case .success(let endpoint):
      hostPart = endpoint.host
      portNumber = endpoint.port
    case .failure(.missingSeparator):
      completion(Self.error("Invalid network identifier: \(identifier)"))
      return
    case .failure(.invalidPort):
      completion(Self.error("Invalid network port: \(identifier)"))
      return
    }
    guard let port = NWEndpoint.Port(rawValue: portNumber) else {
      completion(Self.error("Invalid network port: \(identifier)"))
      return
    }

    queue.async {
      self.completion = completion

      let connection = NWConnection(host: NWEndpoint.Host(hostPart), port: port, using: .tcp)
      self.connection = connection
      connection.stateUpdateHandler = { [weak self] state in
        switch state {
        case .ready:
          if let self = self { onReady(self) }
        case .failed(let error):
          self?.finish(error)
        default:
          break
        }
      }

      self.watchdog.restart(after: self.connectTimeout) { [weak self] in
        self?.finish(Self.error("Network connection timeout"))
      }
      connection.start(queue: self.queue)
    }
  }

  private func sendNext() {
    guard completion != nil else { return }
    guard let chunk = chunks.popFirst() else {
      finish(nil)
      return
    }

    watchdog.restart(after: stallTimeout) { [weak self] in
      self?.finish(Self.error("The network printer stopped accepting data"))
    }
    connection?.send(content: chunk, completion: .contentProcessed { [weak self] error in
      if let error = error {
        self?.finish(error)
      } else {
        self?.sendNext()
      }
    })
  }

  private func startReadingStatus(onReplies: @escaping ([Int]) -> Void) {
    guard completion != nil else { return }
    // From here on, the reader has its own timeouts.
    watchdog.cancel()
    let reader = StatusReader(
      queue: queue,
      send: { [weak self] request in
        self?.connection?.send(content: request, completion: .contentProcessed { error in
          if let error = error { self?.finish(error) }
        })
      },
      completion: { [weak self] replies in
        onReplies(replies)
        self?.finish(nil)
      })
    statusReader = reader
    receiveStatus()
    reader.start()
  }

  private func receiveStatus() {
    connection?.receive(minimumIncompleteLength: 1, maximumLength: 64) {
      [weak self] data, _, isComplete, error in
      guard let self = self, self.completion != nil else { return }
      if let data = data { self.statusReader?.received(data) }
      if let error = error {
        self.finish(error)
      } else if isComplete {
        self.finish(
          Self.error("The printer closed the connection instead of reporting its status"))
      } else {
        self.receiveStatus()
      }
    }
  }

  private func finish(_ error: Error?) {
    guard let completion = completion else { return }
    self.completion = nil
    watchdog.cancel()
    connection?.cancel()
    completion(error)
  }

  private static func error(_ message: String) -> NSError {
    NSError(domain: "NetworkPrinter", code: -1, userInfo: [NSLocalizedDescriptionKey: message])
  }
}
