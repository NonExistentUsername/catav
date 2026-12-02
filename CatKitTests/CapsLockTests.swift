import CoreGraphics
import Foundation
import QuartzCore
import Testing
@testable import CatKit

/// The cat knows when Caps Lock is on, and its keyboard shows it.
@Suite struct CapsLockTests {
    private func brain() -> CatBrain { CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 1, start: 0) }

    @Test func capsLockStateFollowsTheKeys() {
        let b = brain()
        b.receive(KeyInput(kind: .flagsChanged(isDown: true), code: .capsLock, modifiers: [.capsLock]), at: 1)
        #expect(b.facts.capsLock)
        b.receive(KeyInput(kind: .down, code: .a, modifiers: []), at: 2)
        #expect(!b.facts.capsLock)
    }

    @Test func modifiersReportedCarryCapsLock() {
        let b = brain()
        b.receive(ModifiersReported(modifiers: [.capsLock]), at: 1)
        #expect(b.facts.capsLock)
        b.receive(ModifiersReported(modifiers: []), at: 2)
        #expect(!b.facts.capsLock)
    }

    @Test func theSystemFlagMapsToCapsLock() {
        #expect(EventTapLogic.modifiers(.maskAlphaShift).contains(.capsLock))
    }

    @Test func capsLockLightShowsWhileOn() {
        let cat = TestCat()
        cat.send(ModifiersReported(modifiers: [.capsLock]), at: 1)
        cat.send(ModifiersReported(modifiers: []), at: 3)
        let frames = cat.run(until: 4)
        func lit(_ f: TestCat.Frame) -> Bool { f.output.props.contains { $0.id == .capsLockLight } }
        #expect(frames.filter { $0.t < 0.95 }.allSatisfy { !lit($0) })
        #expect(frames.filter { $0.t > 1.05 && $0.t < 2.95 }.allSatisfy(lit))
        #expect(frames.filter { $0.t > 3.05 }.allSatisfy { !lit($0) })
    }

    @MainActor @Test func theLightSitsOnTheCapsLockKey() {
        for layout in [PhysicalLayout.ansi, .iso, .jis] {
            let scene = PropScene(layout: .standard, geometry: .make(layout))
            let drawing = CapsLockLight().makeDrawing(scene)
            drawing.apply(PropPose(id: .capsLockLight, fill: 1, shown: 1, drop: 0))
            let key = scene.keyRect(.capsLock)!
            let dot = (drawing.parts[0].layer as! CAShapeLayer).path!.boundingBox
            #expect(key.contains(CGPoint(x: dot.midX, y: dot.midY)), "\(layout)")
        }
    }
}
