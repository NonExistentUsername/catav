import Foundation
import Testing
@testable import CatKit

// A catalog far bigger than today's: 500 extra modes, 500 transitions to them and 500 reaction rules,
// none of which ever fire — so every condition and every rule is checked, and fails, on every frame.
// Like real ones, the rules do work every tick, and they and the conditions read a module fact that a
// projection keeps up to date (a set fact is the slower read).
// Runs only under `make bench` (Release); never part of `make test`, where timing would be noise.

private struct ScaleFact: Fact { var value = 0; static let initial = ScaleFact() }
private struct ScalePing: Stimulus {}

/// Keeps `ScaleFact` changing every tick, as a real sense would.
private struct ScaleProjection: Projection {
    mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) { facts[ScaleFact.self].value = Int(t * 30) % 7 }
}

private struct NeverHolds: Condition {
    var index: Int
    func holds(_ facts: BrainFacts, at t: TimeInterval) -> Bool { facts[ScaleFact.self].value == index + 1_000_000 }
}

private struct NeverReacts: ReactionRule {
    var gestures: [Gesture] { [] }
    func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        stimulus is ScalePing ? .startle : nil
    }
    func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        facts[ScaleFact.self].value < 0 ? .startle : nil
    }
}

@Suite struct ScaleBenchmark {
    static let enabled = ProcessInfo.processInfo.environment["CATAV_BENCH"] == "1"

    static func scaled() -> BehaviorCatalog {
        let std = BehaviorCatalog.standard
        let modes = (0..<500).map { Mode("m\($0)") }
        let tree = ModeTree(
            // the transitions already include the specs' entries, so the specs go in without them
            specs: std.modes.specs.map { var s = $0; s.entries = []; return s } + modes.map { ModeSpec(id: $0, parent: .awake) },
            transitions: std.modes.transitions + modes.indices.map {
                Transition(to: modes[$0], when: NeverHolds(index: $0), priority: Priority(1_000 + $0))
            })
        return BehaviorCatalog(modes: tree, activities: std.activities, clips: Array(std.clips.values),
                               layers: std.layers, projections: std.projections + [ScaleProjection()],
                               reactions: std.reactions + (0..<500).map { _ in NeverReacts() })
    }

    /// Every module's switch and option set explicitly, as `AppSettings.brainConfig` does: in the app
    /// the option reads are hashed lookups, not the empty-dictionary fast path.
    static func appShapedConfig() -> BrainConfig {
        var c = BrainConfig()
        c.sleepDelay = 120
        c.reactionsEnabled = true
        c.breakReminder = 50 * 60
        c.modules.set(.popcorn, on: true)
        c.modules.set(.sleep, on: true)
        c.modules.set(.idleLife, on: true)
        c.modules.set(.petting, on: true)
        return c
    }

    /// Best of `runs`, in µs per frame, for the typing scenario `zone`.
    static func microsecondsPerFrame(_ catalog: BehaviorCatalog, config: BrainConfig? = nil, runs: Int = 10) -> Double {
        let s = GoldenScenarios.all.first { $0.name == "zone" }!
        let events = s.events.enumerated().sorted { ($0.element.t, $0.offset) < ($1.element.t, $1.offset) }.map(\.element)
        var best = Double.infinity
        for _ in 0..<runs {
            let cat = Cat(geometry: .make(.ansi), config: config ?? s.config, seed: 42, start: 0, catalog: catalog)
            var next = 0, k = 0
            let clock = ContinuousClock()
            let start = clock.now
            while Double(k) / s.fps <= s.duration + 1e-9 {
                let t = Double(k) / s.fps
                while next < events.count, events[next].t <= t + 1e-9 {
                    GoldenRunner.apply(events[next].e, at: events[next].t, cat: cat)
                    next += 1
                }
                _ = cat.step(dt: 1 / s.fps, now: t)
                k += 1
            }
            let d = clock.now - start
            best = min(best, (Double(d.components.seconds) + Double(d.components.attoseconds) / 1e18) / Double(k) * 1e6)
        }
        return best
    }

    @Test(.enabled(if: ScaleBenchmark.enabled))
    func fiveHundredExtraBehaviorsStayWithinTheFrameBudget() {
        let standard = Self.microsecondsPerFrame(.standard)
        let appConfig = Self.microsecondsPerFrame(.standard, config: Self.appShapedConfig())
        let scaled = Self.microsecondsPerFrame(Self.scaled())
        print(String(format: "BENCH standard %.2f µs/frame", standard))
        print(String(format: "BENCH app-config %.2f µs/frame", appConfig))
        print(String(format: "BENCH scaled %.2f µs/frame (+500 modes, +500 transitions, +500 rules)", scaled))
        // 100 µs/frame ≈ 0.6 % of one core at 60 fps, for 5× more behaviors than we expect to ship
        #expect(scaled < 100)
    }
}
