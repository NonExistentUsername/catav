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
        let table = BehaviorCatalog.standard.modes.transitions
        let targets: [Mode] = [.dragged, .asleep, .coveringEyes, .asleep, .petting, .breakNudge, .dozingAtKeys, .typing, .newYearsEve,
                               .watchingVideo, .routine, .asleep, .batteryFlat, .listeningWithHeadphones, .listening, .drowsy,
                               .batteryLow, .idle]
        #expect(table.map(\.to) == targets)
        #expect(table[1].from == [.asleep])
        #expect(table[6].from == [.typing, .dozingAtKeys])
        #expect(table.enumerated().allSatisfy { i, t in i == 1 || i == 6 || t.from == [.cat] })
        // Ranked: each in its band, numbered by the tree (the order above is what matters).
        let bands: [Priority] = [.physical, .safety, .safety, .command, .attention, .wellbeing, .work, .work,
                                 .rest, .rest, .rest, .rest, .ambient, .ambient, .ambient, .ambient, .ambient, .fallback]
        #expect(table.map { $0.rank?.band } == bands)
        #expect(zip(table, table.dropFirst()).allSatisfy { $0.priority > $1.priority })
    }

    @Test func napBeatsABreakNudge() {
        let cat = TestCat(config: GoldenScenarios.config { $0.breakReminder = 3 })
        cat.type(String(repeating: "a", count: 12), from: 0.5, every: 0.5)
        cat.run(until: 7)
        #expect(cat.mode == .breakNudge)
        cat.nap(at: 7.5)
        cat.run(until: 8)
        #expect(cat.mode == .asleep)
    }

    @Test func requestsTickExpiresANapAfterAKey() {
        var f = facts { $0.napAt = 5; $0.lastKeyAt = 6 }
        RequestsProjection().tick(&f, at: 7)
        #expect(f.napAt == nil)
        #expect(!SleepDue().holds(f, at: 7))
        var napping = facts { $0.napAt = 5 }
        RequestsProjection().tick(&napping, at: 7)
        #expect(napping.napAt == 5)
        #expect(SleepDue().holds(napping, at: 7))
    }

    @Test func conditionsArePure() {
        let f = facts { $0.napAt = 1; $0.dragged = true; $0.lastKeyAt = 0.5 }
        for t in BehaviorCatalog.standard.modes.transitions {
            #expect(t.when.holds(f, at: 3) == t.when.holds(f, at: 3))
        }
    }

    @Test func sleepDueHonoursBedtimeScaling() {
        let f = facts { $0.bedtime = true }
        #expect(!SleepDue().holds(f, at: 59.9))
        #expect(SleepDue().holds(f, at: 60))
        let awake = facts()
        #expect(!SleepDue().holds(awake, at: 119.9))
        #expect(SleepDue().holds(awake, at: 120))
    }

    @Test func drowsyDelayIsCappedAtSixtySeconds() {
        let f = facts { $0.config.sleepDelay = 300 }
        #expect(!IdleBeyondDrowsyDelay().holds(f, at: 59.9))
        #expect(IdleBeyondDrowsyDelay().holds(f, at: 60))
        let short = facts { $0.config.sleepDelay = 40; $0.bedtime = true }
        #expect(!IdleBeyondDrowsyDelay().holds(short, at: 9.9))
        #expect(IdleBeyondDrowsyDelay().holds(short, at: 10))
    }

    @Test func breakDueFollowsTheKeyboardTick() {
        var f = facts { $0.config.breakReminder = 3; $0.breaks.sessionStart = 0; $0.lastKeyAt = 3.5 }
        KeyboardProjection().tick(&f, at: 3.5)
        #expect(BreakDue().holds(f, at: 3.5))
        KeyboardProjection().tick(&f, at: 20)
        #expect(BreakDue().holds(f, at: 20))
        KeyboardProjection().tick(&f, at: 40)
        #expect(!BreakDue().holds(f, at: 40))
        #expect(f.breaks.sessionStart == nil && f.breaks.nudgeStart == nil)
        var off = facts { $0.breaks.sessionStart = 0; $0.lastKeyAt = 3.5 }
        KeyboardProjection().tick(&off, at: 3.5)
        #expect(!BreakDue().holds(off, at: 3.5))
    }

    @Test func simpleGuardsReadTheirFacts() {
        let f = facts { $0.dragged = true; $0.secureOn = true; $0.lastKeyboardAt = 1; $0.pettingUntil = 2; $0.lastKeyAt = 1 }
        #expect(IsDragged().holds(f, at: 1))
        #expect(SecureInputWatched().holds(f, at: 3.9) && !SecureInputWatched().holds(f, at: 4))
        #expect(StrokeLingers().holds(f, at: 1.9) && !StrokeLingers().holds(f, at: 2))
        #expect(KeyedRecently().holds(f, at: 2.4) && !KeyedRecently().holds(f, at: 2.5))
        #expect(Always().holds(f, at: 0))
    }

    // MARK: Brain strategies

    @Test func asleepEntryCancelsAndReleases() {
        var f = facts()
        #expect(AsleepLifecycle().didEnter(from: .drowsy, &f, at: 9) == [.cancelCurrentActivity, .releaseAllHolds])
        #expect(f.asleepSince == 9)
    }

    @Test func asleepExitChoosesStartleAfterAKey() {
        var f = facts { $0.asleepSince = 10; $0.lastKeyAt = 12 }
        #expect(AsleepLifecycle().willExit(to: .typing, &f, at: 13) == [.gestureFirst(.startle), .rescheduleActivities])
        #expect(f.asleepSince == nil)
    }

    @Test func asleepExitIsGentleWithoutKeys() {
        var f = facts { $0.asleepSince = 10; $0.lastKeyAt = 2 }
        #expect(AsleepLifecycle().willExit(to: .idle, &f, at: 13) == [.gestureFirst(.gentleWake), .rescheduleActivities])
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
        var clock = ActivityClock(nextActivityAt: 5)
        var picker = ActivityPicker(seed: 1)
        let s = SpontaneousActivities(alwaysSleepy: false)
        var f = facts()
        let early = s.tick(&clock, picker: &picker, facts: f, at: 4)
        #expect(early == nil)
        let a = try #require(s.tick(&clock, picker: &picker, facts: f, at: 5))
        #expect(clock.activityUntil == 5 + a.duration)
        #expect(clock.nextActivityAt > clock.activityUntil)
        let again = s.tick(&clock, picker: &picker, facts: f, at: 5.1)
        #expect(again == nil) // still playing
    }

    @Test func holdOffPushesNextActionOut() {
        var clock = ActivityClock(nextActivityAt: 2)
        var picker = ActivityPicker(seed: 1)
        var f = facts()
        let held = HoldOffActivities(cancelsCurrent: true).tick(&clock, picker: &picker, facts: f, at: 3)
        #expect(held == nil)
        #expect(clock.nextActivityAt == 7)
        clock.nextActivityAt = 10
        _ = HoldOffActivities(cancelsCurrent: false).tick(&clock, picker: &picker, facts: f, at: 3)
        #expect(clock.nextActivityAt == 10)
        clock.nextActivityAt = 2
        let paused = PausedActivities().tick(&clock, picker: &picker, facts: f, at: 3)
        #expect(paused == nil)
        #expect(clock.nextActivityAt == 2)
    }

    static func describe(_ s: any ActivityStrategy) -> String {
        switch s {
        case let h as HoldOffActivities: h.cancelsCurrent ? "holdOff+cancel" : "holdOff"
        case let p as SpontaneousActivities: p.alwaysSleepy ? "spontaneous+sleepy" : "spontaneous"
        case is PausedActivities: "paused"
        default: "\(type(of: s))"
        }
    }

    @Test func resolvedBrainStrategiesMatchToday() {
        let tree = BehaviorCatalog.standard.modes
        let expected: [(Mode, gaze: any GazeStrategy.Type, idle: String, purrs: Bool, focus: Bool, lifecycle: any ModeLifecycle.Type)] = [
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
            #expect(type(of: r[UsesGaze.self].strategy) == e.gaze, "\(e.0) gaze")
            #expect(Self.describe(r[UsesActivities.self].strategy) == e.idle, "\(e.0) idle actions")
            #expect(r[UsesActivities.self].strategy.cancelsCurrentActivity == e.idle.hasSuffix("+cancel"), "\(e.0) cancels")
            #expect(r[Purrs.self].on == e.purrs && r[ShowsFocus.self].on == e.focus, "\(e.0) flags")
            #expect(type(of: r[UsesLifecycle.self].strategy) == e.lifecycle, "\(e.0) lifecycle")
        }
    }

    // MARK: Same-tick interactions (Review Focus 1)

    @Test func fallAsleepAndForcedWaveSameTick() {
        var config = BrainConfig()
        config.sleepDelay = 6
        let brain = CatBrain(geometry: .make(.ansi), config: config, seed: 42, start: 0)
        brain.receive(KeyInput(kind: .flagsChanged(isDown: true), code: .leftShift, modifiers: [.shift]), at: 0)
        brain.receive(ActivityRequested(activity: .wave), at: 0)
        let out = brain.tick(at: 6.0)
        #expect(out.mode == .asleep)
        #expect(out.startedActivity == .wave)
        #expect(out.pawCommands.contains { if case .release(_, code: .leftShift) = $0 { true } else { false } })
        #expect(!out.gestures.contains(.startle) && !out.gestures.contains(.gentleWake))
    }

    @Test func forcedActionWhileNappingWakesToIdleWithoutReaction() {
        let brain = CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 42, start: 0)
        brain.receive(NapRequested(), at: 1)
        #expect(brain.tick(at: 1).mode == .asleep)
        #expect(brain.tick(at: 2).mode == .asleep)
        brain.receive(ActivityRequested(activity: .groom), at: 2)
        let out = brain.tick(at: 2.1)
        #expect(out.mode == .idle)
        #expect(out.startedActivity == .groom)
        #expect(out.gestures.isEmpty)
    }

    // MARK: Animator strategies

    /// Today's `basePose()` values, written out per leaf (now = 1.25 s).
    static func expectedPose(_ mode: Mode, inZone: Bool = false) -> (Pose, [Paw: CGPoint]) {
        let l = CatLayout.standard
        var b = Pose(layout: l)
        var paws: [Paw: CGPoint] = [.left: l.restPawL, .right: l.restPawR]
        switch mode.name {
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

    static let leaves: [Mode] = [.typing, .idle, .drowsy, .asleep, .petting, .coveringEyes, .breakNudge, .dragged]

    @Test func posesMatchTodayForEveryLeaf() {
        for zone in [false, true] {
            for leaf in Self.leaves {
                let ctx = PoseContext(layout: .standard, now: 1.25, inZone: zone)
                let got = BehaviorCatalog.standard.modes.resolved(leaf)[UsesPose.self].strategy.basePose(ctx)
                let want = Self.expectedPose(leaf, inZone: zone)
                #expect(got.pose == want.0, "\(leaf) pose (inZone \(zone))")
                #expect(got.paws == want.1, "\(leaf) paws")
            }
        }
        let zone = BehaviorCatalog.standard.modes.resolved(.typing)[UsesPose.self].strategy.basePose(PoseContext(layout: .standard, now: 0, inZone: true)).pose
        #expect(zone.pupil == 0.18 && zone.eyeOpen == 0.9)
    }

    @Test func animationLifecyclesMatchToday() {
        let tree = BehaviorCatalog.standard.modes
        for leaf in [Mode.typing, .coveringEyes, .dragged] {
            #expect(tree.resolved(leaf)[AnimationLifecycle.self] == AnimationLifecycle(clearsActivityClipsOnEnter: true), "\(leaf)")
        }
        #expect(tree.resolved(.asleep)[AnimationLifecycle.self] == AnimationLifecycle(clearsActivityClipsOnEnter: true, clipOnEnter: .settleToSleep))
        #expect(tree.resolved(.breakNudge)[AnimationLifecycle.self] == AnimationLifecycle(clearsActivityClipsOnEnter: true, clipOnEnter: .bigStretch))
        #expect(tree.resolved(.petting)[AnimationLifecycle.self] == AnimationLifecycle(clipsClearedOnExit: [.knead]))
        for leaf in [Mode.idle, .drowsy] { #expect(tree.resolved(leaf)[AnimationLifecycle.self] == AnimationLifecycle(), "\(leaf)") }
    }

    // MARK: View and menu

    @Test func frameRatesMatchToday() {
        let tree = BehaviorCatalog.standard.modes
        let expected: [Mode: FrameRatePreference] = [
            .asleep: FrameRatePreference(minimum: 8, maximum: 12, preferred: 10),
            .typing: FrameRatePreference(minimum: 30, maximum: 60, preferred: 60),
            .petting: FrameRatePreference(minimum: 30, maximum: 60, preferred: 60),
            .dragged: FrameRatePreference(minimum: 30, maximum: 60, preferred: 60),
            .coveringEyes: FrameRatePreference(minimum: 30, maximum: 60, preferred: 60),
            .idle: FrameRatePreference(minimum: 20, maximum: 60, preferred: 30),
            .drowsy: FrameRatePreference(minimum: 20, maximum: 60, preferred: 30),
            .breakNudge: FrameRatePreference(minimum: 20, maximum: 60, preferred: 30),
        ]
        for (leaf, rate) in expected { #expect(tree.resolved(leaf)[FrameRatePreference.self] == rate, "\(leaf)") }
    }

    @Test func statusTextsMatchToday() {
        let tree = BehaviorCatalog.standard.modes
        let expected: [Mode: String] = [
            .typing: "Typing with you", .idle: "Keeping you company", .drowsy: "Getting sleepy", .asleep: "Napping",
            .petting: "Purring", .coveringEyes: "Not looking", .breakNudge: "Time for a stretch", .dragged: "Being carried",
        ]
        for (leaf, text) in expected { #expect(tree.resolved(leaf)[StatusText.self].text == text, "\(leaf)") }
    }
}
