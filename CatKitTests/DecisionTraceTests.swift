import Foundation
import Testing
@testable import CatKit

@Suite struct DecisionTraceTests {
    @Test func traceExplainsModeChanges() {
        let cat = TestCat(tracing: true)
        cat.type("hi", from: 0.5, every: 0.12)
        let frames = cat.run(until: 3)
        var previous = Mode.idle
        for f in frames {
            let changes = f.output.decisions.compactMap { d -> (Mode, Mode)? in
                if case let .modeChanged(from, to, _, _) = d { (from, to) } else { nil }
            }
            if f.output.mode != previous {
                #expect(changes.count == 1, "t=\(f.t)")
                #expect(changes.first?.0 == previous && changes.first?.1 == f.output.mode, "t=\(f.t)")
            } else {
                #expect(changes.isEmpty, "t=\(f.t)")
            }
            previous = f.output.mode
        }
        let toTyping = frames.flatMap(\.output.decisions).first { d in
            if case .modeChanged(.idle, .typing, _, _) = d { true } else { false }
        }
        #expect(toTyping == .modeChanged(from: .idle, to: .typing, priority: .work, condition: "KeyedRecently"))
    }

    @Test func oneLineConditionsNameTheTrace() {
        let nook = Mode("nook")
        let tree = BehaviorCatalog.standard.modes.adding(ModeSpec(
            id: nook, parent: .awake,
            entries: [Entry(when: When("Always") { _, _ in true }, priority: .ambient - 50)]))
        let cat = TestCat(catalog: BehaviorCatalog.standard.with(modes: tree), tracing: true)
        let decisions = cat.run(until: 1).flatMap(\.output.decisions)
        #expect(decisions.map(\.description).contains("mode idle → nook (250 Always)"))
    }

    @Test func traceIsEmptyWhenOff() {
        let cat = TestCat()
        cat.type("hi", from: 0.5, every: 0.12)
        #expect(cat.run(until: 3).allSatisfy { $0.output.decisions.isEmpty })
    }

    @Test func traceShowsHeldBackGestures() {
        let cat = TestCat(catalog: .standard.adding(reaction: NudgeEveryTick()), tracing: true)
        let decisions = cat.run(until: 1).flatMap(\.output.decisions)
        let nudge = NudgeEveryTick().nudge
        #expect(decisions.filter { $0 == .gesturePlayed(nudge, by: "NudgeEveryTick") }.count == 3)
        #expect(decisions.contains(.gestureHeldBack(nudge, by: "NudgeEveryTick", reason: .budget)))
    }

    @Test func traceShowsActivities() {
        let idle = TestCat(tracing: true)
        let spontaneous = idle.run(until: 5).flatMap(\.output.decisions)
        #expect(spontaneous.contains { if case .activityStarted(_, requested: false) = $0 { true } else { false } })
        let asked = TestCat(tracing: true)
        asked.play(.wave, at: 1)
        #expect(asked.run(until: 2).flatMap(\.output.decisions).contains(.activityStarted(.wave, requested: true)))
    }
}
