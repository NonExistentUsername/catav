import Foundation
import Testing
@testable import CatKit

/// Test-only: asks for a gesture on every tick, at a chosen priority.
struct NudgeEveryTick: ReactionRule {
    var priority: Priority = .ambient
    var nudge: Gesture { Gesture(name: "nudge", priority: priority, clip: Activity.earTwitch.clipSpec) }
    var gestures: [Gesture] { [nudge] }
    func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture? { nudge }
}

func nudgingCat(_ priority: Priority = .ambient, tracing: Bool = false) -> TestCat {
    TestCat(catalog: .standard.adding(reaction: NudgeEveryTick(priority: priority)))
}

@Suite struct AttentionBudgetTests {
    @Test func budgetRefillsOnePerTwentySecondsUpToThree() {
        var b = AttentionBudget()
        var spent: [Bool] = []
        for t in [0, 0, 0, 0, 19.9, 20] as [TimeInterval] { spent.append(b.spend(at: t)) }
        #expect(spent == [true, true, true, false, false, true])
        var later = AttentionBudget()
        var afterGap: [Bool] = []
        for _ in 0..<3 { _ = later.spend(at: 0) }
        for _ in 0..<4 { afterGap.append(later.spend(at: 1_000)) }
        #expect(afterGap == [true, true, true, false])
    }

    @Test func ambientReactionsAreThrottled() {
        let cat = nudgingCat()
        let frames = cat.run(until: 61)
        let nudges = frames.filter { $0.output.gestures.contains { $0.name == "nudge" } }
        #expect(nudges.count == 6)
        let firstThree: [TimeInterval] = nudges.prefix(3).map(\.t)
        #expect(firstThree == [0, 1.0 / 30, 2.0 / 30])
    }

    @Test func ambientReactionsWaitWhileTyping() throws {
        let cat = nudgingCat()
        for k in 0...20 { cat.press(.a, at: Double(k) * 0.5) }
        let frames = cat.run(until: 14)
        let first = try #require(frames.first { $0.output.gestures.contains { $0.name == "nudge" } })
        #expect(abs(first.t - 11.5) < 1e-9)
    }

    /// The whole ambient band (offsets up to ±50) is budgeted, not just the band's exact value.
    @Test func theWholeAmbientBandIsBudgeted() {
        for p in [Priority.ambient + 20, .ambient + 49, .ambient - 20] {
            let frames = nudgingCat(p).run(until: 61)
            #expect(frames.filter { $0.output.gestures.contains { $0.name == "nudge" } }.count == 6, "\(p)")
        }
        let work = nudgingCat(.work - 50).run(until: 2)
        #expect(work.filter { $0.output.gestures.contains { $0.name == "nudge" } }.count == 61)
    }

    @Test func onlyAmbientReactionsAreBudgeted() {
        let cat = nudgingCat(.work)
        let frames = cat.run(until: 60)
        #expect(frames.filter { $0.output.gestures.contains { $0.name == "nudge" } }.count == 1_801)
        let typing = nudgingCat()
        typing.press(.return, at: 1)
        typing.run(until: 1.1)
        #expect(typing.gestures.contains(.enterTap))
    }
}
