import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct BehaviorStrategyTests {
    func facts(_ change: (inout BrainFacts) -> Void = { _ in }) -> BrainFacts {
        var f = BrainFacts(config: BrainConfig(), start: 0)
        change(&f)
        return f
    }

    // MARK: Transitions

    @Test func standardTableOrder() {
        let table = CatBehaviorTree.standard.transitions
        #expect(table.map(\.to) == [.dragged, .asleep, .coveringEyes, .petting, .breakNudge, .typing, .asleep, .drowsy, .idle])
        #expect(table[1].from == [.asleep])
        #expect(table.enumerated().allSatisfy { i, t in i == 1 || t.from == [.cat] })
    }

    @Test func sleepDueClearsAnExpiredNapRequest() {
        var f = facts { $0.napAt = 5; $0.lastKeyAt = 6 }
        #expect(!SleepDue().holds(&f, at: 7))
        #expect(f.napAt == nil)
        var napping = facts { $0.napAt = 5 }
        #expect(SleepDue().holds(&napping, at: 7))
        #expect(napping.napAt == 5)
    }

    @Test func sleepDueHonoursBedtimeScaling() {
        var f = facts { $0.bedtime = true }
        #expect(!SleepDue().holds(&f, at: 59.9))
        #expect(SleepDue().holds(&f, at: 60))
        var awake = facts()
        #expect(!SleepDue().holds(&awake, at: 119.9))
        #expect(SleepDue().holds(&awake, at: 120))
    }

    @Test func drowsyDelayIsCappedAtSixtySeconds() {
        var f = facts { $0.config.sleepDelay = 300 }
        #expect(!IdleBeyondDrowsyDelay().holds(&f, at: 59.9))
        #expect(IdleBeyondDrowsyDelay().holds(&f, at: 60))
        var short = facts { $0.config.sleepDelay = 40; $0.bedtime = true }
        #expect(!IdleBeyondDrowsyDelay().holds(&short, at: 9.9))
        #expect(IdleBeyondDrowsyDelay().holds(&short, at: 10))
    }

    @Test func breakDueMatchesBreakReminder() {
        var f = facts { $0.config.breakReminder = 3; $0.breaks.sessionStart = 0; $0.lastKeyAt = 3.5 }
        #expect(BreakDue().holds(&f, at: 3.5))
        #expect(BreakDue().holds(&f, at: 20))
        #expect(!BreakDue().holds(&f, at: 40))
        #expect(f.breaks.sessionStart == nil && f.breaks.nudgeStart == nil)
        var off = facts { $0.breaks.sessionStart = 0; $0.lastKeyAt = 3.5 }
        #expect(!BreakDue().holds(&off, at: 3.5))
    }

    @Test func simpleGuardsReadTheirFacts() {
        var f = facts { $0.dragged = true; $0.secureOn = true; $0.lastKeyboardAt = 1; $0.pettingUntil = 2; $0.lastKeyAt = 1 }
        #expect(IsDragged().holds(&f, at: 1))
        #expect(SecureInputWatched().holds(&f, at: 3.9) && !SecureInputWatched().holds(&f, at: 4))
        #expect(StrokeLingers().holds(&f, at: 1.9) && !StrokeLingers().holds(&f, at: 2))
        #expect(KeyedRecently().holds(&f, at: 2.4) && !KeyedRecently().holds(&f, at: 2.5))
        #expect(Always().holds(&f, at: 0))
    }

    // MARK: Brain strategies

    @Test func asleepEntryCancelsAndReleases() {
        var f = facts()
        #expect(AsleepLifecycle().didEnter(from: .drowsy, &f, at: 9) == [.cancelCurrentAction, .releaseAllHolds])
        #expect(f.asleepSince == 9)
    }

    @Test func asleepExitChoosesStartleAfterAKey() {
        var f = facts { $0.asleepSince = 10; $0.lastKeyAt = 12 }
        #expect(AsleepLifecycle().willExit(to: .typing, &f, at: 13) == [.reactFirst(.startle), .rescheduleIdleActions])
        #expect(f.asleepSince == nil)
    }

    @Test func asleepExitIsGentleWithoutKeys() {
        var f = facts { $0.asleepSince = 10; $0.lastKeyAt = 2 }
        #expect(AsleepLifecycle().willExit(to: .idle, &f, at: 13) == [.reactFirst(.gentleWake), .rescheduleIdleActions])
    }

    @Test func forcedNonWaveWakesToIdle() {
        var f = facts { $0.asleepSince = 3 }
        #expect(AsleepLifecycle().redirect(forced: .wave, &f) == nil)
        #expect(f.asleepSince == 3)
        #expect(AsleepLifecycle().redirect(forced: .groom, &f) == .idle)
        #expect(f.asleepSince == nil)
        var g = facts()
        #expect(NoLifecycle().redirect(forced: .groom, &g) == nil)
    }

    @Test func spontaneousIdleActionsRespectTheClock() throws {
        var clock = IdleClock(nextActionAt: 5)
        var scheduler = IdleScheduler(seed: 1)
        let s = SpontaneousIdleActions(alwaysSleepy: false)
        #expect(s.tick(&clock, scheduler: &scheduler, facts: facts(), at: 4) == nil)
        let a = try #require(s.tick(&clock, scheduler: &scheduler, facts: facts(), at: 5))
        #expect(clock.actionUntil == 5 + a.duration)
        #expect(clock.nextActionAt > clock.actionUntil)
        #expect(s.tick(&clock, scheduler: &scheduler, facts: facts(), at: 5.1) == nil) // still playing
    }

    @Test func holdOffPushesNextActionOut() {
        var clock = IdleClock(nextActionAt: 2)
        var scheduler = IdleScheduler(seed: 1)
        #expect(HoldOffIdleActions(cancelsCurrent: true).tick(&clock, scheduler: &scheduler, facts: facts(), at: 3) == nil)
        #expect(clock.nextActionAt == 7)
        clock.nextActionAt = 10
        _ = HoldOffIdleActions(cancelsCurrent: false).tick(&clock, scheduler: &scheduler, facts: facts(), at: 3)
        #expect(clock.nextActionAt == 10)
        clock.nextActionAt = 2
        #expect(PausedIdleActions().tick(&clock, scheduler: &scheduler, facts: facts(), at: 3) == nil)
        #expect(clock.nextActionAt == 2)
    }

    static func describe(_ s: any IdleActionStrategy) -> String {
        switch s {
        case let h as HoldOffIdleActions: h.cancelsCurrent ? "holdOff+cancel" : "holdOff"
        case let p as SpontaneousIdleActions: p.alwaysSleepy ? "spontaneous+sleepy" : "spontaneous"
        case is PausedIdleActions: "paused"
        default: "\(type(of: s))"
        }
    }

    @Test func resolvedBrainStrategiesMatchToday() {
        let tree = CatBehaviorTree.standard
        let expected: [(CatMood, gaze: any GazeStrategy.Type, idle: String, purrs: Bool, focus: Bool, lifecycle: any StateLifecycle.Type)] = [
            (.typing, LookAtLastKey.self, "holdOff+cancel", false, true, NoLifecycle.self),
            (.idle, FollowPointer.self, "spontaneous", false, false, NoLifecycle.self),
            (.drowsy, FollowPointer.self, "spontaneous+sleepy", false, false, NoLifecycle.self),
            (.asleep, LookNowhere.self, "holdOff", false, false, AsleepLifecycle.self),
            (.petting, LookAtUser.self, "paused", true, false, NoLifecycle.self),
            (.coveringEyes, LookNowhere.self, "holdOff+cancel", false, false, NoLifecycle.self),
            (.breakNudge, LookAtUser.self, "holdOff", false, false, NoLifecycle.self),
            (.dragged, LookNowhere.self, "holdOff+cancel", false, false, NoLifecycle.self),
        ]
        for e in expected {
            let r = tree.resolved(e.0)
            #expect(type(of: r.gaze) == e.gaze, "\(e.0) gaze")
            #expect(Self.describe(r.idleActions) == e.idle, "\(e.0) idle actions")
            #expect(r.idleActions.cancelsCurrentAction == e.idle.hasSuffix("+cancel"), "\(e.0) cancels")
            #expect(r.purrs == e.purrs && r.showsFocus == e.focus, "\(e.0) flags")
            #expect(type(of: r.lifecycle) == e.lifecycle, "\(e.0) lifecycle")
        }
    }

    // MARK: Same-tick interactions (Review Focus 1)

    @Test func fallAsleepAndForcedWaveSameTick() {
        var config = BrainConfig()
        config.sleepDelay = 6
        let brain = CatBrain(geometry: .make(.ansi), config: config, seed: 42, start: 0)
        brain.key(KeyEvent(kind: .flagsChanged(isDown: true), code: .leftShift, modifiers: [.shift], time: 0))
        brain.force(.wave)
        let out = brain.tick(at: 6.0)
        #expect(out.mood == .asleep)
        #expect(out.startedAction == .wave)
        #expect(out.pawCommands.contains { if case .release(_, code: .leftShift) = $0 { true } else { false } })
        #expect(!out.reactions.contains(.startle) && !out.reactions.contains(.gentleWake))
    }

    @Test func forcedActionWhileNappingWakesToIdleWithoutReaction() {
        let brain = CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 42, start: 0)
        brain.napNow(at: 1)
        #expect(brain.tick(at: 1).mood == .asleep)
        #expect(brain.tick(at: 2).mood == .asleep)
        brain.force(.groom)
        let out = brain.tick(at: 2.1)
        #expect(out.mood == .idle)
        #expect(out.startedAction == .groom)
        #expect(out.reactions.isEmpty)
    }
}
