import CoreGraphics
import Foundation

public extension ModeSpec {
    /// Curled up asleep, after a long idle or on request (Nap Now).
    static let asleep = ModeSpec(
        id: .asleep, parent: .cat,
        traits: [
            UsesLifecycle(AsleepLifecycle()),
            UsesPose(AsleepPose()),
            Breathing(scale: 1.25, period: 4.3, sighs: true),
            EarFlicks(true),
            Blinking(false),
            Smoothing(eyeHalfLife: 0.25, bodyHalfLife: 0.35),
            FreePaws(halfLife: 0.25),
            TailSway(0.04),
            Zzz(after: 1.2),
            AnticipatesGrab(false),
            AnimationLifecycle(clearsActivityClipsOnEnter: true, clipOnEnter: .settleToSleep),
            FrameRatePreference.sleeping,
            StatusText(String(localized: "Napping")),
        ],
        entries: [
            Entry(from: [.asleep], when: StaysAsleep(), rank: .safety.above(.coveringEyes)),   // stays asleep unless carried or called
            Entry(when: NapInForce(), rank: .command),   // Nap Now beats every mood
            Entry(when: SleepDue(), rank: .rest),
        ])
}

/// Falling asleep lets go of every key and ends the current activity; waking shows a startle (if a
/// key woke it) or a gentle wake, and reschedules activities. A forced activity other than the wave
/// wakes the cat to idle without a wake gesture.
public struct AsleepLifecycle: ModeLifecycle {
    public init() {}
    public var gestures: [Gesture] { [.startle, .gentleWake, .welcomeBack] }

    public func didEnter(from previous: Mode, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] {
        facts.asleepSince = t
        return [.cancelCurrentActivity, .releaseAllHolds]
    }

    public func willExit(to next: Mode, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] {
        let since = facts.asleepSince ?? t
        var woken: Gesture = facts.lastKeyAt > since || facts.lastKeyboardAt > since ? .startle : .gentleWake
        // Back after hours away: a greeting instead of the startle (once per return).
        if facts.config.modules.isOn(.welcomeBack, default: true),
           let r = facts[WelcomeBack.self].greetsOnWaking(asleepSince: since) {
            woken = .welcomeBack
            facts[WelcomeBack.self].greetedAt = r
        }
        facts.asleepSince = nil
        return [.gestureFirst(woken), .rescheduleActivities]
    }

    public func redirect(forced activity: Activity, _ facts: inout BrainFacts) -> Mode? {
        guard activity.wakes else { return nil }
        facts.asleepSince = nil
        return .idle
    }
}

/// Curled up: head down, body low and round, tail tucked, paws together under the chin.
public struct AsleepPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, _) = NeutralPose().basePose(ctx)
        b.eyeOpen = 0; b.headOffset.dy = 13; b.headTilt = -0.12; b.bodySquash = 0.3; b.bodyLift = 2
        b.earL = 0.32; b.earR = 0.28; b.tailBase = -0.55; b.tailCurl = 0.7; b.pupil = 0.6; b.tailTuck = 1
        let l = ctx.layout
        return (b, [.left: l.restPawL + CGPoint(x: 6, y: -1), .right: l.restPawR + CGPoint(x: -6, y: 0)])
    }
}

public extension ClipID {
    static let settleToSleep = ClipID("settleToSleep")
}

public extension ClipSpec {
    /// Circles down into a curl as the cat falls asleep.
    static let settleToSleep = ClipSpec("settleToSleep") { a in
        return Clip(duration: 1.5, keys: [
            ClipKey(0),
            ClipKey(0.4, [.bodyLean: -3, .headTilt: -0.08]),
            ClipKey(0.85, [.bodyLean: 2.5, .headTilt: 0.06, .bodyLift: -1]),
            ClipKey(1.5),
        ])
    }
}
