import Foundation

/// A timeout that can be restarted, so a long job only fails when it stops making
/// progress. Not thread-safe: use it only from the `queue` it was created with.
final class Watchdog {

  private let queue: DispatchQueue
  private var pending: DispatchWorkItem?

  init(queue: DispatchQueue) {
    self.queue = queue
  }

  /// Replaces the current timeout, if any.
  func restart(after seconds: TimeInterval, onTimeout: @escaping () -> Void) {
    pending?.cancel()
    let item = DispatchWorkItem(block: onTimeout)
    pending = item
    queue.asyncAfter(deadline: .now() + seconds, execute: item)
  }

  func cancel() {
    pending?.cancel()
    pending = nil
  }
}
