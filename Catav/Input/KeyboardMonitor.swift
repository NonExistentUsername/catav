import AppKit
import CoreGraphics
import MacShell

/// Listen-only Quartz event tap for key down/up and modifier changes.
/// Events are handed to `onEvent` and never stored.
@MainActor
final class KeyboardMonitor {
    var onEvent: ((KeyEvent) -> Void)?
    private var tap: CFMachPort?
    private var source: CFRunLoopSource?

    var isRunning: Bool { tap.map { CGEvent.tapIsEnabled(tap: $0) } ?? false }

    /// Returns false if macOS refuses the tap (no Input Monitoring permission yet).
    @discardableResult
    func start() -> Bool {
        if tap != nil { return true }
        let mask: CGEventMask = (1 << CGEventType.keyDown.rawValue) | (1 << CGEventType.keyUp.rawValue)
            | (1 << CGEventType.flagsChanged.rawValue)
        let refcon = Unmanaged.passUnretained(self).toOpaque()
        guard let port = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap, options: .listenOnly,
                                           eventsOfInterest: mask, callback: keyboardTapCallback, userInfo: refcon) else {
            return false
        }
        let src = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, port, 0)
        CFRunLoopAddSource(CFRunLoopGetMain(), src, .commonModes)
        CGEvent.tapEnable(tap: port, enable: true)
        tap = port
        source = src
        return true
    }

    func stop() {
        if let src = source { CFRunLoopRemoveSource(CFRunLoopGetMain(), src, .commonModes) }
        if let port = tap { CGEvent.tapEnable(tap: port, enable: false); CFMachPortInvalidate(port) }
        tap = nil
        source = nil
    }

    fileprivate func handle(_ decision: EventTapLogic.Decision) {
        switch decision {
        case .reenable:
            if let port = tap { CGEvent.tapEnable(tap: port, enable: true) }
        case .event(let e):
            onEvent?(e)
        case .ignore:
            break
        }
    }
}

private func keyboardTapCallback(proxy: CGEventTapProxy, type: CGEventType, event: CGEvent,
                                 refcon: UnsafeMutableRawPointer?) -> Unmanaged<CGEvent>? {
    if let refcon {
        let monitor = Unmanaged<KeyboardMonitor>.fromOpaque(refcon).takeUnretainedValue()
        let decision = EventTapLogic.decide(type: type, event: event)
        // The tap's run loop source lives on the main run loop.
        MainActor.assumeIsolated { monitor.handle(decision) }
    }
    return Unmanaged.passUnretained(event)
}
