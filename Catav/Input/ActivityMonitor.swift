import AppKit
import Carbon
import CoreGraphics

/// "Is anyone here?" — time since any input, time since any key press, and Secure Input state.
/// None of this needs a permission.
@MainActor
final class ActivityMonitor {
    private(set) var secondsSinceAnyInput: TimeInterval = 0
    private(set) var secondsSinceKeyboard: TimeInterval = .infinity
    private(set) var secureInputOn = false
    private(set) var secureInputAppName: String?

    func poll() {
        let anyInput = CGEventType(rawValue: ~0) ?? .null
        secondsSinceAnyInput = CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: anyInput)
        secondsSinceKeyboard = CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: .keyDown)
        secureInputOn = IsSecureEventInputEnabled()
        secureInputAppName = secureInputOn ? Self.secureInputOwner() : nil
    }

    private static func secureInputOwner() -> String? {
        guard let dict = CGSessionCopyCurrentDictionary() as? [String: Any],
              let pid = dict["kCGSSessionSecureInputPID"] as? Int32 ?? (dict["kCGSSessionSecureInputPID"] as? NSNumber)?.int32Value,
              pid > 0 else { return nil }
        return NSRunningApplication(processIdentifier: pid)?.localizedName
    }
}
