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

    @MainActor @Test(.enabled(if: ScaleBenchmark.enabled))
    func christmasPropsStayWithinTheEnergyBudget() {
        let plain = Self.microsecondsPerFrame(christmas: false)
        let festive = Self.microsecondsPerFrame(christmas: true)
        print(String(format: "BENCH renderer idle %.1f µs/frame, with Christmas %.1f µs/frame (+%.1f)", plain, festive, festive - plain))
        #expect(festive - plain < 333)
    }
}
