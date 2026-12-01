import CoreGraphics

/// Fixed geometry of the cat canvas: 200 × 172 units, origin top-left, y down.
/// Shared by the animator (where paws go) and the renderer (where parts are drawn).
public struct CatLayout: Sendable, Equatable {
    public var canvas = CGSize(width: 200, height: 172)

    /// Where the keys live. Height follows the keyboard geometry, foreshortened by `perspective`
    /// so the keyboard reads as lying on the desk in front of the cat.
    public var keyAreaOrigin = CGPoint(x: 22, y: 113)
    public var keyAreaWidth: CGFloat = 156
    public var perspective: CGFloat = 0.62
    public var keyboardPadding: CGFloat = 5

    public var shoulderL = CGPoint(x: 84, y: 102)
    public var shoulderR = CGPoint(x: 116, y: 102)
    /// Paws rest on the keyboard's top bezel ("peeking over the laptop"), keys stay readable.
    public var restPawL = CGPoint(x: 89, y: 110.5)
    public var restPawR = CGPoint(x: 111, y: 110.5)
    /// Forelegs are drawn shoulder → paw (receding into depth); the visible length is capped.
    public var maxReach: CGFloat = 50
    /// Bone lengths for the illustrated forelegs (shoulder → elbow → wrist → paw).
    public var foreleg: ForelegRig = .standard
    public var upperArmWidth: CGFloat = 13
    public var pawEndWidth: CGFloat = 10

    public var headCenter = CGPoint(x: 100, y: 62)
    public var headPivot = CGPoint(x: 100, y: 86)
    public var eyeL = CGPoint(x: 87, y: 63)
    public var eyeR = CGPoint(x: 113, y: 63)
    public var mouth = CGPoint(x: 100, y: 73)
    public var earPivotL = CGPoint(x: 83, y: 47)
    public var earPivotR = CGPoint(x: 117, y: 47)

    public var bodyBase = CGPoint(x: 100, y: 142)
    public var tailBase = CGPoint(x: 133, y: 122)
    public var tailSegments = 7
    public var tailSegmentLength: CGFloat = 6.8

    public var headHitRect = CGRect(x: 66, y: 26, width: 68, height: 64)
    public var backHitRect = CGRect(x: 62, y: 86, width: 76, height: 28)

    public static let standard = CatLayout()

    public init() {}

    public func scale(_ g: KeyboardGeometry) -> CGFloat { keyAreaWidth / g.size.width }

    public func keyArea(_ g: KeyboardGeometry) -> CGRect {
        CGRect(x: keyAreaOrigin.x, y: keyAreaOrigin.y, width: keyAreaWidth,
               height: g.size.height * scale(g) * perspective)
    }

    public func keyboardBase(_ g: KeyboardGeometry) -> CGRect {
        keyArea(g).insetBy(dx: -keyboardPadding, dy: -keyboardPadding)
    }

    public func canvasPoint(keyboardPoint p: CGPoint, geometry g: KeyboardGeometry) -> CGPoint {
        let s = scale(g)
        return CGPoint(x: keyAreaOrigin.x + p.x * s, y: keyAreaOrigin.y + p.y * s * perspective)
    }

    public func canvasRect(keyRect r: CGRect, geometry g: KeyboardGeometry) -> CGRect {
        let o = canvasPoint(keyboardPoint: r.origin, geometry: g)
        let s = scale(g)
        return CGRect(x: o.x, y: o.y, width: r.width * s, height: r.height * s * perspective)
    }

    public func shoulder(_ paw: Paw) -> CGPoint { paw == .left ? shoulderL : shoulderR }
    public func restPaw(_ paw: Paw) -> CGPoint { paw == .left ? restPawL : restPawR }
    public func eye(_ paw: Paw) -> CGPoint { paw == .left ? eyeL : eyeR }

    /// The body leans by rotating about its base (plus a small shift) instead of sliding sideways.
    public func leanAngle(_ lean: CGFloat) -> CGFloat { min(max(lean * 0.0055, -0.12), 0.12) }

    /// Where a point attached to the body ends up when the body leans.
    public func leaned(_ p: CGPoint, lean: CGFloat) -> CGPoint {
        let a = leanAngle(lean), d = p - bodyBase
        return CGPoint(x: bodyBase.x + d.x * cos(a) - d.y * sin(a) + lean * 0.25,
                       y: bodyBase.y + d.x * sin(a) + d.y * cos(a))
    }

    /// Paws grow slightly as they reach toward the viewer (lower on the keyboard).
    public func depth(atY y: CGFloat) -> CGFloat { 1 + 0.2 * min(max((y - 110) / 38, 0), 1) }
}
