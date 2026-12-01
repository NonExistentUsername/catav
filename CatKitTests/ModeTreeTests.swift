import CoreGraphics
import Foundation
import Testing
@testable import CatKit

struct TestAlways: TransitionGuard { func holds(_ facts: inout BrainFacts, at t: TimeInterval) -> Bool { true } }
struct TestNever: TransitionGuard { func holds(_ facts: inout BrainFacts, at t: TimeInterval) -> Bool { false } }
struct SetNapThenFail: TransitionGuard {
    func holds(_ facts: inout BrainFacts, at t: TimeInterval) -> Bool { facts.napAt = 1; return false }
}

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

@Suite struct ModeTreeTests {
    static let root = ModeSpec(id: .cat, lifecycle: NoLifecycle(), activities: PausedActivities(), gaze: LookNowhere(),
                                purrs: false, showsFocus: false, pose: NeutralPose(), life: LifeProfile(),
                                animation: AnimationLifecycle(), frameRate: .calm, statusText: "root")
    static let states = [
        root,
        ModeSpec(id: .awake, parent: .cat, gaze: LookAtUser()),
        ModeSpec(id: .typing, parent: .awake, frameRate: .active),
        ModeSpec(id: .idle, parent: .awake),
    ]
    func tree(_ transitions: [Transition] = [Transition(to: .idle, when: TestAlways())]) -> ModeTree {
        ModeTree(states: Self.states, transitions: transitions)
    }
    func facts() -> BrainFacts { BrainFacts(config: BrainConfig(), start: 0) }

    @Test func resolutionInheritsFromAncestors() {
        let t = tree()
        #expect(t.resolved(.typing).frameRate == .active)
        #expect(t.resolved(.idle).frameRate == .calm)
        #expect(t.resolved(.idle).gaze is LookAtUser)
        #expect(t.resolved(.idle).path == [.idle, .awake, .cat])
        #expect(t.resolved(.idle).statusText == "root")
    }

    @Test func isInFollowsTheTree() {
        let t = tree()
        #expect(t.isIn(.typing, .awake) && t.isIn(.typing, .cat) && t.isIn(.typing, .typing))
        #expect(!t.isIn(.awake, .typing) && !t.isIn(.idle, .typing))
    }

    @Test func selectTakesFirstMatchingTransition() {
        let t = tree([Transition(from: [.typing], to: .idle, when: TestAlways()), Transition(to: .typing, when: TestAlways())])
        var f = facts()
        #expect(t.select(current: .typing, facts: &f, at: 1) == .idle)
        #expect(t.select(current: .idle, facts: &f, at: 1) == .typing)
    }

    @Test func selectSkipsTransitionsWhoseFromExcludesCurrentOrAncestors() {
        let t = tree([Transition(from: [.typing], to: .typing, when: TestAlways()),
                      Transition(from: [.awake], to: .idle, when: TestAlways())])
        var f = facts()
        #expect(t.select(current: .idle, facts: &f, at: 1) == .idle)
        let none = tree([Transition(from: [.typing], to: .typing, when: TestAlways())])
        #expect(none.select(current: .idle, facts: &f, at: 1) == .idle) // nothing applies: stay
    }

    @Test func guardsSeeAndMutateFacts() {
        let t = tree([Transition(to: .typing, when: SetNapThenFail()), Transition(to: .idle, when: TestAlways())])
        var f = facts()
        #expect(t.select(current: .typing, facts: &f, at: 1) == .idle)
        #expect(f.napAt == 1)
    }

    @Test func unknownModeResolvesToRootDefaults() {   // Review Focus 4
        let r = tree().resolved(Mode("nope"))
        #expect(r.path == [.cat] && r.statusText == "root")
    }

    @Test func problemsDetectsMalformedTrees() {        // Review Focus 5
        let ok = [Transition(to: .idle, when: TestAlways())]
        #expect(ModeTree.problems(states: Self.states, transitions: ok).isEmpty)
        #expect(!ModeTree.problems(states: Self.states + [ModeSpec(id: .idle, parent: .awake)], transitions: ok).isEmpty)
        #expect(!ModeTree.problems(states: Self.states + [ModeSpec(id: .petting, parent: .resting)], transitions: ok).isEmpty)
        #expect(!ModeTree.problems(states: Self.states, transitions: [Transition(to: .awake, when: TestAlways())]).isEmpty)
        #expect(!ModeTree.problems(states: Self.states + [ModeSpec(id: Mode("second root"))], transitions: ok).isEmpty)
        var noPose = Self.root
        noPose.pose = nil
        #expect(!ModeTree.problems(states: [noPose] + Self.states.dropFirst(), transitions: ok).isEmpty)
        #expect(!ModeTree.problems(states: Self.states, transitions: [Transition(from: [Mode("ghost")], to: .idle, when: TestAlways())]).isEmpty)
    }

    @Test func addingAndInsertingExtendTheTree() {
        let base = tree()
        let extended = base.adding(ModeSpec(id: Mode("corner"), parent: .awake, statusText: "corner"))
            .inserting(Transition(to: Mode("corner"), when: TestAlways()), at: 0)
        var f = facts()
        #expect(extended.select(current: .idle, facts: &f, at: 1) == Mode("corner"))
        #expect(extended.resolved(Mode("corner")).statusText == "corner")
        #expect(base.select(current: .idle, facts: &f, at: 1) == .idle)
        #expect(base.resolved(Mode("corner")).path == [.cat])
    }

    /// The extensibility proof: a new state, defined here, plugs into the brain, animator and menu
    /// lookups with one spec and one transition — no other code changes.
    @Test func aNewStatePlugsInWithoutTouchingOtherCode() {
        let watching = Mode("watchingCorner")
        let custom = ModeTree.standard
            .adding(ModeSpec(id: watching, parent: .awake, pose: EarsBackPose(), frameRate: .active, statusText: "Watching"))
            .inserting(Transition(to: watching, when: PointerInRightEdge()), at: 8)   // just before → idle
        let brain = CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 42, start: 0, catalog: BehaviorCatalog.standard.with(modes: custom))
        var animator = CatAnimator(geometry: .make(.ansi), catalog: BehaviorCatalog.standard.with(modes: custom))
        var out = brain.tick(at: 0)
        var pose = animator.step(out, dt: 1.0 / 30, now: 0)
        #expect(out.mode == .idle)
        for k in 1...60 {
            let t = Double(k) / 30
            if k == 30 { brain.pointer(canvasPoint: CGPoint(x: 190, y: 50), overCat: false, at: t) }
            out = brain.tick(at: t)
            pose = animator.step(out, dt: 1.0 / 30, now: t)
        }
        #expect(out.mode == watching)
        #expect(abs(pose.earL - -0.6) < 0.05)
        #expect(custom.resolved(out.mode).statusText == "Watching")
        #expect(custom.resolved(out.mode).frameRate == .active)
        #expect(custom.resolved(out.mode).gaze is LookNowhere)          // inherited from the root
        #expect(ModeTree.standard.transitions.count == 9)         // the standard tree is untouched
    }
}
