import AppKit
import Testing
@testable import CatKit

@MainActor
@Suite struct CatViewWindowTests {
    /// A view taken out of its window (a stage closed, a Settings tab switched) gets no more frames,
    /// so it must not leave a purr playing: it reports the purr stopped as it leaves.
    @Test func leavingTheWindowStopsThePurr() {
        let view = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), clock: .manual)
        var purring = false
        view.onPurrChanged = { purring = $0 }
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 200, height: 172), styleMask: [.borderless],
                              backing: .buffered, defer: true)
        window.contentView = view
        var t = 0.0, i = 0
        while t < 4 {
            view.pointer(canvas: CGPoint(x: i % 2 == 0 ? 86 : 114, y: 52))
            view.advance(by: 0.14, fps: 30)
            t += 0.14; i += 1
        }
        #expect(purring)
        window.contentView = nil
        #expect(!purring)
    }
}
