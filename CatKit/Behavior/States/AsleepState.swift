import CoreGraphics
import Foundation

public extension StateSpec {
    /// Curled up asleep, after a long idle or on request (Nap Now).
    static let asleep = StateSpec(
        id: .asleep, parent: .cat,
        lifecycle: AsleepLifecycle(),
        pose: AsleepPose(),
        life: LifeProfile(breathScale: 1.25, breathPeriod: 4.3, sleepDetails: true, blinks: false,
                          eyeHalfLife: 0.25, bodyHalfLife: 0.35, freePawHalfLife: 0.25, tailSway: 0.04,
                          zzzAfter: 1.2, anticipatesGrab: false),
        animation: AnimationLifecycle(clearsIdleClipsOnEnter: true, clipOnEnter: .settleToSleep),
        frameRate: .sleeping,
        statusText: String(localized: "Napping"))
}

/// Falling asleep lets go of every key and ends the current action; waking shows a startle (if a
/// key woke it) or a gentle wake, and reschedules idle actions. A forced action other than the wave
/// wakes the cat to idle without a wake reaction.
public struct AsleepLifecycle: StateLifecycle {
    public init() {}

    public func didEnter(from previous: CatMood, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] {
        facts.asleepSince = t
        return [.cancelCurrentAction, .releaseAllHolds]
    }

    public func willExit(to next: CatMood, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] {
        let since = facts.asleepSince ?? t
        let woken: Reaction = facts.lastKeyAt > since || facts.lastKeyboardAt > since ? .startle : .gentleWake
        facts.asleepSince = nil
        return [.reactFirst(woken), .rescheduleIdleActions]
    }

    public func redirect(forced action: IdleAction, _ facts: inout BrainFacts) -> CatMood? {
        guard action != .wave else { return nil }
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
