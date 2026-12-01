import QuartzCore

/// Small helpers for building a canvas-sized layer tree where every part layer covers the
/// whole 200 × 172 canvas with its anchor at the origin, so paths use canvas coordinates
/// and transforms can pivot around any canvas point.
enum LayerKit {
    static func group(_ canvas: CGSize) -> CALayer {
        let l = CALayer()
        configure(l, canvas)
        return l
    }

    static func shape(_ canvas: CGSize, fill: CGColor? = nil, stroke: CGColor? = nil, width: CGFloat = 0) -> CAShapeLayer {
        let l = CAShapeLayer()
        configure(l, canvas)
        l.fillColor = fill
        l.strokeColor = stroke
        l.lineWidth = width
        l.lineCap = .round
        l.lineJoin = .round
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

    static func rotation(_ angle: CGFloat, about p: CGPoint) -> CATransform3D {
        var t = CATransform3DMakeTranslation(-p.x, -p.y, 0)
        t = CATransform3DConcat(t, CATransform3DMakeRotation(angle, 0, 0, 1))
        return CATransform3DConcat(t, CATransform3DMakeTranslation(p.x, p.y, 0))
    }

    static func scale(_ sx: CGFloat, _ sy: CGFloat, about p: CGPoint) -> CATransform3D {
        var t = CATransform3DMakeTranslation(-p.x, -p.y, 0)
        t = CATransform3DConcat(t, CATransform3DMakeScale(sx, sy, 1))
        return CATransform3DConcat(t, CATransform3DMakeTranslation(p.x, p.y, 0))
    }

    static func translation(_ dx: CGFloat, _ dy: CGFloat) -> CATransform3D {
        CATransform3DMakeTranslation(dx, dy, 0)
    }

    static func ellipse(_ c: CGPoint, _ rx: CGFloat, _ ry: CGFloat) -> CGPath {
        CGPath(ellipseIn: CGRect(x: c.x - rx, y: c.y - ry, width: 2 * rx, height: 2 * ry), transform: nil)
    }

    static func setContentsScale(_ layer: CALayer, _ s: CGFloat) {
        layer.contentsScale = s
        if let t = layer as? CATextLayer { t.contentsScale = s }
        layer.sublayers?.forEach { setContentsScale($0, s) }
        if let m = layer.mask { setContentsScale(m, s) }
    }

    /// Smooth curve through points (Catmull-Rom converted to cubic Béziers).
    static func smoothPath(through pts: [CGPoint]) -> CGPath {
        let path = CGMutablePath()
        guard let first = pts.first else { return path }
        path.move(to: first)
        guard pts.count > 2 else {
            if pts.count == 2 { path.addLine(to: pts[1]) }
            return path
        }
        for i in 0..<(pts.count - 1) {
            let p0 = pts[max(i - 1, 0)], p1 = pts[i], p2 = pts[i + 1], p3 = pts[min(i + 2, pts.count - 1)]
            let c1 = p1 + (p2 - p0) * (1.0 / 6), c2 = p2 - (p3 - p1) * (1.0 / 6)
            path.addCurve(to: p2, control1: c1, control2: c2)
        }
        return path
    }

    static let flipY = CATransform3DMakeScale(1, -1, 1)

    /// Places a text layer so it reads upright inside the flipped (y-down) canvas.
    static func upright(_ t: CALayer, frame: CGRect, offset: CGFloat = 0) {
        t.anchorPoint = CGPoint(x: 0.5, y: 0.5)
        t.bounds = CGRect(origin: .zero, size: frame.size)
        t.position = CGPoint(x: frame.midX, y: frame.midY)
        t.transform = CATransform3DConcat(flipY, CATransform3DMakeTranslation(0, offset, 0))
    }

    /// A limb as a filled outline that tapers from `startWidth` to `endWidth` along a smooth
    /// curve through `mid` (so elbows read as soft bends, not kinks).
    static func taperedLimb(from a: CGPoint, through mid: CGPoint, to c: CGPoint,
                            startWidth: CGFloat, endWidth: CGFloat, samples: Int = 12) -> CGPath {
        let control = mid * 2 - (a + c) * 0.5
        func point(_ t: CGFloat) -> CGPoint {
            let u = 1 - t
            return a * (u * u) + control * (2 * u * t) + c * (t * t)
        }
        var left: [CGPoint] = [], right: [CGPoint] = []
        for i in 0...samples {
            let t = CGFloat(i) / CGFloat(samples)
            let p = point(t)
            let ahead = point(min(t + 0.02, 1)), behind = point(max(t - 0.02, 0))
            var tangent = (ahead - behind).normalized
            if tangent == .zero { tangent = CGPoint(x: 0, y: 1) }
            let n = CGPoint(x: -tangent.y, y: tangent.x)
            let w = (startWidth + (endWidth - startWidth) * t) / 2
            left.append(p + n * w)
            right.append(p - n * w)
        }
        // Round cap at the shoulder end: a half circle from the right edge back to the left edge.
        var cap: [CGPoint] = []
        let start = (left[0] - a), r = startWidth / 2
        let a0 = atan2(start.y, start.x)
        for k in 1..<8 {
            let ang = a0 + .pi + .pi * CGFloat(k) / 8
            cap.append(a + CGPoint(x: cos(ang), y: sin(ang)) * r)
        }
        let path = CGMutablePath()
        path.addLines(between: left + right.reversed() + cap)
        path.closeSubpath()
        return path
    }

    /// Quadratic curve from `a` to `c` that passes through `b` at its midpoint.
    static func curve(_ a: CGPoint, through b: CGPoint, to c: CGPoint) -> CGPath {
        let control = b * 2 - (a + c) * 0.5
        let p = CGMutablePath()
        p.move(to: a)
        p.addQuadCurve(to: c, control: control)
        return p
    }
}
