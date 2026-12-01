import CoreGraphics

public struct PawPose: Sendable, Equatable {
    /// Paw center (canvas units). Already solved by IK, so always reachable from `shoulder`.
    public var target: CGPoint
    public var shoulder: CGPoint
    /// The elbow from two-bone IK (shoulder → elbow → wrist).
    public var elbow: CGPoint
    /// 0…1, how hard the paw is pressing (renderer squashes the paw).
    public var press: CGFloat = 0

    public init(target: CGPoint, shoulder: CGPoint, elbow: CGPoint, press: CGFloat = 0) {
        self.target = target
        self.shoulder = shoulder
        self.elbow = elbow
        self.press = press
    }
}

/// Everything the renderer needs to draw one frame of the cat. Canvas units and radians.
public struct Pose: Sendable, Equatable {
    public var bodyLean: CGFloat = 0
    public var bodyLift: CGFloat = 0
    /// 0 = sitting tall, 1 = fully curled/squashed.
    public var bodySquash: CGFloat = 0
    /// Breathing phase scaled by amplitude, roughly −1…1.
    public var breath: CGFloat = 0

    public var headOffset: CGVector = .zero
    public var headTilt: CGFloat = 0
    /// Positive = ear rotates outward/back (relaxed, flattened); negative = forward/alert.
    public var earL: CGFloat = 0
    public var earR: CGFloat = 0
    /// 0 closed … 1 open … 1.25 wide.
    public var eyeOpen: CGFloat = 1
    /// 0 slit … 1 round.
    public var pupil: CGFloat = 0.35
    /// −1…1 per axis, where the pupils look.
    public var gaze: CGVector = .zero
    public var mouthOpen: CGFloat = 0
    public var tongue: CGFloat = 0
    /// Positive = whiskers pulled back.
    public var whiskers: CGFloat = 0
    /// Upper-lid tilt: positive drops the outer corners (sleepy), negative raises them (focused).
    public var lidTilt: CGFloat = 0
    /// Lower lids rising into a content "^ ^" squint, 0…1.
    public var eyeSmile: CGFloat = 0
    /// Paw size multiplier (cover-eyes, big stretch toward the viewer).
    public var pawScale: CGFloat = 1

    public var pawL: PawPose
    public var pawR: PawPose
    public var shoulderLift: CGFloat = 0

    public var tailBase: CGFloat = 0.05
    public var tailCurl: CGFloat = -3.0
    public var tailAngles: [CGFloat] = []

    /// 0…1: tail root tucked against the hip (sleep), so the tail reads as attached.
    public var tailTuck: CGFloat = 0

    public var zzz = false
    /// Objects beside the cat this frame (see `PropsLayer`).
    public var props: [PropPose] = []
    public var coverEyes: CGFloat = 0
    /// 0…1: the cat ducks down behind the keyboard (1 = out of sight).
    public var duck: CGFloat = 0

    public init(layout: CatLayout = .standard) {
        pawL = PawPose(target: layout.restPawL, shoulder: layout.shoulderL, elbow: layout.shoulderL)
        pawR = PawPose(target: layout.restPawR, shoulder: layout.shoulderR, elbow: layout.shoulderR)
    }

    public static let sitting = Pose()

    public func paw(_ p: Paw) -> PawPose { p == .left ? pawL : pawR }

    /// Scalar channels that blend linearly.
    nonisolated(unsafe) static let scalarChannels: [WritableKeyPath<Pose, CGFloat>] = [
        \.bodyLean, \.bodyLift, \.bodySquash, \.breath,
        \.headOffset.dx, \.headOffset.dy, \.headTilt, \.earL, \.earR,
        \.eyeOpen, \.pupil, \.gaze.dx, \.gaze.dy, \.mouthOpen, \.tongue, \.whiskers, \.lidTilt, \.eyeSmile, \.pawScale,
        \.shoulderLift, \.tailBase, \.tailCurl, \.coverEyes, \.tailTuck, \.duck,
    ]

    public static func lerp(_ a: Pose, _ b: Pose, _ t: CGFloat) -> Pose {
        var out = a
        for k in scalarChannels { out[keyPath: k] = CatKit.lerp(a[keyPath: k], b[keyPath: k], t) }
        func mix(_ x: PawPose, _ y: PawPose) -> PawPose {
            PawPose(target: .lerp(x.target, y.target, t), shoulder: .lerp(x.shoulder, y.shoulder, t),
                    elbow: .lerp(x.elbow, y.elbow, t), press: CatKit.lerp(x.press, y.press, t))
        }
        out.pawL = mix(a.pawL, b.pawL)
        out.pawR = mix(a.pawR, b.pawR)
        if a.tailAngles.count == b.tailAngles.count {
            out.tailAngles = zip(a.tailAngles, b.tailAngles).map { CatKit.lerp($0, $1, t) }
        } else {
            out.tailAngles = t < 0.5 ? a.tailAngles : b.tailAngles
        }
        out.zzz = t < 0.5 ? a.zzz : b.zzz
        out.props = t < 0.5 ? a.props : b.props
        return out
    }
}
