import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Test-only: the pointer is near the canvas's right edge.
struct PointerInRightEdge: Condition {
    func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { (f.lastPointer?.x ?? 0) > 180 }
}

/// Test-only: ears laid well back.
struct EarsBackPose: PoseStrategy {
    func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.earL = -0.6
        return (b, paws)
    }
}

/// Test-only: how far the head dips in a mode.
struct HeadDip: CatKit.Trait, Equatable {
    var amount: CGFloat
    static let standard = HeadDip(amount: 0)
}

/// Test-only: lowers the head by the mode's `HeadDip`.
struct HeadDipLayer: AnimationLayer {
    private var dip: CGFloat = 0

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        dip = mode[HeadDip.self].amount
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        frame.pose.headOffset.dy += dip
    }
}

/// Test-only new sense: the frontmost app changed.
struct AppSwitched: Stimulus { var category: Int }

struct FrontApp: Fact {
    var category = 0
    static let initial = FrontApp()
}

struct FrontAppProjection: Projection {
    mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if let s = stimulus as? AppSwitched { facts[FrontApp.self].category = s.category }
    }
}

struct InCodeEditor: Condition {
    func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f[FrontApp.self].category == 1 }
}

struct GlanceOnSwitch: ReactionRule {
    static let glance = Gesture(name: "glance", clip: ClipID("glance"))
    var gestures: [Gesture] { [Self.glance] }
    func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        stimulus is AppSwitched ? Self.glance : nil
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

    /// A new kind of motion and its own trait: one layer and one trait, no other code changed.
    @Test func aNewLayerAndTraitPlugIn() {
        let watching = Mode("watchingCorner")
        let tree = ModeTree.standard
            .adding(ModeSpec(id: watching, parent: .awake, traits: [HeadDip(amount: 2)]))
            .inserting(Transition(to: watching, when: PointerInRightEdge()), at: 8)
        let without = BehaviorCatalog.standard.with(modes: tree)
        let with = without.adding(layer: LayerSpec(name: "headDip") { _, _ in HeadDipLayer() }, before: "paws")
        let a = TestCat(catalog: with), b = TestCat(catalog: without)
        a.pointer(CGPoint(x: 190, y: 50), at: 1)
        b.pointer(CGPoint(x: 190, y: 50), at: 1)
        a.run(until: 0.5); b.run(until: 0.5)
        #expect(abs(a.pose.headOffset.dy - b.pose.headOffset.dy) < 1e-9)           // idle: the trait is 0
        a.run(until: 2); b.run(until: 2)
        #expect(a.mode == watching)
        #expect(abs((a.pose.headOffset.dy - b.pose.headOffset.dy) - 2) < 1e-9)     // watchingCorner: dips by 2
    }

    /// A new sense: a stimulus, its fact, a condition, a reaction and a mode, each added with one definition.
    @Test func aNewSensePlugsIn() {
        let codeFocus = Mode("codeFocus")
        let tree = ModeTree.standard
            .adding(ModeSpec(id: codeFocus, parent: .awake, traits: []))
            .inserting(Transition(to: codeFocus, when: InCodeEditor()), at: 8)
        let glanceClip = ClipSpec(ClipID("glance")) { _ in
            Clip(id: ClipID("glance"), duration: 0.5, keys: [ClipKey(0), ClipKey(0.25, [.earL: -0.3]), ClipKey(0.5)], loops: false)
        }
        let base = BehaviorCatalog.standard
        // A reaction's clip must exist when the catalog is built, so the clip joins through the full init.
        let catalog = BehaviorCatalog(modes: tree, activities: base.activities, clips: Array(base.clips.values) + [glanceClip],
                                      layers: base.layers, projections: base.projections, reactions: base.reactions)
            .adding(projection: FrontAppProjection())
            .adding(reaction: GlanceOnSwitch())
        let cat = TestCat(catalog: catalog)
        cat.run(until: 1)
        #expect(cat.mode == .idle)
        cat.send(AppSwitched(category: 1), at: 1)
        cat.run(until: 1.1)
        #expect(cat.gestures.contains(GlanceOnSwitch.glance))
        #expect(cat.mode == codeFocus)
        cat.send(AppSwitched(category: 0), at: 2)
        cat.run(until: 2.1)
        #expect(cat.mode == .idle)
    }
}
