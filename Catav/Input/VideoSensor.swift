import AppKit
import IOKit.pwr_mgt
import MacShell

/// Notices a video playing: reads which processes ask macOS to keep the display awake right now
/// and reduces that to yes or no (`VideoDetection`). App identifiers are looked at only to leave out
/// calls, presentations and keep-awake tools; nothing is kept or sent anywhere.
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
            NSRunningApplication(processIdentifier: $0)?.bundleIdentifier ?? Self.executableName($0)
        }
    }

    /// A command-line process's name (`caffeinate`), looked up locally to tell it apart from video.
    private static func executableName(_ pid: Int32) -> String? {
        var buffer = [CChar](repeating: 0, count: 256)
        guard proc_name(pid, &buffer, UInt32(buffer.count)) > 0 else { return nil }
        return String(cString: buffer)
    }
}
