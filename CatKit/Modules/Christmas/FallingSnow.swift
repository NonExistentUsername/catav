import QuartzCore

public extension PropID {
    static let fallingSnow = PropID("fallingSnow")
}

/// Gentle snow falling in the cat's corner while it's Christmas and the snow option is on.
public struct FallingSnow: Prop {
    public init() {}
    public var id: PropID { .fallingSnow }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        facts[Christmas.self].activeSince != nil && facts.config.modules[ChristmasModule.snow] ? 1 : nil
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { FallingSnowDrawing(layout: scene.layout) }
}

/// The signed-off snowfall: soft flakes in two depths (small ones behind the cat, a few larger ones in
/// front), each with a faint cool rim so they read on light desktops. They drift down and sway, from
/// the prop's clock; each depth is one batched shape.
@MainActor
final class FallingSnowDrawing: PropDrawing {
    private struct Flake { var x: CGFloat; var y: CGFloat; var r: CGFloat; var speed: CGFloat; var phase: CGFloat }

    let parts: [PropPart]
    /// Behind the cat (tests read its path).
    let farFlakes: CAShapeLayer
    /// In front of the cat (tests read its path).
    let nearFlakes: CAShapeLayer
    private let far: [Flake]
    private let near: [Flake]

    init(layout: CatLayout) {
        let c = layout.canvas
        farFlakes = LayerKit.shape(c, fill: RGBA(0xFFFFFF, 0.75).cgColor, stroke: RGBA(0x9DB2C6, 0.45).cgColor, width: 0.3)
        nearFlakes = LayerKit.shape(c, fill: RGBA(0xFFFFFF, 0.95).cgColor, stroke: RGBA(0x8FA6BC, 0.55).cgColor, width: 0.35)
        let back = LayerKit.group(c), front = LayerKit.group(c)
        back.addSublayer(farFlakes); front.addSublayer(nearFlakes)
        parts = [PropPart(anchor: .backdrop, layer: back), PropPart(anchor: .foreground, layer: front)]
        // The signed-off starting positions and sizes (seed 2026); speeds and sway from a second stream.
        var rng = SplitMix64(seed: 2026), motion = SplitMix64(seed: 2027)
        var far: [Flake] = [], near: [Flake] = []
        for i in 0..<34 {
            let x = CGFloat(Double.random(in: 4...196, using: &rng))
            let y = CGFloat(Double.random(in: 2...104, using: &rng))
            let isNear = i % 3 == 0
            let r: CGFloat = isNear ? CGFloat(Double.random(in: 1.4...1.9, using: &rng)) : CGFloat(Double.random(in: 0.7...1.1, using: &rng))
            let speed = CGFloat(Double.random(in: 6...10, using: &motion)) * (isNear ? 1.15 : 1)
            let phase = CGFloat(Double.random(in: 0...(2 * .pi), using: &motion))
            let f = Flake(x: x, y: y, r: r, speed: speed, phase: phase)
            if isNear { near.append(f) } else { far.append(f) }
        }
        self.far = far
        self.near = near
    }

    func apply(_ pose: PropPose) {
        farFlakes.path = Self.path(far, at: pose.clock, bottom: Self.farBottom)
        nearFlakes.path = Self.path(near, at: pose.clock, bottom: Self.nearBottom)
        let o = Float(min(1, max(0, pose.shown)) * (1 - pose.leaving))
        for part in parts { part.layer.opacity = o }
    }

    /// Far flakes fall behind the keyboard, which hides them; near ones melt into the drift on its
    /// top edge (y 108.6) instead of blinking out on the bezel in front of everything.
    static let farBottom: CGFloat = 112
    static let nearBottom: CGFloat = 104.5

    /// Each flake falls at its speed, sways ±2 units, and wraps from `bottom` back to the top.
    private static func path(_ flakes: [Flake], at clock: TimeInterval, bottom: CGFloat) -> CGPath {
        let p = CGMutablePath()
        let t = CGFloat(clock), span = bottom + 4
        for f in flakes {
            var y = (f.y + 4 + f.speed * t).truncatingRemainder(dividingBy: span) - 4
            if y < -4 { y += span }
            let x = f.x + 2 * sin(t * 0.7 + f.phase)
            p.addEllipse(in: CGRect(x: x - f.r, y: y - f.r, width: 2 * f.r, height: 2 * f.r))
        }
        return p
    }

}
