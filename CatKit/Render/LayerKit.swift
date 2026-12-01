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
            let ang = a0 + .pi - .pi * CGFloat(k) / 8
            cap.append(a + CGPoint(x: cos(ang), y: sin(ang)) * r)
        }
        let path = CGMutablePath()
        path.addLines(between: left + right.reversed() + cap)
        path.closeSubpath()
        return path
    }

    /// Points along a quadratic from `a` to `c` with control `ctrl`, plus left/right rails offset by
    /// a width that tapers linearly.
    static func rails(from a: CGPoint, control ctrl: CGPoint, to c: CGPoint, startWidth: CGFloat, endWidth: CGFloat,
                      samples: Int) -> (center: [CGPoint], left: [CGPoint], right: [CGPoint], widths: [CGFloat]) {
        func point(_ t: CGFloat) -> CGPoint {
            let u = 1 - t
            return a * (u * u) + ctrl * (2 * u * t) + c * (t * t)
        }
        var center: [CGPoint] = [], left: [CGPoint] = [], right: [CGPoint] = [], widths: [CGFloat] = []
        for i in 0...samples {
            let t = CGFloat(i) / CGFloat(samples)
            let p = point(t)
            var tangent = (point(min(t + 0.02, 1)) - point(max(t - 0.02, 0))).normalized
            if tangent == .zero { tangent = CGPoint(x: 0, y: 1) }
            let n = CGPoint(x: -tangent.y, y: tangent.x)
            let w = (startWidth + (endWidth - startWidth) * t) / 2
            center.append(p); widths.append(w)
            left.append(p + n * w)
            right.append(p - n * w)
        }
        return (center, left, right, widths)
    }

    /// The dark edge of a foreleg as one continuous line: down the left rail (from 45% of the
    /// way, never at the shoulder), around the bottom of the paw, and back up the right rail.
    /// Short resting legs get only the lower ~200° of the paw.
    static func limbEdge(from a: CGPoint, through mid: CGPoint, to c: CGPoint, startWidth: CGFloat, endWidth: CGFloat,
                         rx: CGFloat, ry: CGFloat) -> CGPath {
        let ctrl = mid * 2 - (a + c) * 0.5
        let r = rails(from: a, control: ctrl, to: c, startWidth: startWidth, endWidth: endWidth, samples: 20)
        func inside(_ p: CGPoint) -> Bool {
            let dx = (p.x - c.x) / rx, dy = (p.y - c.y) / ry
            return dx * dx + dy * dy <= 1.0
        }
        func angle(_ p: CGPoint) -> CGFloat { atan2((p.y - c.y) / ry, (p.x - c.x) / rx) }
        func onPaw(_ t: CGFloat) -> CGPoint { CGPoint(x: c.x + rx * cos(t), y: c.y + ry * sin(t)) }
        /// Rail points from 45% until the rail enters the paw.
        func segment(_ rail: [CGPoint]) -> [CGPoint] {
            var out: [CGPoint] = []
            for (i, p) in rail.enumerated() where Double(i) / 20 >= 0.45 {
                if inside(p) { break }
                out.append(p)
            }
            return out
        }
        let path = CGMutablePath()
        let left = a.distance(to: c) > 18 ? segment(r.left) : []
        let right = a.distance(to: c) > 18 ? segment(r.right) : []
        if let l = left.last, let rr = right.last {
            // From the left rail's entry, sweep through the bottom of the paw to the right rail's entry.
            let start = angle(l)
            var end = angle(rr)
            let bottom = CGFloat.pi / 2
            // Choose the direction that passes the bottom (y-down: +π/2).
            func passesBottom(_ from: CGFloat, _ to: CGFloat) -> Bool {
                let lo = min(from, to), hi = max(from, to)
                return (lo...hi).contains(bottom) || (lo...hi).contains(bottom - 2 * .pi) || (lo...hi).contains(bottom + 2 * .pi)
            }
            if !passesBottom(start, end) { end += end > start ? -2 * .pi : 2 * .pi }
            path.addLines(between: left)
            for k in 0...24 { path.addLine(to: onPaw(start + (end - start) * CGFloat(k) / 24)) }
            path.addLines(between: right.reversed().map { $0 })
            // addLines(between:) starts a new subpath; re-join with lines.
            let joined = CGMutablePath()
            joined.move(to: left[0])
            for p in left.dropFirst() { joined.addLine(to: p) }
            for k in 0...24 { joined.addLine(to: onPaw(start + (end - start) * CGFloat(k) / 24)) }
            for p in right.reversed() { joined.addLine(to: p) }
            return joined
        }
        let start = -0.17, end = Double.pi + 0.17
        for k in 0...20 {
            let p = onPaw(CGFloat(start + (end - start) * Double(k) / 20))
            if k == 0 { path.move(to: p) } else { path.addLine(to: p) }
        }
        return path
    }

    /// A filled outline along a polyline that tapers and ends in round caps (the tail).
    static func taperedStroke(through pts: [CGPoint], startWidth: CGFloat, endWidth: CGFloat) -> CGPath {
        guard pts.count >= 2 else { return CGMutablePath() }
        // Smooth the polyline first (Catmull-Rom sampled), then offset.
        var smooth: [CGPoint] = []
        for i in 0..<(pts.count - 1) {
            let p0 = pts[max(i - 1, 0)], p1 = pts[i], p2 = pts[i + 1], p3 = pts[min(i + 2, pts.count - 1)]
            for s in 0..<4 {
                let t = CGFloat(s) / 4, t2 = t * t, t3 = t2 * t
                let x = 0.5 * ((2 * p1.x) + (-p0.x + p2.x) * t + (2 * p0.x - 5 * p1.x + 4 * p2.x - p3.x) * t2 + (-p0.x + 3 * p1.x - 3 * p2.x + p3.x) * t3)
                let y = 0.5 * ((2 * p1.y) + (-p0.y + p2.y) * t + (2 * p0.y - 5 * p1.y + 4 * p2.y - p3.y) * t2 + (-p0.y + 3 * p1.y - 3 * p2.y + p3.y) * t3)
                smooth.append(CGPoint(x: x, y: y))
            }
        }
        smooth.append(pts[pts.count - 1])
        var left: [CGPoint] = [], right: [CGPoint] = []
        let n = smooth.count
        for i in 0..<n {
            let t = CGFloat(i) / CGFloat(n - 1)
            var tangent = (smooth[min(i + 1, n - 1)] - smooth[max(i - 1, 0)]).normalized
            if tangent == .zero { tangent = CGPoint(x: 1, y: 0) }
            let normal = CGPoint(x: -tangent.y, y: tangent.x)
            let w = (startWidth + (endWidth - startWidth) * t) / 2
            left.append(smooth[i] + normal * w)
            right.append(smooth[i] - normal * w)
        }
        func cap(around c: CGPoint, from p: CGPoint, radius: CGFloat) -> [CGPoint] {
            let a0 = atan2(p.y - c.y, p.x - c.x)
            return (1..<8).map { k in
                let ang = a0 - .pi * CGFloat(k) / 8
                return c + CGPoint(x: cos(ang), y: sin(ang)) * radius
            }
        }
        let tipCap = cap(around: smooth[n - 1], from: left[n - 1], radius: endWidth / 2)
        let baseCap = cap(around: smooth[0], from: right[0], radius: startWidth / 2)
        let path = CGMutablePath()
        path.addLines(between: left + tipCap + right.reversed() + baseCap)
        path.closeSubpath()
        return path
    }

    /// A raised paw: an ellipse whose long axis follows `u`, with three toe bumps at the far end.
    static func mitten(center c: CGPoint, along u: CGPoint, rx: CGFloat, ry: CGFloat) -> CGPath {
        let angle = atan2(u.y, u.x) - .pi / 2 // ellipse's y axis along u
        var t = CGAffineTransform(translationX: c.x, y: c.y).rotated(by: angle)
        let base = CGPath(ellipseIn: CGRect(x: -rx, y: -ry, width: 2 * rx, height: 2 * ry), transform: &t)
        let v = CGPoint(x: -u.y, y: u.x)
        let toes = CGMutablePath()
        for (dv, du) in [(-0.55, 0.62), (0.0, 0.80), (0.55, 0.62)] as [(CGFloat, CGFloat)] {
            let tc = c + v * (dv * rx) + u * (du * ry)
            toes.addPath(ellipse(tc, 0.34 * rx, 0.34 * rx))
        }
        return base.union(toes)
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
