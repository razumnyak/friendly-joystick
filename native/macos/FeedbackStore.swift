import Foundation
import Dispatch

// Two unsigned little-endian 16-bit motor amplitudes, without a report ID.
// Clients must refresh nonzero feedback. Only the latest request is retained.
final class FeedbackStore: @unchecked Sendable {
    static let lifetime: UInt64 = 1_000_000_000
    private let lock = NSLock()
    private var packed: UInt32 = 0
    private var received: UInt64 = 0

    func update(_ data: Data, now: UInt64 = DispatchTime.now().uptimeNanoseconds) -> Bool {
        guard data.count == 4 else { return false }
        let bytes = Array(data)
        let value = UInt32(bytes[0]) | (UInt32(bytes[1]) << 8) |
                    (UInt32(bytes[2]) << 16) | (UInt32(bytes[3]) << 24)
        lock.lock(); defer { lock.unlock() }
        packed = value
        received = now
        return true
    }

    func read(now: UInt64 = DispatchTime.now().uptimeNanoseconds) -> UInt32 {
        lock.lock(); defer { lock.unlock() }
        guard now >= received, now - received < Self.lifetime else { return 0 }
        return packed
    }

    func clear() {
        lock.lock(); defer { lock.unlock() }
        packed = 0
        received = 0
    }
}
