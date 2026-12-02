import Foundation
import Testing
@testable import CatKit

@Suite struct DozingTests {
    /// A cat that nods off after `after` seconds of typing, typing 4 keys a second over `spans`.
    private func cat(after: Double = 1200, spans: [ClosedRange<Double>], until end: Double,
                     configure: (TestCat) -> Void = { _ in }) -> TestCat {
        var c = BrainConfig()
        c.modules[DozingModule.after] = after
        c.breakReminder = nil
        let cat = TestCat(config: c, fps: 5)
        for s in spans {
            let n = Int((s.upperBound - s.lowerBound) / 0.25)
            cat.type(String(repeating: "a", count: n), from: s.lowerBound, every: 0.25)
        }
        configure(cat)
        cat.run(until: end)
        return cat
    }
    private func dozing(_ cat: TestCat, _ range: ClosedRange<Double>) -> Bool {
        cat.frames.contains { range.contains($0.t) && $0.output.mode == .dozingAtKeys }
    }

    @Test func noDozeBeforeTheStretch() {
        let c = cat(spans: [0...1190], until: 1190)
        #expect(!dozing(c, 0...1190))
    }

    @Test func nodsOffAfterTheStretch() {
        let c = cat(spans: [0...1230], until: 1230)
        #expect(!dozing(c, 0...1199))
        #expect(dozing(c, 1200...1202))
    }

    @Test func wakesNowAndThenAndNodsOffAgain() {
        let c = cat(spans: [0...1600], until: 1600)
        let f = c.frames
        guard let e1 = f.firstIndex(where: { $0.output.mode == .dozingAtKeys }),
              let x1 = f[e1...].firstIndex(where: { $0.output.mode != .dozingAtKeys }) else {
            Issue.record("never dozed, or never woke"); return
        }
        #expect(f[x1].t - f[e1].t <= 41)
        #expect(f[x1].output.mode == .typing)
        #expect(f[x1...].contains { $0.output.mode == .dozingAtKeys })
    }

    @Test func caughtNappingWhenTypingStops() {
        let c = cat(spans: [0...1210], until: 1214)
        let gestures = c.frames.filter { $0.t > 1210 && $0.t < 1213 }.flatMap(\.output.gestures)
        #expect(gestures.contains(.caughtNapping))
        #expect(c.frames.last!.output.mode != .dozingAtKeys)
    }

    @Test func pawsKeepTyping() {
        let c = cat(spans: [0...1215], until: 1215)
        func commands(_ r: ClosedRange<Double>) -> Int { c.frames.filter { r.contains($0.t) }.map(\.output.pawCommands.count).reduce(0, +) }
        #expect(dozing(c, 1204...1208))
        #expect(commands(1204...1208) == commands(1004...1008))
        #expect(commands(1204...1208) > 0)
    }

    @Test func aShortPauseKeepsTheStretch() {
        let c = cat(spans: [0...700, 800...1230], until: 1230)
        #expect(dozing(c, 1200...1202))
    }

    @Test func aLongPauseStartsOver() {
        let c = cat(spans: [0...700, 830...1300], until: 1300)
        #expect(!dozing(c, 0...1300))
    }

    @Test func bedtimeHalvesTheStretch() {
        let c = cat(spans: [0...640], until: 640) { $0.send(BedtimeChanged(on: true), at: 0) }
        #expect(dozing(c, 600...602))
    }

    @Test func aShortPauseMidDozeWakesItForAWhile() {   // a thinking pause: woken, then alert 1–3 min
        let c = cat(spans: [0...1205, 1206.75...1300], until: 1300)
        #expect(dozing(c, 1201...1205))
        #expect(!dozing(c, 1207...1266))
    }

    @Test func noJoltIntoAPasswordField() {   // Review Focus 1: the eyes stay covered
        let c = cat(spans: [0...1230], until: 1210) { $0.send(SecureInputChanged(on: true), at: 1206) }
        let window = c.frames.filter { $0.t >= 1206 && $0.t <= 1209 }
        #expect(window.contains { $0.output.mode == .coveringEyes })
        #expect(!window.flatMap(\.output.gestures).contains(.caughtNapping))
    }

    @Test func headBobsWhileDozing() {
        let c = cat(spans: [0...1215], until: 1215)
        let dy = c.frames.filter { $0.t >= 1207 && $0.t <= 1213 && $0.output.mode == .dozingAtKeys }.map(\.pose.headOffset.dy)
        #expect(dy.count > 20)
        #expect((dy.max() ?? 0) - (dy.min() ?? 0) >= 1.5)
    }

    @Test func switchOffWakesAtOnce() {
        var off = BrainConfig()
        off.modules[DozingModule.after] = 1200
        off.breakReminder = nil
        off.modules.set(.dozing, on: false)
        let c = cat(spans: [0...1230], until: 1230) { $0.set(off, at: 1210) }
        #expect(dozing(c, 1201...1209))
        #expect(!dozing(c, 1210.4...1230))
    }
}
