import Foundation
import Dispatch

@main struct FeedbackStoreTests {
    static func main() {
        let first = FeedbackStore(), second = FeedbackStore()
        precondition(first.read(now: 100) == 0)
        precondition(first.update(Data([0x34,0x12,0x78,0x56]), now: 100))
        precondition(first.read(now: 101) == 0x56781234)
        precondition(second.read(now: 101) == 0)
        precondition(!first.update(Data([0xFF]), now: 200))
        precondition(first.read(now: 200) == 0x56781234)
        precondition(first.read(now: 99) == 0)
        precondition(first.read(now: 100 + FeedbackStore.lifetime - 1) == 0x56781234)
        precondition(first.read(now: 100 + FeedbackStore.lifetime) == 0)
        precondition(first.update(Data([255,255,255,255]), now: 500))
        precondition(first.read(now: 501) == UInt32.max)
        first.clear()
        precondition(first.read(now: 502) == 0)
        precondition(first.update(Data([1,0,0,0]), now: 600))
        precondition(first.update(Data([0,0,0,0]), now: 601))
        precondition(first.read(now: 602) == 0)
        DispatchQueue.concurrentPerform(iterations: 2000) { i in
            if i % 2 == 0 { _ = first.update(Data([255,255,255,255])) }
            else { first.clear() }
            let value = first.read()
            precondition(value == 0 || value == UInt32.max)
        }
        print("FeedbackStore checks passed")
    }
}
