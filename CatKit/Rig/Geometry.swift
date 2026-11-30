import CoreGraphics

public extension CGPoint {
    static func + (a: CGPoint, b: CGPoint) -> CGPoint { CGPoint(x: a.x + b.x, y: a.y + b.y) }
    static func - (a: CGPoint, b: CGPoint) -> CGPoint { CGPoint(x: a.x - b.x, y: a.y - b.y) }
    static func * (a: CGPoint, k: CGFloat) -> CGPoint { CGPoint(x: a.x * k, y: a.y * k) }
    static func + (a: CGPoint, v: CGVector) -> CGPoint { CGPoint(x: a.x + v.dx, y: a.y + v.dy) }

    var length: CGFloat { (x * x + y * y).squareRoot() }

    /// Unit vector in the same direction; `.zero` stays `.zero`.
    var normalized: CGPoint {
        let l = length
        return l > 1e-12 ? CGPoint(x: x / l, y: y / l) : .zero
    }

    func distance(to p: CGPoint) -> CGFloat { (self - p).length }

    static func lerp(_ a: CGPoint, _ b: CGPoint, _ t: CGFloat) -> CGPoint {
        CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t)
    }
}

public extension CGVector {
    static func lerp(_ a: CGVector, _ b: CGVector, _ t: CGFloat) -> CGVector {
        CGVector(dx: a.dx + (b.dx - a.dx) * t, dy: a.dy + (b.dy - a.dy) * t)
    }
    static func + (a: CGVector, b: CGVector) -> CGVector { CGVector(dx: a.dx + b.dx, dy: a.dy + b.dy) }
    static func * (a: CGVector, k: CGFloat) -> CGVector { CGVector(dx: a.dx * k, dy: a.dy * k) }
}

@inlinable public func lerp(_ a: CGFloat, _ b: CGFloat, _ t: CGFloat) -> CGFloat { a + (b - a) * t }

@inlinable public func clamp<T: Comparable>(_ v: T, _ lo: T, _ hi: T) -> T { min(max(v, lo), hi) }

/// 0…1 → 0…1 with gentle ease in and out.
@inlinable public func smoothstep(_ t: CGFloat) -> CGFloat {
    let x = clamp(t, 0, 1)
    return x * x * (3 - 2 * x)
}

@inlinable public func easeOutCubic(_ t: CGFloat) -> CGFloat {
    let x = 1 - clamp(t, 0, 1)
    return 1 - x * x * x
}

@inlinable public func easeInOutSine(_ t: CGFloat) -> CGFloat {
    -(cos(.pi * clamp(t, 0, 1)) - 1) / 2
}
