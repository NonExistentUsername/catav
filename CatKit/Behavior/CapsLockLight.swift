import CoreGraphics
import QuartzCore

public extension PropID {
    static let capsLockLight = PropID("capsLockLight")
}

/// The little green light on the Caps Lock key, as on a real Mac, while Caps Lock is on. Part of the
/// keyboard (core, always on). Green, so it never reads as a pressed key (those light in the eye color).
public struct CapsLockLight: Prop {
    public init() {}
    public var id: PropID { .capsLockLight }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { facts.capsLock ? 1 : nil }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { CapsLockLightDrawing(scene) }
}

/// A 1.6-unit dot at the key's top-left, a bright core in a soft glow.
@MainActor
final class CapsLockLightDrawing: PropDrawing {
    static let color = RGBA(0x3BE36B)
    let parts: [PropPart]
    private let dot: CAShapeLayer

    init(_ scene: PropScene) {
        let key = scene.keyRect(.capsLock) ?? .zero
        let d: CGFloat = 1.6
        dot = LayerKit.shape(scene.layout.canvas, fill: Self.color.cgColor)
        dot.path = CGPath(ellipseIn: CGRect(x: key.minX + 2.2, y: key.minY + 2.2, width: d, height: d), transform: nil)
        dot.shadowColor = Self.color.cgColor
        dot.shadowRadius = 2.4
        dot.shadowOpacity = 0.55
        dot.shadowOffset = .zero
        dot.shadowPath = dot.path
        parts = [PropPart(anchor: .onKeyboard, layer: dot)]
    }

    func apply(_ pose: PropPose) {
        dot.opacity = Float(min(1, max(0, pose.shown)) * (1 - pose.leaving))
    }
}
