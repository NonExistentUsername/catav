import AppKit
import QuartzCore

/// Small helpers for building a canvas-sized layer tree where every part layer covers the
/// whole 200 × 172 canvas with its anchor at the origin, so paths use canvas coordinates
/// and transforms can pivot around any canvas point.
///
/// Copied from `CatKit/Render/LayerKit.swift` (the slice the layer executor uses), with
/// `roundedFont` from `CatRenderer`.
enum LayerKit {
    static func group(_ canvas: CGSize) -> CALayer {
        let l = CALayer()
        configure(l, canvas)
        return l
    }

    static func configure(_ l: CALayer, _ canvas: CGSize) {
        l.anchorPoint = .zero
        l.frame = CGRect(origin: .zero, size: canvas)
        l.actions = noActions
    }

    nonisolated(unsafe) static let noActions: [String: any CAAction] = [
        "position": NSNull(), "bounds": NSNull(), "transform": NSNull(), "path": NSNull(),
        "fillColor": NSNull(), "strokeColor": NSNull(), "opacity": NSNull(), "hidden": NSNull(),
        "contents": NSNull(), "foregroundColor": NSNull(), "string": NSNull(), "lineWidth": NSNull(),
        "sublayers": NSNull(), "frame": NSNull(), "backgroundColor": NSNull(),
    ]

    static let flipY = CATransform3DMakeScale(1, -1, 1)

    /// Places a text layer so it reads upright inside the flipped (y-down) canvas.
    static func upright(_ t: CALayer, frame: CGRect, offset: CGFloat = 0) {
        t.anchorPoint = CGPoint(x: 0.5, y: 0.5)
        t.bounds = CGRect(origin: .zero, size: frame.size)
        t.position = CGPoint(x: frame.midX, y: frame.midY)
        t.transform = CATransform3DConcat(flipY, CATransform3DMakeTranslation(0, offset, 0))
    }

    static func roundedFont(size: CGFloat, weight: NSFont.Weight) -> NSFont {
        let base = NSFont.systemFont(ofSize: size, weight: weight)
        guard let d = base.fontDescriptor.withDesign(.rounded) else { return base }
        return NSFont(descriptor: d, size: size) ?? base
    }
}
