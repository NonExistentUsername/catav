import CoreGraphics
import Foundation

/// Writes the illustrator's template: the 200 × 172 canvas at 5×, the keyboard in place (a guide,
/// not art), one empty named layer per part in stacking order, a marker circle per pivot, and the
/// palette swatches. Regenerate it whenever `CatLayout` or the keyboard geometry changes.
public enum ArtTemplate {
    /// Marker color for pivots: loud, and never a palette token.
    public static let pivotColor = "#FF2D55"

    public static func svg(layout: CatLayout, geometry: KeyboardGeometry) -> String {
        document(layout: layout, geometry: geometry) { _ in "" }
    }

    /// Default pivot positions in canvas units, derived from the layout. Bones are laid out straight
    /// at their full length (upper arm 14, forearm 30), as the brief asks parts to be drawn.
    public static func defaultPivots(_ l: CatLayout) -> [String: CGPoint] {
        var p: [String: CGPoint] = [
            "pivot-body": l.bodyBase, "pivot-head": l.headPivot,
            "pivot-ear-L": l.earPivotL, "pivot-ear-R": l.earPivotR,
            "anchor-eye-L": l.eyeL, "anchor-eye-R": l.eyeR, "anchor-mouth": l.mouth,
            "anchor-paw-rest-L": l.restPawL, "anchor-paw-rest-R": l.restPawR,
        ]
        for (side, sh, dx) in [("L", l.shoulderL, -6.0), ("R", l.shoulderR, 6.0)] {
            let elbow = sh + CGPoint(x: dx, y: 12.65)
            p["pivot-shoulder-\(side)"] = sh
            p["pivot-elbow-\(side)"] = elbow
            p["pivot-wrist-\(side)"] = elbow + CGPoint(x: 0, y: 30)
        }
        let dir = CGPoint(x: 0.6, y: -0.8)
        for i in 0...6 {
            let pt = l.tailBase + dir * (CGFloat(i) * l.tailSegmentLength)
            p[i < 6 ? "pivot-tail-\(i + 1)" : "pivot-tail-tip"] = pt
        }
        return p
    }

    /// Shared by the template (empty layers) and the placeholder art (filled layers).
    /// `content(partID)` returns the inner SVG for that part, in canvas units.
    static func document(layout: CatLayout, geometry: KeyboardGeometry, defs: String = "",
                         pivots: [String: CGPoint]? = nil, content: (String) -> String) -> String {
        let k = ArtSpec.templateScale
        let size = CGSize(width: layout.canvas.width * k, height: layout.canvas.height * k)
        var s = """
        <?xml version="1.0" encoding="UTF-8"?>
        <svg xmlns="http://www.w3.org/2000/svg" width="\(Int(size.width))" height="\(Int(size.height))" viewBox="0 0 \(Int(size.width)) \(Int(size.height))">
        <defs>\(defs)</defs>
        <g id="template-guides" fill="none" stroke="#C7C7CC" stroke-width="2"><rect x="1" y="1" width="\(Int(size.width) - 2)" height="\(Int(size.height) - 2)"/></g>

        """
        let keyboardIndex = ArtSpec.requiredParts.firstIndex(of: "forearm-L") ?? 0
        for (i, id) in ArtSpec.requiredParts.enumerated() {
            if i == keyboardIndex { s += keyboardGuide(layout: layout, geometry: geometry) }
            let inner = content(id)
            s += inner.isEmpty ? #"<g id="\#(id)"/>"# + "\n"
                : #"<g id="\#(id)" transform="scale(\#(fmt(k)))">\#(inner)</g>"# + "\n"
        }
        let pts = pivots ?? defaultPivots(layout)
        for id in ArtSpec.pivots {
            let p = (pts[id] ?? .zero) * k
            s += #"<circle id="\#(id)" cx="\#(fmt(p.x))" cy="\#(fmt(p.y))" r="6" fill="\#(pivotColor)"/>"# + "\n"
        }
        s += palette(width: size.width, height: size.height)
        s += "</svg>\n"
        return s
    }

    private static func keyboardGuide(layout: CatLayout, geometry: KeyboardGeometry) -> String {
        let k = ArtSpec.templateScale
        let base = layout.keyboardBase(geometry)
        var s = #"<g id="template-keyboard" opacity="0.55">"#
        s += #"<rect x="\#(fmt(base.minX * k))" y="\#(fmt(base.minY * k))" width="\#(fmt(base.width * k))" height="\#(fmt(base.height * k))" rx="\#(fmt(4 * k))" fill="\#("#333336")"/>"#
        for cap in geometry.keys {
            let r = layout.canvasRect(keyRect: cap.rect, geometry: geometry).insetBy(dx: 0.35, dy: 0.35)
            s += #"<rect class="template-key" x="\#(fmt(r.minX * k))" y="\#(fmt(r.minY * k))" width="\#(fmt(r.width * k))" height="\#(fmt(r.height * k))" rx="\#(fmt(1.2 * k))" fill="\#("#48484B")"/>"#
        }
        return s + "</g>\n"
    }

    private static func palette(width: CGFloat, height: CGFloat) -> String {
        var s = #"<g id="template-palette" font-family="Helvetica" font-size="9" fill="\#("#8E8E93")">"#
        let step = (width - 20) / CGFloat(PaletteToken.allCases.count)
        for (i, t) in PaletteToken.allCases.enumerated() {
            let x = 10 + CGFloat(i) * step, y = height - 34
            let hex = ArtPalette.canonical[t]!.hex
            s += #"<rect x="\#(fmt(x))" y="\#(fmt(y))" width="22" height="22" rx="4" fill="\#(hex)" stroke="\#("#C7C7CC")"/>"#
            s += #"<text x="\#(fmt(x + 26))" y="\#(fmt(y + 9))">\#(t.rawValue)</text><text x="\#(fmt(x + 26))" y="\#(fmt(y + 20))">\#(hex)</text>"#
        }
        return s + "</g>\n"
    }

    static func fmt(_ v: CGFloat) -> String {
        let r = (v * 100).rounded() / 100
        return r == r.rounded() ? String(Int(r)) : String(format: "%.2f", r)
    }
}
