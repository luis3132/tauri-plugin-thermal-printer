import Foundation

/// Reads the real-time status (`DLE EOT 1` to `4`) over any connection. The answers are
/// interpreted in Rust (see `src/status.rs`).
///
/// Not thread-safe: use it only from the `queue` it was created with.
final class StatusReader {

  /// Takes the place of an answer that did not arrive.
  static let noReply = -1
  private static let requests = 4

  private let watchdog: Watchdog
  private let replyTimeout: TimeInterval
  private let send: (Data) -> Void
  private var completion: (([Int]) -> Void)?
  private var replies: [Int] = []

  /// - Parameters:
  ///   - send: writes a request to the printer.
  ///   - completion: receives one value per request, `noReply` if it was not answered.
  init(
    queue: DispatchQueue,
    replyTimeout: TimeInterval = 1.5,
    send: @escaping (Data) -> Void,
    completion: @escaping ([Int]) -> Void
  ) {
    self.watchdog = Watchdog(queue: queue)
    self.replyTimeout = replyTimeout
    self.send = send
    self.completion = completion
  }

  func start() {
    requestNext()
  }

  /// Data from the printer. The answers do not say which request they belong to, so they
  /// go one at a time.
  func received(_ data: Data) {
    if let reply = data.first(where: Self.isReply) {
      add(Int(reply))
    }
  }

  private func add(_ reply: Int) {
    guard completion != nil else { return }
    replies.append(reply)
    requestNext()
  }

  private func requestNext() {
    guard let completion = completion else { return }
    guard replies.count < Self.requests else {
      self.completion = nil
      watchdog.cancel()
      completion(replies)
      return
    }
    watchdog.restart(after: replyTimeout) { [weak self] in
      self?.add(Self.noReply)
    }
    send(Data([0x10, 0x04, UInt8(replies.count + 1)]))
  }

  /// Every answer has these bits fixed, which tells it from other data.
  private static func isReply(_ byte: UInt8) -> Bool {
    byte & 0b1001_0011 == 0b0001_0010
  }
}
