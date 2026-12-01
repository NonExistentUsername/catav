import CoreGraphics
import Foundation
import Testing
@testable import CatKit

struct TestAlways: TransitionGuard { func holds(_ facts: inout BrainFacts, at t: TimeInterval) -> Bool { true } }
struct TestNever: TransitionGuard { func holds(_ facts: inout BrainFacts, at t: TimeInterval) -> Bool { false } }
struct SetNapThenFail: TransitionGuard {
    func holds(_ facts: inout BrainFacts, at t: TimeInterval) -> Bool { facts.napAt = 1; return false }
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
}
