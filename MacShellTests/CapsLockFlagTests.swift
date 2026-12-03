import CoreGraphics
import Testing
@testable import MacShell

/// The cat knows when Caps Lock is on: the event tap maps the system flag.
@Suite struct CapsLockFlagTests {
    @Test func theSystemFlagMapsToCapsLock() {
        #expect(EventTapLogic.modifiers(.maskAlphaShift).contains(.capsLock))
    }
}
