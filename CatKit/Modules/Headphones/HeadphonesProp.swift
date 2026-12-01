import QuartzCore

public extension PropID {
    static let headphones = PropID("headphones")
}

/// The theme's headphones on the cat's head while the person wears theirs.
public struct HeadphonesProp: Prop {
    public init() {}
    public var id: PropID { .headphones }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { facts[HeadphonesWorn.self].on ? 1 : nil }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { HeadphonesDrawing(layout: scene.layout) }
}

/// One head part, drawn in the theme's headphones colors. Pops in about the top of the head; leaves by lifting
/// up and fading.
@MainActor
final class HeadphonesDrawing: PropDrawing {
    /// Pop-in scales about this point (the band's top).
    static let anchor = CGPoint(x: 100, y: 40)
    /// How far the headphones lift as they leave.
    static let lift: CGFloat = 8

    let parts: [PropPart]
    private let group: CALayer
    private let canvas: CGSize

    init(layout: CatLayout) {
        canvas = layout.canvas
        group = LayerKit.group(layout.canvas)
        parts = [PropPart(anchor: .head, layer: group)]
    }

    /// The theme's headphones look (whatever accessory it wears otherwise); nothing at all when the
    /// theme already wears headphones, so there's never a second pair.
    func retheme(_ theme: CatTheme) {
        group.sublayers?.forEach { $0.removeFromSuperlayer() }
        guard theme.accessory != .headphones else { return }
        var look = theme
        look.accessory = .headphones
        for layer in HeadphonesArt.layers(canvas: canvas, palette: look.palette) { group.addSublayer(layer) }
    }

    func apply(_ pose: PropPose) {
        group.transform = CATransform3DConcat(LayerKit.scale(pose.shown, pose.shown, about: Self.anchor),
                                              LayerKit.translation(0, -Self.lift * pose.leaving))
        group.opacity = Float(1 - pose.leaving)
    }
}
