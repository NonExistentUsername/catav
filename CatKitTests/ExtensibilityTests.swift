import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Test-only: the pointer is near the canvas's right edge.
struct PointerInRightEdge: TransitionGuard {
    func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool { (f.lastPointer?.x ?? 0) > 180 }
}

/// Test-only: ears laid well back.
struct EarsBackPose: PoseStrategy {
    func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.earL = -0.6
        return (b, paws)
    }
}

/// Behavior in the domain's own words, and proof that new behaviors plug in with one definition each.
@Suite struct ExtensibilityTests {
    @Test func typingThenSilenceReturnsToIdle() {
        let cat = TestCat()
        cat.type("hi", from: 0.5, every: 0.12)
        cat.run(until: 1)
        #expect(cat.mode == .typing)
        cat.run(until: 3)
        #expect(cat.mode == .idle)
        #expect(cat.gestures.isEmpty)
    }

    @Test func returnGetsAPawTap() {
        let cat = TestCat()
        cat.press(.return, at: 1)
        cat.run(until: 1.1)
        #expect(cat.gestures == [.enterTap])
    }

    /// A new mode: one spec and one transition, no other code changed.
    @Test func aNewModePlugsIn() {
        let watching = Mode("watchingCorner")
        let custom = ModeTree.standard
            .adding(ModeSpec(id: watching, parent: .awake, traits: [UsesPose(EarsBackPose()), FrameRatePreference.active, StatusText("Watching")]))
            .inserting(Transition(to: watching, when: PointerInRightEdge()), at: 8)   // just before → idle
        let cat = TestCat(catalog: .standard.with(modes: custom))
        cat.run(until: 0)
        #expect(cat.mode == .idle)
        cat.pointer(CGPoint(x: 190, y: 50), at: 1)
        cat.run(until: 2)
        #expect(cat.mode == watching)
        #expect(abs(cat.pose.earL - -0.6) < 0.05)
        #expect(custom.resolved(cat.mode)[StatusText.self].text == "Watching")
        #expect(custom.resolved(cat.mode)[FrameRatePreference.self] == .active)
        #expect(custom.resolved(cat.mode)[UsesGaze.self].strategy is LookNowhere)          // inherited from the root
        #expect(ModeTree.standard.transitions.count == 9)                // the standard tree is untouched
    }

    /// A new activity: one value and its clip, no other code changed.
    @Test func aNewActivityPlugsIn() throws {
        let chirp = Activity(name: "chirp", duration: 1, weight: 1000, sleepyWeight: 1000, clip: ClipID("chirp"))
        let chirpClip = ClipSpec(ClipID("chirp")) { _ in
            Clip(id: ClipID("chirp"), duration: 1, keys: [ClipKey(0), ClipKey(0.5, [.earL: -0.5]), ClipKey(1)], loops: false)
        }
        let cat = TestCat(catalog: .standard.adding(chirp, clip: chirpClip))
        let frames = cat.run(until: 40)
        let i = try #require(frames.firstIndex { $0.output.startedActivity == chirp })
        #expect(frames[i + 15].pose.earL < -0.4)   // 0.5 s into the clip
        #expect(BehaviorCatalog.standard.activities.count == 9)          // the standard catalog is untouched
    }
}
