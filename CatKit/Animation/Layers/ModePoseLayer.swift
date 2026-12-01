import CoreGraphics
import Foundation

/// How fast the pose springs follow their targets.
public struct Smoothing: Trait, Equatable {
    public var eyeHalfLife: CGFloat
    public var bodyHalfLife: CGFloat
    public init(eyeHalfLife: CGFloat = 0.07, bodyHalfLife: CGFloat = 0.14) {
        self.eyeHalfLife = eyeHalfLife
        self.bodyHalfLife = bodyHalfLife
    }
    public static var standard: Smoothing { Smoothing() }
}

/// Ears perk and eyes widen while ⌥ is held over the cat.
public struct AnticipatesGrab: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: AnticipatesGrab { AnticipatesGrab(true) }
}

/// The mode's resting pose, smoothed by springs; also where free paws rest (`frame.restPaws`).
struct ModePoseLayer: AnimationLayer {
    nonisolated(unsafe) private static let smoothedChannels: [WritableKeyPath<Pose, CGFloat>] = Pose.scalarChannels.filter {
        $0 != \Pose.breath && $0 != \Pose.gaze.dx && $0 != \Pose.gaze.dy
    }

    private var smooth: [Spring]
    private var pose = UsesPose.standard
    private var smoothing = Smoothing.standard
    private var anticipatesGrab = AnticipatesGrab.standard

    init(layout: CatLayout) {
        let base = Pose(layout: layout)
        smooth = Self.smoothedChannels.map { Spring(value: base[keyPath: $0], halfLife: 0.14) }
    }

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        pose = mode[UsesPose.self]
        smoothing = mode[Smoothing.self]
        anticipatesGrab = mode[AnticipatesGrab.self]
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        var (base, freePaws) = pose.strategy.basePose(PoseContext(layout: ctx.layout, now: ctx.now, inZone: ctx.inZone))
        if ctx.anticipatingGrab, anticipatesGrab.on {
            base.earL -= 0.3; base.earR -= 0.3; base.eyeOpen = max(base.eyeOpen, 1.1); base.pupil = max(base.pupil, 0.7)
        }
        for (i, k) in Self.smoothedChannels.enumerated() {
            let isEye = k == \Pose.eyeOpen || k == \Pose.pupil
            smooth[i].halfLife = isEye ? smoothing.eyeHalfLife : smoothing.bodyHalfLife
            smooth[i].target = base[keyPath: k]
            smooth[i].step(ctx.dt)
            frame.pose[keyPath: k] = smooth[i].value
        }
        frame.restPaws = freePaws
    }
}
