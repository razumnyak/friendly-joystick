import CoreHID
import Foundation
import Dispatch

// The Rust worker owns this C ABI. Calls are serialized on its input thread.
private let neutral = Data([0,0,0,0,0,0,0,0,0,0,0,0,8])
private enum BridgeError: Error { case unavailable(Int), unsupportedReport, invalidSize, timeout }
private actor Reports: HIDVirtualDeviceDelegate {
    private var latest = neutral
    nonisolated let feedback = FeedbackStore()
    func update(_ value: Data) { latest = value }
    func hidVirtualDevice(_ device: HIDVirtualDevice, receivedSetReportRequestOfType type: HIDReportType, id: HIDReportID?, data: Data) async throws {
        guard type == .output, id == nil else { throw BridgeError.unsupportedReport }
        guard feedback.update(data) else { throw BridgeError.invalidSize }
    }
    func hidVirtualDevice(_ device: HIDVirtualDevice, receivedGetReportRequestOfType type: HIDReportType, id: HIDReportID?, maxSize: Int) async throws -> Data {
        guard type == .input, id == nil, maxSize >= latest.count else { throw BridgeError.unsupportedReport }
        return latest
    }
}
private struct Pad: Sendable {
    let device: HIDVirtualDevice
    let reports: Reports
    func send(_ data: Data) async throws {
        try await device.dispatchInputReport(data: data, timestamp: .now)
        await reports.update(data)
    }
}
private final class ResultBox<T: Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var result: Result<T, Error>?
    func store(_ value: Result<T, Error>) { lock.lock(); defer { lock.unlock() }; result = value }
    func take() -> Result<T, Error>? { lock.lock(); defer { lock.unlock() }; return result }
}
// A stalled system call must not leave a virtual button held indefinitely.
// Rust treats timeout (-2) as fatal and exits the worker, releasing its devices.
private func wait<T: Sendable>(_ operation: @escaping @Sendable () async throws -> T) throws -> T {
    let box = ResultBox<T>()
    let done = DispatchSemaphore(value: 0)
    let task = Task.detached {
        do { box.store(.success(try await operation())) }
        catch { box.store(.failure(error)) }
        done.signal()
    }
    guard done.wait(timeout: .now() + .milliseconds(750)) == .success else {
        task.cancel()
        throw BridgeError.timeout
    }
    guard let result = box.take() else { throw BridgeError.timeout }
    return try result.get()
}
private var pads: [Pad] = []
private var lastError = ""
private func fail(_ error: Error) -> Int32 {
    lastError = String(describing: error)
    if let bridgeError = error as? BridgeError, case .timeout = bridgeError { return -2 }
    return -1
}
@_cdecl("pj_corehid_abi") public func abi() -> UInt32 { 3 }
@_cdecl("pj_corehid_create") public func create(_ bytes: UnsafePointer<UInt8>?, _ length: Int, _ count: UInt32) -> Int32 {
    guard (2...4).contains(count), pads.isEmpty, let bytes, length > 0, length < 1024 else { return fail(BridgeError.invalidSize) }
    var descriptor = Data(bytes: bytes, count: length)
    guard descriptor.last == 0xC0 else { return fail(BridgeError.invalidSize) }
    // Vendor-defined output, no report ID. The input report remains 13 bytes.
    descriptor.removeLast()
    descriptor.append(contentsOf: [0x06,0x00,0xFF,0x09,0x01,0x09,0x02,
        0x15,0x00,0x27,0xFF,0xFF,0x00,0x00,0x75,0x10,0x95,0x02,0x91,0x02,0xC0])
    let reportDescriptor = descriptor
    do {
        pads = try wait {
            var result: [Pad] = []
            for index in 1...Int(count) {
                try Task.checkCancellation()
                let properties = HIDVirtualDevice.Properties(descriptor: reportDescriptor, vendorID: 0,
                    productID: UInt32(index), transport: .virtual, product: "Portable Joy Virtual P\(index)",
                    manufacturer: "Portable Joy", serialNumber: "PJ-VIRTUAL-\(index)")
                guard let device = HIDVirtualDevice(properties: properties) else { throw BridgeError.unavailable(index) }
                let delegate = Reports()
                await device.activate(delegate: delegate)
                let pad = Pad(device: device, reports: delegate)
                try await pad.send(neutral)
                result.append(pad)
            }
            try Task.checkCancellation()
            return result
        }
        lastError = ""
        return 0
    } catch { return fail(error) }
}
@_cdecl("pj_corehid_send") public func send(_ index: UInt32, _ bytes: UnsafePointer<UInt8>?, _ length: Int) -> Int32 {
    guard Int(index) < pads.count, let bytes, length == neutral.count else { return fail(BridgeError.invalidSize) }
    let data = Data(bytes: bytes, count: length)
    let pad = pads[Int(index)]
    do { try wait { try await pad.send(data) }; return 0 }
    catch { return fail(error) }
}
@_cdecl("pj_corehid_close") public func close() -> Int32 {
    let owned = pads
    for pad in owned { pad.reports.feedback.clear() }
    pads = []
    do {
        try wait {
            var firstError: Error?
            for pad in owned {
                try Task.checkCancellation()
                do { try await pad.send(neutral) }
                catch { if firstError == nil { firstError = error } }
            }
            if let firstError { throw firstError }
        }
        return 0
    } catch { return fail(error) }
}
@_cdecl("pj_corehid_error") public func errorText(_ buffer: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int {
    guard let buffer, capacity > 0 else { return 0 }
    let bytes = Array(lastError.utf8.prefix(capacity))
    for (i, byte) in bytes.enumerated() { buffer[i] = byte }
    return bytes.count
}

@_cdecl("pj_corehid_feedback") public func feedback(_ index: UInt32) -> UInt32 {
    guard Int(index) < pads.count else { return 0 }
    return pads[Int(index)].reports.feedback.read()
}
@_cdecl("pj_corehid_clear_feedback") public func clearFeedback() {
    for pad in pads { pad.reports.feedback.clear() }
}
