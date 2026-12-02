import CoreGraphics
import Foundation

public extension Mode {
    static let dozingAtKeys = Mode("dozingAtKeys")
}

/// Typing on and dozing: the doze cycle says so and the keys are still coming.
public struct DozingNow: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        KeyedRecently().holds(f, at: t) && (f[Doze.self].dozingUntil.map { t < $0 } ?? false)
    }
}

public extension ModeSpec {
    /// Asleep at the keys: eyes shut, head drooping, a small Zzz; the paws keep typing every key (the
    /// key mirror doesn't care about the mood). Typing's sibling (a mode with children can't be
    /// entered), so it repeats typing's activity, gaze and frame-rate traits. Leaving it, the cat
    /// starts awake.
    static let dozingAtKeys = ModeSpec(
        id: .dozingAtKeys, parent: .awake,
        traits: [
            UsesActivities(HoldOffActivities(cancelsCurrent: true)),
            UsesGaze(LookAtLastKey()),
            AnimationLifecycle(clearsActivityClipsOnEnter: true),
            FrameRatePreference.active,
            UsesPose(DozingAtKeysPose()),
            UsesLifecycle(DozingLifecycle()),
            Zzz(after: 2),
            Blinking(false),
            Breathing(scale: 1.2, period: 4.0, sighs: false),
            ShowsFocus(false),
            StatusText(String(localized: "Typing in its sleep")),
        ],
        entries: [Entry(from: [.typing, .dozingAtKeys], when: DozingNow(), rank: .work.above(.typing))])
}

/// Eyes closed, head sunk and tipped, ears relaxed.
public struct DozingAtKeysPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = TypingPose().basePose(PoseContext(layout: ctx.layout, now: ctx.now, inZone: false))
        b.eyeOpen = 0; b.headOffset.dy = 6; b.headTilt = -0.06; b.earL = 0.25; b.earR = 0.25; b.lidTilt = 0.15; b.pupil = 0.6
        return (b, paws)
    }
}

/// Leaving the doze, however it ends, wakes the cycle (1–3 minutes alert). Back to typing, idle,
/// drowsy or picked up, the cat starts awake; into a password field (eyes covered), a break nudge or
/// Nap Now, that mode's own motion plays instead.
public struct DozingLifecycle: ModeLifecycle {
    static let startsAwakeInto: Set<Mode> = [.typing, .idle, .drowsy, .dragged]

    public init() {}
    public var gestures: [Gesture] { [.caughtNapping] }
    public func willExit(to next: Mode, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] {
        let seed = facts.seed
        facts[Doze.self].wake(at: t, seed: seed)
        return Self.startsAwakeInto.contains(next) ? [.gestureFirst(.caughtNapping)] : []
    }
}

public extension Gesture {
    /// Caught napping: eyes snap wide, head jerks up, ears perk, a quick shake and a blink.
    static let caughtNapping = Gesture(name: "caughtNapping", priority: .work, clip: ClipSpec("caughtNapping") { _ in
        Clip(duration: 0.9, keys: [
            ClipKey(0),
            ClipKey(0.08, [.eyeOpen: 0.25, .headY: -3, .earL: -0.4, .earR: -0.4, .pupil: 0.3]),
            ClipKey(0.25, [.eyeOpen: 0.2, .headY: -2, .headTilt: 0.1, .earL: -0.3, .earR: -0.3]),
            ClipKey(0.4, [.eyeOpen: 0.15, .headY: -1.5, .headTilt: -0.1, .earL: -0.2, .earR: -0.2]),
            ClipKey(0.55, [.eyeOpen: 0.1, .headY: -0.8]),
            ClipKey(0.7, [.eyeOpen: -1]),
            ClipKey(0.9),
        ])
    })
}
