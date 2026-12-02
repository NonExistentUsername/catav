import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Reactions to shortcuts: the copy chip, the save stamp, a held key's lean, Caps Lock shouting.
@Suite struct ShortcutReactionsTests {
    private func cat(_ change: (inout BrainConfig) -> Void = { _ in }) -> TestCat {
        var c = BrainConfig()
        c.sleepDelay = 900
        change(&c)
        return TestCat(config: c, fps: 20)
    }
    private func chord(_ cat: TestCat, _ code: KeyCode, at t: TimeInterval) {
        cat.send(KeyInput(kind: .down, code: code, modifiers: [.command]), at: t)
        cat.send(KeyInput(kind: .up, code: code, modifiers: [.command]), at: t + 0.08)
    }
    private func times(_ cat: TestCat, _ g: Gesture) -> [TimeInterval] {
        cat.frames.filter { $0.output.gestures.contains(g) }.map(\.t)
    }
    private func chipShown(_ f: TestCat.Frame) -> Bool { f.output.props.contains { $0.id == .copyChip } }

    @Test func copyThenPastePatsTheChip() {
        let c = cat()
        chord(c, .c, at: 1)
        chord(c, .v, at: 5)
        c.run(until: 7)
        #expect(times(c, .pickUpChip).count == 1)
        #expect(times(c, .patChip).count == 1)
        #expect(c.frames.filter { $0.t > 1.3 && $0.t < 4.9 }.allSatisfy(chipShown))
        #expect(c.frames.filter { $0.t > 5.8 }.allSatisfy { !chipShown($0) })
    }

    @Test func copySpamPicksUpOnce() {   // Review Focus 1
        let c = cat()
        for t in [1.0, 1.4, 1.8, 2.2] { chord(c, .c, at: t) }
        c.run(until: 4)
        #expect(times(c, .pickUpChip).count == 1)
    }

    @Test func aStaleChipIsNotPatted() {   // Review Focus 1
        let c = cat()
        chord(c, .c, at: 1)
        chord(c, .v, at: 62)
        c.run(until: 63)
        #expect(times(c, .patChip).isEmpty)
        #expect(times(c, .smallPat).count == 1)
    }

    @Test func saveStampsAtMostEveryTenSeconds() {
        let c = cat()
        for t in [1.0, 3.0, 12.0] { chord(c, .s, at: t) }
        c.run(until: 13)
        let stamps = times(c, .saveStamp)
        #expect(stamps.count == 2)
        #expect(stamps.first.map { $0 < 1.5 } ?? false)
        #expect(stamps.last.map { $0 > 11.9 } ?? false)
    }

    @Test func aHeldKeyLeansOnceAfterASecond() {
        let c = cat()
        func hold(from t0: TimeInterval) {
            c.send(KeyInput(kind: .down, code: .delete), at: t0)
            var t = t0 + 0.5
            while t < t0 + 2 { c.send(KeyInput(kind: .down, code: .delete, isRepeat: true), at: t); t += 0.1 }
            c.send(KeyInput(kind: .up, code: .delete), at: t0 + 2)
        }
        hold(from: 1)
        hold(from: 100)
        c.run(until: 103)
        let leans = times(c, .leanOnKey)
        #expect(leans.count == 1)
        #expect(leans.first.map { $0 >= 2.45 && $0 <= 2.7 } ?? false)   // a second after the first repeat (1.5)
    }

    @Test func capsLockTypingShoutsOncePerBurst() {
        let c = cat()
        c.send(ModifiersReported(modifiers: [.capsLock]), at: 0.5)
        func letters(from t0: TimeInterval, to t1: TimeInterval) {
            var t = t0
            while t <= t1 {
                c.send(KeyInput(kind: .down, code: .h, modifiers: [.capsLock], typesText: true), at: t)
                c.send(KeyInput(kind: .up, code: .h, modifiers: [.capsLock], typesText: true), at: t + 0.06)
                t += 0.2
            }
        }
        letters(from: 1, to: 3)
        letters(from: 10, to: 10.4)
        c.run(until: 11)
        #expect(times(c, .capsShout).count == 2)
    }

    @Test func eachOptionSilencesItsReaction() {
        let cases: [(SettingKey<Bool>, Gesture, (TestCat) -> Void)] = [
            (ReactionsModule.copyPaste, .pickUpChip, { self.chord($0, .c, at: 1) }),
            (ReactionsModule.save, .saveStamp, { self.chord($0, .s, at: 1) }),
            (ReactionsModule.capsLock, .capsShout, { c in
                c.send(ModifiersReported(modifiers: [.capsLock]), at: 0.5)
                c.send(KeyInput(kind: .down, code: .h, modifiers: [.capsLock], typesText: true), at: 1)
            }),
        ]
        for (key, gesture, script) in cases {
            let c = cat { $0.modules[key] = false }
            script(c)
            c.run(until: 3)
            #expect(times(c, gesture).isEmpty, "\(key.name)")
        }
        let held = cat { $0.modules[ReactionsModule.heldKey] = false }
        held.send(KeyInput(kind: .down, code: .delete), at: 1)
        for i in 0..<15 { held.send(KeyInput(kind: .down, code: .delete, isRepeat: true), at: 1.5 + Double(i) * 0.1) }
        held.run(until: 4)
        #expect(times(held, .leanOnKey).isEmpty)
    }

    @Test func tenCopiesPickUpOnce() {   // Review Focus 1, as the review asked: ten over four seconds
        let c = cat()
        for i in 0..<10 { chord(c, .c, at: 1 + Double(i) * 0.4) }
        c.run(until: 6)
        #expect(times(c, .pickUpChip).count == 1)
    }

    @Test func pasteSpamPatsOnce() {
        let c = cat()
        for i in 0..<10 { chord(c, .v, at: 1 + Double(i) * 0.3) }
        c.run(until: 5)
        #expect(times(c, .smallPat).count + times(c, .patChip).count == 1)
    }

    @Test func noChipWithoutAPickup() {
        let c = cat()
        chord(c, .c, at: 1)
        chord(c, .v, at: 2)
        chord(c, .c, at: 3)   // within 3 s of the pickup: no new pickup, so no chip either
        c.run(until: 4)
        let picked = times(c, .pickUpChip).filter { $0 > 2.9 }
        let chip = c.frames.filter { $0.t > 3.3 && $0.t < 4 }.contains(where: chipShown)
        #expect(chip == !picked.isEmpty)
    }
}
