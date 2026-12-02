import CoreGraphics
import QuartzCore

public extension PropID {
    static let copyChip = PropID("copyChip")
    static let pasteRipple = PropID("pasteRipple")
}

/// The copied chip in the cat's left paw, while it holds it (up to a minute after ⌘C or ⌘X).
public struct CopyChip: Prop {
    public init() {}
    public var id: PropID { .copyChip }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        facts[Shortcuts.self].holdingChip(at: t) ? 1 : nil
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { CopyChipDrawing(scene) }
}

/// A soft ring on the keyboard where the chip was patted down (half a second after ⌘V).
public struct PasteRipple: Prop {
    public static let length: TimeInterval = 0.5
    public init() {}
    public var id: PropID { .pasteRipple }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        guard let p = facts[Shortcuts.self].pastedAt, t - p < Self.length else { return nil }
        return (t - p) / Self.length
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { PasteRippleDrawing(scene) }
}

/// A 3×2 rounded chip in the eye color, with a soft glow, held just above the left paw.
@MainActor
final class CopyChipDrawing: PropDrawing {
    let parts: [PropPart]
    private let chip: CAShapeLayer

    init(_ scene: PropScene) {
        let paw = scene.layout.restPawL
        chip = LayerKit.shape(scene.layout.canvas)
        let r = CGRect(x: paw.x - 1.5, y: paw.y - 6.2, width: 3, height: 2)
        chip.path = CGPath(roundedRect: r, cornerWidth: 0.6, cornerHeight: 0.6, transform: nil)
        chip.shadowRadius = 1.8
        chip.shadowOpacity = 0.7
        chip.shadowOffset = .zero
        chip.shadowPath = chip.path
        parts = [PropPart(anchor: .leftPaw, layer: chip)]
    }

    func retheme(_ theme: CatTheme) {
        chip.fillColor = theme.palette.iris.cgColor
        chip.shadowColor = theme.palette.iris.cgColor
    }

    func apply(_ pose: PropPose) {
        chip.opacity = Float(min(1, max(0, pose.shown)) * (1 - pose.leaving))
    }
}

/// An expanding, fading ring at the keyboard's middle.
@MainActor
final class PasteRippleDrawing: PropDrawing {
    let parts: [PropPart]
    private let ring: CAShapeLayer
    private let center: CGPoint

    init(_ scene: PropScene) {
        center = CGPoint(x: scene.layout.restPawL.x + 8, y: scene.keyboard.minY + 3)
        ring = LayerKit.shape(scene.layout.canvas, fill: nil, stroke: nil, width: 0.5)
        parts = [PropPart(anchor: .onKeyboard, layer: ring)]
    }

    func retheme(_ theme: CatTheme) { ring.strokeColor = theme.palette.iris.cgColor }

    func apply(_ pose: PropPose) {
        let u = CGFloat(min(1, max(0, pose.fill)))
        let r = 1.5 + 5 * u
        ring.path = CGPath(ellipseIn: CGRect(x: center.x - r, y: center.y - r * 0.45, width: 2 * r, height: 0.9 * r),
                           transform: nil)
        ring.opacity = Float((1 - u) * 0.8)
    }
}
