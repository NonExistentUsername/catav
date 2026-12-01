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

    // MARK: Animator strategies

    /// Today's `basePose()` values, written out per leaf (now = 1.25 s).
    static func expectedPose(_ mood: CatMood, inZone: Bool = false) -> (Pose, [Paw: CGPoint]) {
        let l = CatLayout.standard
        var b = Pose(layout: l)
        var paws: [Paw: CGPoint] = [.left: l.restPawL, .right: l.restPawR]
        switch mood.name {
        case "typing":
            b.earL = -0.08; b.earR = -0.08; b.pupil = 0.4; b.headOffset.dy = 1
            if inZone { b.earL = -0.2; b.earR = -0.2; b.pupil = 0.18; b.whiskers = -0.1; b.lidTilt = -0.08; b.eyeOpen = 0.9 }
        case "drowsy":
            b.eyeOpen = 0.55; b.lidTilt = 0.18; b.headOffset.dy = 2.5; b.earL = 0.15; b.earR = 0.15; b.pupil = 0.55
        case "asleep":
            b.eyeOpen = 0; b.headOffset.dy = 13; b.headTilt = -0.12; b.bodySquash = 0.3; b.bodyLift = 2
            b.earL = 0.32; b.earR = 0.28; b.tailBase = -0.55; b.tailCurl = 0.7; b.pupil = 0.6; b.tailTuck = 1
            paws = [.left: l.restPawL + CGPoint(x: 6, y: -1), .right: l.restPawR + CGPoint(x: -6, y: 0)]
        case "petting":
            b.eyeOpen = 0.3; b.eyeSmile = 0.8; b.earL = 0.12; b.earR = 0.12; b.pupil = 0.7; b.headTilt = 0.08
        case "coveringEyes":
            b.eyeOpen = 0; b.headOffset.dy = 5; b.shoulderLift = -8; b.coverEyes = 1; b.earL = 0.38; b.earR = 0.38
            b.whiskers = 0.2; b.pawScale = 1.25
            b.headTilt = 0.03 * CGFloat(sin(2 * .pi * 1.25 / 5))
            paws = [.left: l.eyeL + CGPoint(x: 1, y: 5), .right: l.eyeR + CGPoint(x: -1, y: 5)]
        case "breakNudge":
            b.eyeOpen = 1.12; b.pupil = 0.85; b.earL = -0.15; b.earR = -0.15
        case "dragged":
            b.eyeOpen = 1.2; b.pupil = 0.95; b.earL = 0.35; b.earR = 0.35; b.bodyLift = -3
            b.tailBase = 1.45; b.tailCurl = 0.3; b.whiskers = 0.2
            paws = [.left: l.shoulderL + CGPoint(x: -3, y: 24), .right: l.shoulderR + CGPoint(x: 3, y: 24)]
        default: break
        }
        return (b, paws)
    }

    static let leaves: [CatMood] = [.typing, .idle, .drowsy, .asleep, .petting, .coveringEyes, .breakNudge, .dragged]

    @Test func posesMatchTodayForEveryLeaf() {
        for zone in [false, true] {
            for leaf in Self.leaves {
                let ctx = PoseContext(layout: .standard, now: 1.25, inZone: zone)
                let got = CatBehaviorTree.standard.resolved(leaf).pose.basePose(ctx)
                let want = Self.expectedPose(leaf, inZone: zone)
                #expect(got.pose == want.0, "\(leaf) pose (inZone \(zone))")
                #expect(got.paws == want.1, "\(leaf) paws")
            }
        }
        let zone = CatBehaviorTree.standard.resolved(.typing).pose.basePose(PoseContext(layout: .standard, now: 0, inZone: true)).pose
        #expect(zone.pupil == 0.18 && zone.eyeOpen == 0.9)
    }

    @Test func lifeProfilesMatchToday() {
        let tree = CatBehaviorTree.standard
        #expect(tree.resolved(.asleep).life == LifeProfile(
            breathScale: 1.25, breathPeriod: 4.3, sleepDetails: true, blinks: false, eyeHalfLife: 0.25, bodyHalfLife: 0.35,
            freePawHalfLife: 0.25, tailSway: 0.04, zzzAfter: 1.2, anticipatesGrab: false))
        #expect(tree.resolved(.petting).life == LifeProfile(breathScale: 1.3, purrTremble: true, kneadAfter: 2.5))
        #expect(tree.resolved(.coveringEyes).life == LifeProfile(blinks: false))
        #expect(tree.resolved(.dragged).life == LifeProfile(anticipatesGrab: false))
        for leaf in [CatMood.idle, .typing, .drowsy, .breakNudge] { #expect(tree.resolved(leaf).life == LifeProfile(), "\(leaf)") }
    }

    @Test func animationLifecyclesMatchToday() {
        let tree = CatBehaviorTree.standard
        for leaf in [CatMood.typing, .coveringEyes, .dragged] {
            #expect(tree.resolved(leaf).animation == AnimationLifecycle(clearsIdleClipsOnEnter: true), "\(leaf)")
        }
        #expect(tree.resolved(.asleep).animation == AnimationLifecycle(clearsIdleClipsOnEnter: true, clipOnEnter: .settleToSleep))
        #expect(tree.resolved(.breakNudge).animation == AnimationLifecycle(clearsIdleClipsOnEnter: true, clipOnEnter: .bigStretch))
        #expect(tree.resolved(.petting).animation == AnimationLifecycle(clipsClearedOnExit: [.knead]))
        for leaf in [CatMood.idle, .drowsy] { #expect(tree.resolved(leaf).animation == AnimationLifecycle(), "\(leaf)") }
    }

    // MARK: View and menu

    @Test func frameRatesMatchToday() {
        let tree = CatBehaviorTree.standard
        let expected: [CatMood: FrameRatePreference] = [
            .asleep: FrameRatePreference(minimum: 8, maximum: 12, preferred: 10),
            .typing: FrameRatePreference(minimum: 30, maximum: 60, preferred: 60),
            .petting: FrameRatePreference(minimum: 30, maximum: 60, preferred: 60),
            .dragged: FrameRatePreference(minimum: 30, maximum: 60, preferred: 60),
            .coveringEyes: FrameRatePreference(minimum: 30, maximum: 60, preferred: 60),
            .idle: FrameRatePreference(minimum: 20, maximum: 60, preferred: 30),
            .drowsy: FrameRatePreference(minimum: 20, maximum: 60, preferred: 30),
            .breakNudge: FrameRatePreference(minimum: 20, maximum: 60, preferred: 30),
        ]
        for (leaf, rate) in expected { #expect(tree.resolved(leaf).frameRate == rate, "\(leaf)") }
    }

    @Test func statusTextsMatchToday() {
        let tree = CatBehaviorTree.standard
        let expected: [CatMood: String] = [
            .typing: "Typing with you", .idle: "Keeping you company", .drowsy: "Getting sleepy", .asleep: "Napping",
            .petting: "Purring", .coveringEyes: "Not looking", .breakNudge: "Time for a stretch", .dragged: "Being carried",
        ]
        for (leaf, text) in expected { #expect(tree.resolved(leaf).statusText == text, "\(leaf)") }
    }
}
