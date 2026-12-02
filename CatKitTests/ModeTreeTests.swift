import CoreGraphics
import Foundation
import Testing
@testable import CatKit

struct TestAlways: Condition { func holds(_ facts: BrainFacts, at t: TimeInterval) -> Bool { true } }
struct TestNever: Condition { func holds(_ facts: BrainFacts, at t: TimeInterval) -> Bool { false } }

@Suite struct ModeTreeTests {
    static let root = ModeSpec(id: .cat, traits: [UsesActivities(PausedActivities()), StatusText("root")])
    static let specs = [
        root,
        ModeSpec(id: .awake, parent: .cat, traits: [UsesGaze(LookAtUser())]),
        ModeSpec(id: .typing, parent: .awake, traits: [FrameRatePreference.active]),
        ModeSpec(id: .idle, parent: .awake),
    ]
    func tree(_ transitions: [Transition] = [Transition(to: .idle, when: TestAlways(), priority: .fallback)]) -> ModeTree {
        ModeTree(specs: Self.specs, transitions: transitions)
    }
    func facts() -> BrainFacts { BrainFacts(config: BrainConfig(), start: 0) }

    @Test func resolutionInheritsFromAncestors() {
        let t = tree()
        #expect(t.resolved(.typing)[FrameRatePreference.self] == .active)
        #expect(t.resolved(.idle)[FrameRatePreference.self] == .calm)
        #expect(t.resolved(.idle)[UsesGaze.self].strategy is LookAtUser)
        #expect(t.resolved(.idle).path == [.idle, .awake, .cat])
        #expect(t.resolved(.idle)[StatusText.self].text == "root")
    }

    @Test func isInFollowsTheTree() {
        let t = tree()
        #expect(t.isIn(.typing, .awake) && t.isIn(.typing, .cat) && t.isIn(.typing, .typing))
        #expect(!t.isIn(.awake, .typing) && !t.isIn(.idle, .typing))
    }

    @Test func aModeCarriesItsEntries() {
        let nook = Mode("nook")
        let spec = ModeSpec(id: nook, parent: .awake,
                            entries: [Entry(when: When("Always") { _, _ in true }, priority: .ambient - 50)])
        let t = ModeTree(specs: Self.specs + [spec], transitions: [Transition(to: .idle, when: TestAlways(), priority: .fallback)])
        let entry = t.transitions.first { $0.to == nook }
        #expect(entry?.priority == .ambient - 50)
        #expect(entry?.from == [.cat])
        #expect(t.transitions.count == 2)
        #expect(t.adding(transition: Transition(to: .typing, when: TestNever(), priority: .work)).transitions.count == 3)
    }

    @Test func selectTakesFirstMatchingTransition() {
        let t = tree([Transition(from: [.typing], to: .idle, when: TestAlways(), priority: .work),
                      Transition(to: .typing, when: TestAlways(), priority: .fallback)])
        let f = facts()
        #expect(t.select(current: .typing, facts: f, at: 1) == .idle)
        #expect(t.select(current: .idle, facts: f, at: 1) == .typing)
    }

    @Test func selectSkipsTransitionsWhoseFromExcludesCurrentOrAncestors() {
        let t = tree([Transition(from: [.typing], to: .typing, when: TestAlways(), priority: .work),
                      Transition(from: [.awake], to: .idle, when: TestAlways(), priority: .fallback)])
        let f = facts()
        #expect(t.select(current: .idle, facts: f, at: 1) == .idle)
        let none = tree([Transition(from: [.typing], to: .typing, when: TestAlways(), priority: .work)])
        #expect(none.select(current: .idle, facts: f, at: 1) == .idle) // nothing applies: stay
    }

    @Test func unknownModeResolvesToRootDefaults() {   // Review Focus 4
        let r = tree().resolved(Mode("nope"))
        #expect(r.path == [.cat] && r[StatusText.self].text == "root")
    }

    @Test func problemsDetectsMalformedTrees() {        // Review Focus 5
        let ok = [Transition(to: .idle, when: TestAlways(), priority: .fallback)]
        #expect(ModeTree.problems(specs: Self.specs, transitions: ok).isEmpty)
        #expect(!ModeTree.problems(specs: Self.specs + [ModeSpec(id: .idle, parent: .awake)], transitions: ok).isEmpty)
        #expect(!ModeTree.problems(specs: Self.specs + [ModeSpec(id: .petting, parent: .resting)], transitions: ok).isEmpty)
        #expect(!ModeTree.problems(specs: Self.specs, transitions: [Transition(to: .awake, when: TestAlways(), priority: .fallback)]).isEmpty)
        #expect(!ModeTree.problems(specs: Self.specs + [ModeSpec(id: Mode("second root"))], transitions: ok).isEmpty)
        #expect(!ModeTree.problems(specs: Self.specs, transitions: [Transition(from: [Mode("ghost")], to: .idle, when: TestAlways(), priority: .fallback)]).isEmpty)
    }

    @Test func addingAndInsertingExtendTheTree() {
        let base = tree()
        let extended = base.adding(ModeSpec(id: Mode("corner"), parent: .awake, traits: [StatusText("corner")]))
            .adding(transition: Transition(to: Mode("corner"), when: TestAlways(), priority: .physical + 50))
        let f = facts()
        #expect(extended.select(current: .idle, facts: f, at: 1) == Mode("corner"))
        #expect(extended.resolved(Mode("corner"))[StatusText.self].text == "corner")
        #expect(base.select(current: .idle, facts: f, at: 1) == .idle)
        #expect(base.resolved(Mode("corner")).path == [.cat])
    }

    // MARK: Priorities

    @Test func prioritiesDecideNotRegistrationOrder() {
        let t = tree([Transition(to: .idle, when: TestAlways(), priority: .fallback),
                      Transition(to: .typing, when: TestAlways(), priority: .work)])
        #expect(t.select(current: .idle, facts: facts(), at: 1) == .typing)
        #expect(t.transitions.map(\.to) == [.typing, .idle])
    }

    @Test func equalPrioritiesAreAProblem() {
        let problems = ModeTree.problems(specs: Self.specs,
                                         transitions: [Transition(to: .idle, when: TestAlways(), priority: .work),
                                                       Transition(to: .typing, when: TestAlways(), priority: .work)])
        #expect(!problems.isEmpty)
        #expect(problems.contains { $0.contains("500") && $0.contains("idle") && $0.contains("typing") })
    }

    @Test func commandTiesAreRejected() {
        let problems = ModeTree.problems(specs: Self.specs,
                                         transitions: [Transition(to: .idle, when: TestAlways(), priority: .command),
                                                       Transition(to: .typing, when: TestAlways(), priority: .command)])
        #expect(problems.contains { $0.contains("share priority") })
    }

    /// A transition that sorts into the middle with a narrow `from` must not shift which rows apply.
    @Test func applicableIndexesFollowTheSortedTable() {
        let t = tree([Transition(from: [.typing], to: .idle, when: TestAlways(), priority: .fallback),
                      Transition(to: .typing, when: TestAlways(), priority: .work)])
        #expect(t.select(current: .idle, facts: facts(), at: 1) == .typing)
    }

    @Test func addingATransitionSlotsInByPriority() {
        let t = BehaviorCatalog.standard.modes.adding(transition: Transition(to: .typing, when: TestNever(), priority: .ambient + 50))
        #expect(t.transitions.count == 19)
        #expect(t.transitions[12].priority == .ambient + 50)
        #expect(t.transitions[11].to == .asleep && t.transitions[13].to == .batteryFlat)
    }
}
