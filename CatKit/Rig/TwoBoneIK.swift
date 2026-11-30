import CoreGraphics

public struct ArmSolution: Sendable, Equatable {
    public var elbow: CGPoint
    public var paw: CGPoint
    /// 1 when the target is within natural reach; >1 when the limb stretched (cartoon squash & stretch).
    public var stretch: CGFloat
}

/// Analytic two-bone inverse kinematics in a y-down canvas.
public enum TwoBoneIK {
    /// Solves an arm from `shoulder` toward `target`. The elbow bends toward `side`'s outside
    /// (left arms toward −x). Targets beyond reach stretch both bones uniformly up to `maxStretch`.
    public static func solve(shoulder: CGPoint, target: CGPoint, upper: CGFloat, lower: CGFloat,
                             bendOutward side: Side, maxStretch: CGFloat) -> ArmSolution {
        var delta = target - shoulder
        var d = delta.length
        if d < 1e-6 { // degenerate: hang straight down
            delta = CGPoint(x: 0, y: 1)
            d = 1e-6
        }
        let dir = delta.normalized
        let reach = upper + lower

        if d >= reach {
            let stretch = min(d / reach, maxStretch)
            return ArmSolution(elbow: shoulder + dir * (upper * stretch),
                               paw: shoulder + dir * (reach * stretch),
                               stretch: stretch)
        }

        // Too close to fold: clamp to the minimum distance the two bones can make.
        let minReach = abs(upper - lower) + 1e-6
        let dd = max(d, minReach)
        let cosA = clamp((upper * upper + dd * dd - lower * lower) / (2 * upper * dd), -1, 1)
        let a = acos(cosA)
        let normal = CGPoint(x: -dir.y, y: dir.x)
        var sign: CGFloat
        if abs(normal.x) > 1e-6 {
            sign = (side == .left) == (normal.x < 0) ? 1 : -1
        } else {
            sign = normal.y > 0 ? 1 : -1 // horizontal reach: elbow drops
        }
        let elbow = shoulder + dir * (upper * cos(a)) + normal * (upper * sin(a) * sign)
        let paw = shoulder + dir * dd
        return ArmSolution(elbow: elbow, paw: paw, stretch: 1)
    }
}
