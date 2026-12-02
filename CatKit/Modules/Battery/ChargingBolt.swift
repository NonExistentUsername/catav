import CoreGraphics
import QuartzCore

public extension PropID {
    static let chargingBolt = PropID("chargingBolt")
}

/// A small yellow lightning bolt beside the cat for 2 s after the charger goes in; its fill is the
/// time since (0 … 1).
public struct ChargingBolt: Prop {
    public static let length: TimeInterval = 2
    public init() {}
    public var id: PropID { .chargingBolt }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        guard let p = facts[Battery.self].pluggedAt, t - p < Self.length, facts[Battery.self].charging else { return nil }
        return (t - p) / Self.length
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { ChargingBoltDrawing(scene) }
}

/// A 5×8-unit bolt (`#FFD23F`, a darker edge, a soft glow) right of the cat's head, rising a little
/// as it fades.
@MainActor
final class ChargingBoltDrawing: PropDrawing {
    let parts: [PropPart]
    private let bolt: CAShapeLayer

    init(_ scene: PropScene) {
        let c = scene.layout.canvas
        bolt = LayerKit.shape(c, fill: RGBA(0xFFD23F).cgColor, stroke: RGBA(0xB8860B).cgColor, width: 0.35)
        let o = CGPoint(x: 142, y: 62)
        let p = CGMutablePath()
        p.move(to: CGPoint(x: o.x + 1.6, y: o.y))
        p.addLine(to: CGPoint(x: o.x - 1.8, y: o.y + 4.6))
        p.addLine(to: CGPoint(x: o.x + 0.3, y: o.y + 4.6))
        p.addLine(to: CGPoint(x: o.x - 1.0, y: o.y + 8))
        p.addLine(to: CGPoint(x: o.x + 2.6, y: o.y + 3.2))
        p.addLine(to: CGPoint(x: o.x + 0.5, y: o.y + 3.2))
        p.closeSubpath()
        bolt.path = p
        bolt.shadowColor = RGBA(0xFFD23F).cgColor
        bolt.shadowRadius = 2
        bolt.shadowOpacity = 0.8
        bolt.shadowOffset = .zero
        parts = [PropPart(anchor: .scene, layer: bolt)]
    }

    func apply(_ pose: PropPose) {
        let u = CGFloat(min(1, max(0, pose.fill)))
        let fadeIn = min(1, u / 0.15), fadeOut = min(1, (1 - u) / 0.35)
        bolt.opacity = Float(min(fadeIn, fadeOut) * min(1, max(0, pose.shown)))
        bolt.transform = CATransform3DMakeTranslation(0, -2 * u, 0)
    }
}
