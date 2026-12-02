import Foundation
import Testing
@testable import CatKit

/// The cat's random choices come from its seed, never from its clock.
@Suite struct RandomnessTests {
    private struct Change: Equatable { let t: Double; let mode: String; let started: String? }

    /// Two hours away, then ten minutes of steady typing, on a cat whose clock starts at `start`.
    private func run(start: TimeInterval) -> [Change] {
        var config = BrainConfig()
        config.modules[DozingModule.after] = 120
        let cat = Cat(geometry: .make(.ansi), config: config, seed: 42, start: start)
        var out: [Change] = []
        var lastMode = ""
        var nextKey = 7200.0
        var t = 0.0
        while t <= 7800 {
            while nextKey <= t, nextKey < 7800 {
                cat.receive(KeyInput(kind: .down, code: .a, typesText: true), at: start + nextKey)
                cat.receive(KeyInput(kind: .up, code: .a, typesText: true), at: start + nextKey + 0.07)
                cat.receive(ActivityReport(sinceAnyInput: 0, sinceKeyboard: 0), at: start + nextKey)
                nextKey += 0.25
            }
            let frame = cat.step(dt: 0.5, now: start + t)
            let mode = frame.output.mode.description
            if mode != lastMode || frame.output.startedActivity != nil {
                out.append(Change(t: t, mode: mode, started: frame.output.startedActivity?.name))
                lastMode = mode
            }
            t += 0.5
        }
        return out
    }

    @Test func sameSeedSameCatWhateverTheClock() {
        let a = run(start: 0), b = run(start: 100_000)
        #expect(a.contains { $0.mode == "routine" })
        #expect(a.contains { $0.mode == "dozingAtKeys" })
        #expect(a == b)
    }

    /// A video and three minutes of snacking: the bites fall at the same moments whenever the clock started.
    @Test func snackingIsTheSameWhateverTheClock() {
        func bites(start: TimeInterval) -> [Double] {
            var config = BrainConfig()
            config.sleepDelay = 900
            let cat = Cat(geometry: .make(.ansi), config: config, seed: 42, start: start)
            cat.receive(VideoPlayingChanged(on: true), at: start + 1)
            var out: [Double] = []
            var t = 0.0
            while t <= 240 {
                let frame = cat.step(dt: 0.1, now: start + t)
                if let a = frame.output.startedActivity { out.append((t * 10).rounded() / 10); _ = a }
                t += 0.1
            }
            return out
        }
        let a = bites(start: 0), b = bites(start: 100_000)
        #expect(a.count >= 4)
        #expect(a == b)
    }

    @Test func modulesDrawIndependently() {
        let alone = BrainFacts.random(seed: 7, .routines, draw: 3, in: 0...1)
        _ = BrainFacts.random(seed: 7, .dozing, draw: 3, in: 0...1)
        let after = BrainFacts.random(seed: 7, .routines, draw: 3, in: 0...1)
        let dozing = BrainFacts.random(seed: 7, .dozing, draw: 3, in: 0...1)
        #expect(alone == after)
        #expect(alone != dozing)
        #expect(BrainFacts.random(seed: 7, .routines, draw: 4, in: 0...1) != alone)
        #expect(BrainFacts.random(seed: 8, .routines, draw: 3, in: 0...1) != alone)
    }
}
