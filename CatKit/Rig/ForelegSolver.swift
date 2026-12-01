import CoreGraphics

/// Bone lengths of a foreleg in canvas units. The forearm is its full, un-foreshortened length
/// (the illustrator draws it straight); near the body it is shortened to show it receding in depth.
public struct ForelegRig: Sendable, Equatable {
    public var upper: CGFloat
    public var forearm: CGFloat
    public var wristToPaw: CGFloat
    public var minForeshorten: CGFloat = 0.55
    public var maxStretch: CGFloat = 1.12

    public init(upper: CGFloat, forearm: CGFloat, wristToPaw: CGFloat, minForeshorten: CGFloat = 0.55, maxStretch: CGFloat = 1.12) {
        self.upper = upper
        self.forearm = forearm
        self.wristToPaw = wristToPaw
        self.minForeshorten = minForeshorten
        self.maxStretch = maxStretch
    }

    public static let standard = ForelegRig(upper: 14, forearm: 30, wristToPaw: 5)

    /// The farthest a paw centre can be from the shoulder.
    public var maxReach: CGFloat { (upper + forearm) * maxStretch + wristToPaw }
}

public struct ForelegSolution: Sendable, Equatable {
    public var elbow: CGPoint
    public var wrist: CGPoint
    public var paw: CGPoint
    /// 0.55…1: how much of the forearm's full length is visible (1 = reaching out, fully seen).
    public var forearmScale: CGFloat
}

/// Shoulder → elbow → wrist → paw. The wrist sits `wristToPaw` behind the paw along the reach; the
/// forearm shortens with depth; two-bone IK bends the elbow outward.
public enum ForelegSolver {
    public static func solve(shoulder: CGPoint, paw: CGPoint, side: Paw, rig: ForelegRig) -> ForelegSolution {
        var dir = (paw - shoulder).normalized
        if dir == .zero { dir = CGPoint(x: 0, y: 1) }
        let wristTarget = paw - dir * rig.wristToPaw
        let d = wristTarget.distance(to: shoulder)
        let scale = clamp((d - rig.upper) / rig.forearm, rig.minForeshorten, 1)
        let lower = rig.forearm * scale
        let ik = TwoBoneIK.solve(shoulder: shoulder, target: wristTarget, upper: rig.upper, lower: lower,
                                 bendOutward: side == .left ? .left : .right, maxStretch: rig.maxStretch)
        let wrist = ik.paw
        let pawOut = wrist + (wrist - shoulder).normalized * rig.wristToPaw
        return ForelegSolution(elbow: ik.elbow, wrist: wrist, paw: ik.stretch > 1 || wrist.distance(to: wristTarget) > 1e-6 ? pawOut : paw,
                               forearmScale: scale)
    }
}
