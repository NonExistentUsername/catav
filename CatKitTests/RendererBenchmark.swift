import Foundation
import QuartzCore
import Testing
@testable import CatKit

// The renderer's cost per frame for an idle cat, with the Christmas props (hat, falling and settled snow)
// and without, timed over the same 600 frames (20 s at 30 fps). Runs only under `make bench` (Release).
// Budget: the Christmas props add under one percentage point of one core at 30 fps (≈ 333 µs per frame).
@Suite struct RendererBenchmark {
    @MainActor static func microsecondsPerFrame(christmas: Bool, frames: Int = 600, runs: Int = 5) -> Double {
        var config = BrainConfig()
        config.modules[ChristmasModule.when] = 2
        config.modules.set(.christmas, on: christmas)
        let cat = Cat(geometry: .make(.ansi), config: config, seed: 42, start: 0)
        let poses = (0..<frames).map { cat.step(dt: 1.0 / 30, now: Double($0) / 30).pose }
        var best = Double.infinity
        for _ in 0..<runs {
            let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
            r.apply(poses[0])
            let clock = ContinuousClock()
            let start = clock.now
            for p in poses {
                CATransaction.begin()
                r.apply(p)
                CATransaction.commit()
            }
            let d = clock.now - start
            best = min(best, (Double(d.components.seconds) + Double(d.components.attoseconds) / 1e18) / Double(frames) * 1e6)
        }
        return best
    }

    /// New Year at its busiest: the garland chasing, the last seconds' countdown, the 12-burst finale
    /// and confetti (Dec 31 from 23:59:58, 20 s), against the same cat with New Year off.
    @MainActor static func newYearMicroseconds(on: Bool, lightMode: Double = 4, frames: Int = 600, runs: Int = 5) -> Double {
        var config = BrainConfig()
        config.sleepDelay = 900
        config.modules[NewYearModule.when] = 2
        config.modules[NewYearModule.lightMode] = lightMode
        config.modules.set(.newYear, on: on)
        let cat = Cat(geometry: .make(.ansi), config: config, seed: 42, start: 0)
        cat.receive(LocalTime(month: 12, day: 31, secondsIntoDay: 86400 - 2, southern: false), at: 0)
        let poses = (0..<frames).map { cat.step(dt: 1.0 / 30, now: Double($0) / 30).pose }
        var best = Double.infinity
        for _ in 0..<runs {
            let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
            r.apply(poses[0])
            let clock = ContinuousClock()
            let start = clock.now
            for p in poses {
                CATransaction.begin()
                r.apply(p)
                CATransaction.commit()
            }
            let d = clock.now - start
            best = min(best, (Double(d.components.seconds) + Double(d.components.attoseconds) / 1e18) / Double(frames) * 1e6)
        }
        return best
    }

    @MainActor @Test(.enabled(if: ScaleBenchmark.enabled))
    func newYearPropsStayWithinTheEnergyBudget() {
        let plain = Self.newYearMicroseconds(on: false)
        // Chase touches a third of the bulbs every 0.3 s; slow fade and waves touch nearly all every frame.
        for (name, mode) in [("chase", 4.0), ("slow fade", 3.0), ("waves", 5.0)] {
            let festive = Self.newYearMicroseconds(on: true, lightMode: mode)
            print(String(format: "BENCH renderer New Year finale, garland %@: %.1f µs/frame vs %.1f without (+%.1f)",
                         name, festive, plain, festive - plain))
            #expect(festive - plain < 333)
        }
    }

    @MainActor @Test(.enabled(if: ScaleBenchmark.enabled))
    func christmasPropsStayWithinTheEnergyBudget() {
        let plain = Self.microsecondsPerFrame(christmas: false)
        let festive = Self.microsecondsPerFrame(christmas: true)
        print(String(format: "BENCH renderer idle %.1f µs/frame, with Christmas %.1f µs/frame (+%.1f)", plain, festive, festive - plain))
        #expect(festive - plain < 333)
    }
}
