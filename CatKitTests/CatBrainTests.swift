import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct CatBrainTests {
    func brain(_ config: BrainConfig = BrainConfig()) -> CatBrain {
        CatBrain(geometry: .make(.ansi), config: config, seed: 42, start: 0)
    }
    func down(_ code: KeyCode, _ chars: String = "a", at t: TimeInterval) -> KeyEvent {
        KeyEvent(kind: .down, code: code, characters: chars, time: t)
    }
    /// Ticks every `step` seconds over [from, to] and returns all outputs.
    @discardableResult
    func run(_ b: CatBrain, _ from: Double, _ to: Double, step: Double = 0.5) -> [BrainOutput] {
        var out: [BrainOutput] = []
        var t = from
        while t <= to + 1e-9 { out.append(b.tick(at: t)); t += step }
        return out
    }

    @Test func typingMoodWithinWindow() {
        let b = brain()
        b.key(down(.q, at: 0))
        #expect(b.tick(at: 1.0).mood == .typing)
        #expect(b.tick(at: 1.6).mood == .idle)
    }

    @Test func drowsyThenAsleepWithDefaults() {
        let b = brain()
        #expect(run(b, 0, 59).last?.mood == .idle)
        #expect(b.tick(at: 60.5).mood == .drowsy)
        #expect(b.tick(at: 119).mood == .drowsy)
        #expect(b.tick(at: 120.5).mood == .asleep)
    }

    @Test func shortSleepDelayDrowsyAtHalf() {
        var c = BrainConfig(); c.sleepDelay = 30
        let b = brain(c)
        #expect(b.tick(at: 14).mood == .idle)
        #expect(b.tick(at: 15.5).mood == .drowsy)
        #expect(b.tick(at: 30.5).mood == .asleep)
    }

    @Test func mouseActivityKeepsAwake() {
        let b = brain()
        var t = 0.0
        while t < 300 {
            b.activity(secondsSinceAnyInput: 5, secondsSinceKeyboard: 1000, at: t)
            #expect(b.tick(at: t).mood != .asleep)
            t += 10
        }
    }

    @Test func bedtimeHalvesTimings() {
        let b = brain()
        b.setBedtime(true)
        #expect(b.tick(at: 30.5).mood == .drowsy)
        #expect(b.tick(at: 60.5).mood == .asleep)
    }

    @Test func keyWhileAsleepStartlesAndTypes() {
        let b = brain()
        run(b, 0, 130)
        #expect(b.tick(at: 130.1).mood == .asleep)
        b.key(down(.q, at: 130.2))
        let out = b.tick(at: 130.3)
        #expect(out.reactions.contains(.startle))
        #expect(out.pawCommands.contains { if case .press(.left, _, _, _, .q) = $0 { return true }; return false })
        #expect(out.mood == .typing)
    }

    @Test func pointerMoveWhileAsleepIsGentleWake() {
        let b = brain()
        run(b, 0, 130)
        b.pointer(canvasPoint: CGPoint(x: 10, y: 10), overCat: false, at: 130.0)
        b.pointer(canvasPoint: CGPoint(x: 40, y: 40), overCat: false, at: 130.2)
        let out = b.tick(at: 130.3)
        #expect(out.reactions.contains(.gentleWake))
        #expect(!out.reactions.contains(.startle))
        #expect(out.mood == .idle)
    }

    @Test func idleActionsNeverRepeatBackToBack() {
        var s = IdleScheduler(seed: 7)
        var last: IdleAction?
        for i in 0..<200 {
            let a = s.next(sleepy: i % 3 == 0)
            #expect(a != last)
            #expect(a != .wave)
            last = a
        }
    }

    @Test func idleActionIntervalWithinBounds() {
        var s = IdleScheduler(seed: 9)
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
        #expect(outs.contains { $0.startedAction != nil })
    }

    @Test func strokeGivesPettingAndPurr() {
        let b = brain()
        let xs: [CGFloat] = [100, 110, 100, 110, 100]
        for (i, x) in xs.enumerated() {
            b.pointer(canvasPoint: CGPoint(x: x, y: 60), overCat: true, at: 5 + Double(i) * 0.2)
        }
        let out = b.tick(at: 6)
        #expect(out.mood == .petting)
        #expect(out.purring)
    }

    @Test func secureInputWithRecentKeyboardCoversEyes() {
        let b = brain()
        b.secureInput(true)
        b.activity(secondsSinceAnyInput: 0.5, secondsSinceKeyboard: 0.5, at: 10)
        #expect(b.tick(at: 10).mood == .coveringEyes)
    }

    @Test func secureInputWithQuietKeyboardDoesNotCover() {
        let b = brain()
        b.secureInput(true)
        b.activity(secondsSinceAnyInput: 4, secondsSinceKeyboard: 4, at: 10)
        #expect(b.tick(at: 10).mood != .coveringEyes)
    }

    @Test func asleepBeatsCovering() {
        let b = brain()
        run(b, 0, 130)
        b.secureInput(true)
        b.activity(secondsSinceAnyInput: 300, secondsSinceKeyboard: 300, at: 130.5)
        #expect(b.tick(at: 130.5).mood == .asleep)
        b.activity(secondsSinceAnyInput: 0.2, secondsSinceKeyboard: 0.2, at: 131)
        let out = b.tick(at: 131)
        #expect(out.reactions.contains(.startle))
        #expect(out.mood == .coveringEyes)
    }

    func breakConfig() -> BrainConfig { var c = BrainConfig(); c.breakReminder = 3000; return c }

    @Test func breakNudgeAfterFiftyMinutesContinuous() {
        let b = brain(breakConfig())
        var t = 0.0, nudged = false
        while t <= 3100 {
            if Int(t) % 90 == 0 { b.key(down(.a, at: t)) }
            if b.tick(at: t).mood == .breakNudge { nudged = true; #expect(t >= 3000) }
            t += 1
        }
        #expect(nudged)
    }

    @Test func breakNudgeEndsAfterThirtySeconds() {
        let b = brain(breakConfig())
        var t = 0.0, start: Double?, end: Double?
        while t <= 3200 {
            if Int(t) % 20 == 0 { b.key(down(.a, at: t)) }
            let m = b.tick(at: t).mood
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
            if typing, Int(t) % 90 == 0 { b.key(down(.a, at: t)) }
            if b.tick(at: t).mood == .breakNudge { nudged = true }
            t += 1
        }
        #expect(!nudged)
    }

    @Test func deleteSpreeGivesEarsFlatOnlyWhenReactionsEnabled() {
        for enabled in [true, false] {
            var c = BrainConfig(); c.reactionsEnabled = enabled
            let b = brain(c)
            var reactions: [Reaction] = []
            for i in 0..<6 {
                let t = 1 + Double(i) * 0.3
                b.key(down(.delete, "\u{7f}", at: t))
                reactions += b.tick(at: t + 0.01).reactions
            }
            #expect(reactions.contains(.earsFlat) == enabled)
        }
    }

    @Test func returnGivesEnterTap() {
        let b = brain()
        b.key(down(.return, "\r", at: 1))
        let out = b.tick(at: 1.01)
        #expect(out.reactions.contains(.enterTap))
        #expect(out.pawCommands.contains { if case .press(_, _, _, true, .return) = $0 { return true }; return false })
    }

    @Test func modifierUpReleasesHeldPaw() {
        let b = brain()
        b.key(KeyEvent(kind: .flagsChanged(isDown: true), code: .command, time: 1))
        _ = b.tick(at: 1.01)
        b.key(KeyEvent(kind: .flagsChanged(isDown: false), code: .command, time: 1.2))
        let out = b.tick(at: 1.21)
        #expect(out.pawCommands.contains(.release(.left, code: .command)))
    }

    @Test func pausedMirroringEmitsNoPawCommands() {
        var c = BrainConfig(); c.mirroringPaused = true
        let b = brain(c)
        b.key(down(.q, at: 1))
        #expect(b.tick(at: 1.01).pawCommands.isEmpty)
    }

    @Test func largeTimeJumpGoesStraightToAsleepWithoutActionBurst() {
        let b = brain()
        let first = b.tick(at: 0)
        let second = b.tick(at: 10_000)
        #expect(first.mood == .idle)
        #expect(second.mood == .asleep)
        #expect(second.startedAction == nil)
        let third = b.tick(at: 10_000.5)
        #expect(third.startedAction == nil)
    }

    @Test func oneShotsAreEmittedOnce() {
        let b = brain()
        b.key(down(.return, "\r", at: 1))
        #expect(!b.tick(at: 1.01).pawCommands.isEmpty)
        let again = b.tick(at: 1.02)
        #expect(again.pawCommands.isEmpty)
        #expect(again.reactions.isEmpty)
    }

    @Test func forceWavePlaysWave() {
        let b = brain()
        _ = b.tick(at: 1)
        b.force(.wave)
        #expect(b.tick(at: 1.1).startedAction == .wave)
    }

    @Test func napNowSleepsUntilInput() {
        let b = brain()
        _ = b.tick(at: 1)
        b.napNow()
        #expect(b.tick(at: 1.5).mood == .asleep)
        b.key(down(.a, at: 2))
        #expect(b.tick(at: 2.1).mood == .typing)
    }

    @Test func dragOverridesAndLands() {
        let b = brain()
        b.dragBegan()
        #expect(b.tick(at: 1).mood == .dragged)
        b.dragEnded()
        let out = b.tick(at: 2)
        #expect(out.mood != .dragged)
        #expect(out.reactions.contains(.landing))
    }
}
