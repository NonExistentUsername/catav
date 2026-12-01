import CoreGraphics
import Foundation

/// Critically damped spring with an exact (frame-rate independent) update.
/// `halfLife` is the time for the remaining distance to the target to halve.
public struct Spring: Sendable, Equatable {
    public var value: CGFloat
    public var velocity: CGFloat = 0
    public var target: CGFloat
    public var halfLife: CGFloat

    public init(value: CGFloat, target: CGFloat? = nil, halfLife: CGFloat) {
        self.value = value
        self.target = target ?? value
        self.halfLife = halfLife
    }

    public mutating func step(_ dt: CGFloat) {
        guard dt > 0 else { return }
        let y = (4 * CGFloat(M_LN2)) / (max(halfLife, 1e-5)) / 2
        let j0 = value - target
        let j1 = velocity + j0 * y
        let eydt = exp(-y * dt)
        value = eydt * (j0 + j1 * dt) + target
        velocity = eydt * (velocity - j1 * y * dt)
    }

    /// Adds an instantaneous push (used for the tail flick on each keystroke).
    public mutating func kick(_ impulse: CGFloat) { velocity += impulse }
}

public struct SpringPoint: Sendable, Equatable {
    private var xs: Spring
    private var ys: Spring

    public init(value: CGPoint, target: CGPoint? = nil, halfLife: CGFloat) {
        xs = Spring(value: value.x, target: target?.x, halfLife: halfLife)
        ys = Spring(value: value.y, target: target?.y, halfLife: halfLife)
    }

    public var value: CGPoint {
        get { CGPoint(x: xs.value, y: ys.value) }
        set { xs.value = newValue.x; ys.value = newValue.y }
    }
    public var target: CGPoint {
        get { CGPoint(x: xs.target, y: ys.target) }
        set { xs.target = newValue.x; ys.target = newValue.y }
    }
    public var halfLife: CGFloat {
        get { xs.halfLife }
        set { xs.halfLife = newValue; ys.halfLife = newValue }
    }

    public mutating func step(_ dt: CGFloat) { xs.step(dt); ys.step(dt) }
}

/// A tail made of segments, each following its target angle with more lag toward the tip,
/// which gives the whip-like follow-through of a real tail.
public struct TailChain: Sendable, Equatable {
    public let length: CGFloat
    private var springs: [Spring]

    public init(segments: Int, length: CGFloat) {
        self.length = length
        springs = (0..<max(segments, 2)).map { i in
            Spring(value: 0, halfLife: 0.07 + 0.045 * CGFloat(i))
        }
    }

    /// World angles (radians, 0 = +x, y down) of each segment.
    public var angles: [CGFloat] { springs.map(\.value) }

    public mutating func step(baseAngle: CGFloat, curl: CGFloat, dt: CGFloat) {
        let n = CGFloat(springs.count - 1)
        for i in springs.indices {
            springs[i].target = baseAngle + curl * CGFloat(i) / n
            springs[i].step(dt)
        }
    }

    /// Joint positions starting at `base` (segments + 1 points).
    public func points(from base: CGPoint) -> [CGPoint] {
        var p = base
        var out = [p]
        for a in angles {
            p = p + CGPoint(x: cos(a), y: sin(a)) * length
            out.append(p)
        }
        return out
    }
}
