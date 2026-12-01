import AppKit
import CatKit
import IOKit.pwr_mgt

/// Notices a video playing: reads which processes ask macOS to keep the display awake right now
/// and reduces that to yes or no (`VideoDetection`). Nothing is kept or sent anywhere.
@MainActor
final class VideoSensor {
    func poll() -> Bool {
        var raw: Unmanaged<CFDictionary>?
        guard IOPMCopyAssertionsByProcess(&raw) == kIOReturnSuccess,
              let byProcess = raw?.takeRetainedValue() as? [NSNumber: [[String: Any]]] else { return false }
        var assertions: [Int32: [String]] = [:]
        for (pid, list) in byProcess {
            assertions[pid.int32Value] = list.compactMap { $0["AssertType"] as? String }
        }
        return VideoDetection.isWatching(assertions: assertions, ownPID: ProcessInfo.processInfo.processIdentifier) {
            NSRunningApplication(processIdentifier: $0)?.bundleIdentifier
        }
    }
}
