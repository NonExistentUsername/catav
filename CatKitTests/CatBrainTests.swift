import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct CatBrainTests {
    func brain(_ config: BrainConfig = BrainConfig()) -> CatBrain {
        CatBrain(geometry: .make(.ansi), config: config, seed: 42, start: 0)
    }
    func down(_ code: KeyCode, _ chars: String = "a") -> KeyInput {
        KeyInput(KeyEvent(kind: .down, code: code, characters: chars, time: 0))
    }
    /// Ticks every `step` seconds over [from, to] and returns all outputs.
    @discardableResult
    func run(_ b: CatBrain, _ from: Double, _ to: Double, step: Double = 0.5) -> [BrainOutput] {
        var out: [BrainOutput] = []
        var t = from
        while t <= to + 1e-9 { out.append(b.tick(at: t)); t += step }
        return out
    }

    @Test func typingModeWithinWindow() {
        let b = brain()
        b.receive(down(.q), at: 0)
        #expect(b.tick(at: 1.0).mode == .typing)
        #expect(b.tick(at: 1.6).mode == .idle)
    }

    @Test func drowsyThenAsleepWithDefaults() {
        let b = brain()
        #expect(run(b, 0, 59).last?.mode == .idle)
        #expect(b.tick(at: 60.5).mode == .drowsy)
        #expect(b.tick(at: 119).mode == .drowsy)
        #expect(b.tick(at: 120.5).mode == .asleep)
    }

    @Test func shortSleepDelayDrowsyAtHalf() {
        var c = BrainConfig(); c.sleepDelay = 30
        let b = brain(c)
        #expect(b.tick(at: 14).mode == .idle)
        #expect(b.tick(at: 15.5).mode == .drowsy)
        #expect(b.tick(at: 30.5).mode == .asleep)
    }

    @Test func mouseActivityKeepsAwake() {
        let b = brain()
        var t = 0.0
        while t < 300 {
            b.receive(ActivityReport(sinceAnyInput: 5, sinceKeyboard: 1000), at: t)
            #expect(b.tick(at: t).mode != .asleep)
            t += 10
        }
    }

    @Test func bedtimeHalvesTimings() {
        let b = brain()
        b.receive(BedtimeChanged(on: true), at: 0)
        #expect(b.tick(at: 30.5).mode == .drowsy)
        #expect(b.tick(at: 60.5).mode == .asleep)
    }

    @Test func keyWhileAsleepStartlesAndTypes() {
        let b = brain()
        run(b, 0, 130)
        #expect(b.tick(at: 130.1).mode == .asleep)
        b.receive(down(.q), at: 130.2)
        let out = b.tick(at: 130.3)
        #expect(out.gestures.contains(.startle))
        #expect(out.pawCommands.contains { if case .press(.left, _, _, _, .q) = $0 { return true }; return false })
        #expect(out.mode == .typing)
    }

    @Test func pointerMoveWhileAsleepIsGentleWake() {
        let b = brain()
        run(b, 0, 130)
        b.receive(PointerMoved(point: CGPoint(x: 10, y: 10), overCat: false), at: 130.0)
        b.receive(PointerMoved(point: CGPoint(x: 40, y: 40), overCat: false), at: 130.2)
        let out = b.tick(at: 130.3)
        #expect(out.gestures.contains(.gentleWake))
        #expect(!out.gestures.contains(.startle))
        #expect(out.mode == .idle)
    }

    @Test func idleActionsNeverRepeatBackToBack() {
        var s = ActivityPicker(seed: 7)
        var last: Activity?
        for i in 0..<200 {
            let a = s.next(sleepy: i % 3 == 0)
            #expect(a != last)
            #expect(a != .wave)
            last = a
        }
    }

    @Test func idleActionIntervalWithinBounds() {
        var s = ActivityPicker(seed: 9)
        for _ in 0..<1000 {
            let normal = s.interval(bedtime: false)
            #expect(normal >= 8 && normal <= 25)
            let night = s.interval(bedtime: true)
            #expect(night >= 4 && night <= 12.5)
        }
    }

    @Test func idleActionsStartWhileIdle() {
        let b = brain()
        let outs = run(b, 0, 55, step: 0.25)
        #expect(outs.contains { $0.startedActivity != nil })
    }

    @Test func strokeGivesPettingAndPurr() {
        let b = brain()
        let xs: [CGFloat] = [100, 110, 100, 110, 100]
        for (i, x) in xs.enumerated() {
            b.receive(PointerMoved(point: CGPoint(x: x, y: 60), overCat: true), at: 5 + Double(i) * 0.2)
        }
        let out = b.tick(at: 6)
        #expect(out.mode == .petting)
        #expect(out.purring)
    }

    @Test func secureInputWithRecentKeyboardCoversEyes() {
        let b = brain()
        b.receive(SecureInputChanged(on: true), at: 10)
        b.receive(ActivityReport(sinceAnyInput: 0.5, sinceKeyboard: 0.5), at: 10)
        #expect(b.tick(at: 10).mode == .coveringEyes)
    }

    @Test func secureInputWithQuietKeyboardDoesNotCover() {
        let b = brain()
        b.receive(SecureInputChanged(on: true), at: 10)
        b.receive(ActivityReport(sinceAnyInput: 4, sinceKeyboard: 4), at: 10)
        #expect(b.tick(at: 10).mode != .coveringEyes)
    }

    @Test func asleepBeatsCovering() {
        let b = brain()
        run(b, 0, 130)
        b.receive(SecureInputChanged(on: true), at: 130.5)
        b.receive(ActivityReport(sinceAnyInput: 300, sinceKeyboard: 300), at: 130.5)
        #expect(b.tick(at: 130.5).mode == .asleep)
        b.receive(ActivityReport(sinceAnyInput: 0.2, sinceKeyboard: 0.2), at: 131)
        let out = b.tick(at: 131)
        #expect(out.gestures.contains(.startle))
        #expect(out.mode == .coveringEyes)
    }

    func breakConfig() -> BrainConfig { var c = BrainConfig(); c.breakReminder = 3000; return c }

    @Test func breakTimerKeepsRunningWhileCarried() {   // D1
        var c = BrainConfig(); c.breakReminder = 3
        let b = brain(c)
        for i in 1...4 {
            let t = Double(i) * 0.5
            b.receive(down(.a), at: t)
            b.receive(KeyInput(kind: .up, code: .a), at: t + 0.01)
            _ = b.tick(at: t + 0.02)
        }
        _ = b.tick(at: 2.4)
        b.receive(DragBegan(), at: 2.4)
        var t = 2.5
        while t <= 40.0 + 1e-9 { _ = b.tick(at: t); t += 0.1 }
        b.receive(DragEnded(), at: 40.0)
        #expect(b.tick(at: 40.1).mode != .breakNudge)
    }

    @Test func breakNudgeAfterFiftyMinutesContinuous() {
        let b = brain(breakConfig())
        var t = 0.0, nudged = false
        while t <= 3100 {
            if Int(t) % 90 == 0 { b.receive(down(.a), at: t) }
            if b.tick(at: t).mode == .breakNudge { nudged = true; #expect(t >= 3000) }
            t += 1
        }
        #expect(nudged)
    }

    @Test func breakNudgeEndsAfterThirtySeconds() {
        let b = brain(breakConfig())
        var t = 0.0, start: Double?, end: Double?
        while t <= 3200 {
            if Int(t) % 20 == 0 { b.receive(down(.a), at: t) }
            let m = b.tick(at: t).mode
            if m == .breakNudge, start == nil { start = t }
            if let s = start, end == nil, m != .breakNudge { end = t; #expect(t - s <= 31) }
            t += 1
        }
        #expect(start != nil && end != nil)
    }

    @Test func breakNudgeResetsAfterTwoMinuteGap() {
        let b = brain(breakConfig())
        var t = 0.0, nudged = false
        while t <= 3480 {
            let typing = t <= 2400 || t >= 2580
            if typing, Int(t) % 90 == 0 { b.receive(down(.a), at: t) }
            if b.tick(at: t).mode == .breakNudge { nudged = true }
            t += 1
        }
        #expect(!nudged)
    }

    @Test func deleteSpreeGivesEarsFlatOnlyWhenReactionsEnabled() {
        for enabled in [true, false] {
            var c = BrainConfig(); c.reactionsEnabled = enabled
            let b = brain(c)
            var gestures: [Gesture] = []
            for i in 0..<6 {
                let t = 1 + Double(i) * 0.3
                b.receive(down(.delete, "\u{7f}"), at: t)
                gestures += b.tick(at: t + 0.01).gestures
            }
            #expect(gestures.contains(.earsFlat) == enabled)
        }
    }

    @Test func returnGivesEnterTap() {
        let b = brain()
        b.receive(down(.return, "\r"), at: 1)
        let out = b.tick(at: 1.01)
        #expect(out.gestures.contains(.enterTap))
        #expect(out.pawCommands.contains { if case .press(_, _, _, true, .return) = $0 { return true }; return false })
    }

    @Test func modifierUpReleasesHeldPaw() {
        let b = brain()
        b.receive(KeyInput(kind: .flagsChanged(isDown: true), code: .command), at: 1)
        _ = b.tick(at: 1.01)
        b.receive(KeyInput(kind: .flagsChanged(isDown: false), code: .command), at: 1.2)
        let out = b.tick(at: 1.21)
        #expect(out.pawCommands.contains(.release(.left, code: .command)))
    }

    @Test func pausedMirroringEmitsNoPawCommands() {
        var c = BrainConfig(); c.mirroringPaused = true
        let b = brain(c)
        b.receive(down(.q), at: 1)
        #expect(b.tick(at: 1.01).pawCommands.isEmpty)
    }

    @Test func largeTimeJumpGoesStraightToAsleepWithoutActionBurst() {
        let b = brain()
        let first = b.tick(at: 0)
        let second = b.tick(at: 10_000)
        #expect(first.mode == .idle)
        #expect(second.mode == .asleep)
        #expect(second.startedActivity == nil)
        let third = b.tick(at: 10_000.5)
        #expect(third.startedActivity == nil)
    }

    @Test func oneShotsAreEmittedOnce() {
        let b = brain()
        b.receive(down(.return, "\r"), at: 1)
        #expect(!b.tick(at: 1.01).pawCommands.isEmpty)
        let again = b.tick(at: 1.02)
        #expect(again.pawCommands.isEmpty)
        #expect(again.gestures.isEmpty)
    }

    @Test func forceWavePlaysWave() {
        let b = brain()
        _ = b.tick(at: 1)
        b.receive(ActivityRequested(activity: .wave), at: 1)
        #expect(b.tick(at: 1.1).startedActivity == .wave)
    }

    @Test func napNowSleepsUntilInput() {
        let b = brain()
        _ = b.tick(at: 1)
        b.receive(NapRequested(), at: 1)
        #expect(b.tick(at: 1.5).mode == .asleep)
        b.receive(down(.a), at: 2)
        #expect(b.tick(at: 2.1).mode == .typing)
    }

    @Test func dragOverridesAndLands() {
        let b = brain()
        b.receive(DragBegan(), at: 0)
        #expect(b.tick(at: 1).mode == .dragged)
        b.receive(DragEnded(), at: 1)
        let out = b.tick(at: 2)
        #expect(out.mode != .dragged)
        #expect(out.gestures.contains(.landing))
    }
}
