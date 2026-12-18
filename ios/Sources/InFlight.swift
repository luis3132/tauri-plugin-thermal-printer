import Foundation

/// Keeps asynchronous operations (prints, discoveries) alive until they finish.
///
/// Their callbacks hold `self` weakly, so an operation nobody retains is deallocated
/// midway and never calls back, leaving the JS promise pending forever. Each call uses
/// its own operation object, so several can run at the same time.
final class InFlight {

  private let lock = NSLock()
  private var operations: [ObjectIdentifier: AnyObject] = [:]

  var count: Int {
    lock.lock()
    defer { lock.unlock() }
    return operations.count
  }

  /// Retains `operation`, calls `start` with it and releases it when it completes.
  func run<Operation: AnyObject, Output>(
    _ operation: Operation,
    start: (Operation, @escaping (Output) -> Void) -> Void,
    completion: @escaping (Output) -> Void
  ) {
    let id = ObjectIdentifier(operation)
    lock.lock()
    operations[id] = operation
    lock.unlock()

    start(operation) { output in
      self.lock.lock()
      self.operations[id] = nil
      self.lock.unlock()
      completion(output)
    }
  }
}
