import Foundation
import Testing
@testable import CatKit

/// Test-only: startles as bedtime begins (the facts still show the old bedtime).
struct StartleAtBedtime: ReactionRule {
    var gestures: [Gesture] { [.startle] }
    func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        guard let bedtime = stimulus as? BedtimeChanged, bedtime.on, !facts.bedtime else { return nil }
        return .startle
    }
}

/// Test-only: declares a gesture whose clip no catalog has.
struct GhostRule: ReactionRule {
    var gestures: [Gesture] { [Gesture(name: "ghost", clip: stubClip("ghost"))] }
}

/// Test-only: a lifecycle that can play a gesture whose clip no catalog has.
struct GhostLifecycle: ModeLifecycle {
    var gestures: [Gesture] { [Gesture(name: "ghost", clip: stubClip("ghost"))] }
}

@Suite struct ReactionTests {
    let std = BehaviorCatalog.standard

    func brain(_ config: BrainConfig = BrainConfig(), _ catalog: BehaviorCatalog = .standard) -> CatBrain {
        CatBrain(geometry: .make(.ansi), config: config, seed: 42, start: 0, catalog: catalog)
    }
    func down(_ code: KeyCode) -> KeyInput { KeyInput(kind: .down, code: code) }

    @Test func returnNodsOnlyWhenReactionsAreOn() {
        for enabled in [true, false] {
            var c = BrainConfig(); c.reactionsEnabled = enabled
            let b = brain(c)
            b.receive(down(.return), at: 1)
            #expect(b.tick(at: 1.01).gestures.contains(.enterTap) == enabled)
        }
    }

    @Test func deleteSpreeFiresOncePerSpree() {
        let b = brain()
        var gestures: [Gesture] = []
        for i in 0..<6 {
            let t = 1 + Double(i) * 0.2
            b.receive(down(.delete), at: t)
            gestures += b.tick(at: t + 0.01).gestures
        }
        #expect(gestures.filter { $0 == .earsFlat }.count == 1)
    }

    @Test func aCustomRulePlugsIn() {
        let b = brain(BrainConfig(), .standard.adding(reaction: StartleAtBedtime()))
        _ = b.tick(at: 1)
        b.receive(BedtimeChanged(on: true), at: 1.1)
        #expect(b.tick(at: 1.2).gestures.contains(.startle))
        b.receive(BedtimeChanged(on: true), at: 1.3)   // a repeated "on" is not a change
        #expect(!b.tick(at: 1.4).gestures.contains(.startle))
    }

    @Test func catalogChecksRuleAndLifecycleClips() {
        let clips = Array(std.clips.values)
        #expect(!BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: std.activities, clips: clips,
                                          reactions: std.reactions + [GhostRule()]).isEmpty)
        let ghostMode = BehaviorCatalog.standard.modes.adding(ModeSpec(id: Mode("m"), parent: .awake,
                                                          traits: [UsesLifecycle(GhostLifecycle())]))
        #expect(!BehaviorCatalog.problems(modes: ghostMode, activities: std.activities, clips: clips).isEmpty)
        #expect(BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: std.activities, clips: clips,
                                         reactions: std.reactions).isEmpty)
    }
}
