import CoreGraphics
import Foundation

/// A complete but deliberately plain cat that satisfies `ArtSpec`, so the importer, renderer and
/// review tools can run before the illustrator delivers. Development fixture only: never shipped.
public enum PlaceholderArt {
    public static func svg(layout: CatLayout, geometry: KeyboardGeometry) -> String {
        let piv = ArtTemplate.defaultPivots(layout)
        let c = ArtPalette.canonical
        func hex(_ t: PaletteToken) -> String { c[t]!.hex }
        let defs = #"<radialGradient id="furVolume" cx="0.4" cy="0.3" r="0.8">"#
            + #"<stop offset="0" stop-color="\#(hex(.furLight))"/><stop offset="0.6" stop-color="\#(hex(.furBase))"/>"#
            + #"<stop offset="1" stop-color="\#(hex(.furShadow))"/></radialGradient>"#

        func f(_ v: CGFloat) -> String { ArtTemplate.fmt(v) }
        func ellipse(_ p: CGPoint, _ rx: CGFloat, _ ry: CGFloat, _ fill: String) -> String {
            #"<ellipse cx="\#(f(p.x))" cy="\#(f(p.y))" rx="\#(f(rx))" ry="\#(f(ry))" fill="\#(fill)"/>"#
        }
        /// A straight rounded bar from a to b (a bone drawn at full length).
        func bar(_ a: CGPoint, _ b: CGPoint, width w: CGFloat, _ fill: String) -> String {
            let d = b - a, len = max(d.length, 0.01)
            let angle = atan2(d.y, d.x) * 180 / .pi
            return #"<rect x="\#(f(a.x - w / 2))" y="\#(f(a.y - w / 2))" width="\#(f(len + w))" height="\#(f(w))" rx="\#(f(w / 2))" "#
                + #"fill="\#(fill)" transform="rotate(\#(f(angle)) \#(f(a.x)) \#(f(a.y)))"/>"#
        }
        func line(_ a: CGPoint, _ b: CGPoint, _ stroke: String, _ w: CGFloat = 1) -> String {
            #"<path d="M\#(f(a.x)),\#(f(a.y)) L\#(f(b.x)),\#(f(b.y))" stroke="\#(stroke)" stroke-width="\#(f(w))" stroke-linecap="round" fill="none"/>"#
        }

        func ears(dy: CGFloat, flat: CGFloat) -> String {
            [(layout.earPivotL, CGFloat(-1)), (layout.earPivotR, CGFloat(1))].map { b, sx in
                let base = b + CGPoint(x: 0, y: dy)
                let tip = base + CGPoint(x: sx * (4 + 10 * flat), y: -20 * (1 - flat * 0.5))
                let o = base + CGPoint(x: sx * 9, y: 4), i = base + CGPoint(x: -sx * 9, y: 2)
                return #"<path d="M\#(f(o.x)),\#(f(o.y)) L\#(f(tip.x)),\#(f(tip.y)) L\#(f(i.x)),\#(f(i.y)) Z" fill="\#(hex(.furBase))"/>"#
            }.joined()
        }

        func content(_ id: String) -> String {
            let side = id.hasSuffix("-L") || id.hasPrefix("eye-L") ? "L" : "R"
            let sx: CGFloat = side == "L" ? -1 : 1
            switch id {
            case _ where id.hasPrefix("tail-"):
                let i = Int(id.dropFirst(5))!
                let a = piv["pivot-tail-\(i)"]!, b = piv[i < 6 ? "pivot-tail-\(i + 1)" : "pivot-tail-tip"]!
                return bar(a, b, width: 7 - CGFloat(i) * 0.5, hex(.furBase))
            case "body": return ellipse(CGPoint(x: 100, y: 124), 34, 26, "url(#furVolume)")
            case "body-sleep": return ellipse(CGPoint(x: 100, y: 130), 42, 20, hex(.furShadow))
            case "chest": return ellipse(CGPoint(x: 100, y: 106), 14, 9, "url(#furVolume)")
            case "upperarm-L", "upperarm-R":
                return bar(piv["pivot-shoulder-\(side)"]!, piv["pivot-elbow-\(side)"]!, width: 16, hex(.furBase))
            case "forearm-L", "forearm-R":
                return bar(piv["pivot-elbow-\(side)"]!, piv["pivot-wrist-\(side)"]!, width: 15, hex(.furLight))
            case _ where id.hasPrefix("paw-"):
                let w = piv["pivot-wrist-\(side)"]!, p = w + CGPoint(x: 0, y: 5)
                if id.hasPrefix("paw-flat") { return ellipse(p, 11, 7, hex(.furBase)) + line(p + CGPoint(x: -3, y: 3), p + CGPoint(x: -3, y: 6), hex(.toeCrease)) }
                if id.hasPrefix("paw-curled") { return ellipse(p + CGPoint(x: 0, y: -2), 9, 9, hex(.furShadow)) }
                if id.hasPrefix("paw-pads") {
                    return ellipse(p, 11, 8, hex(.furBase)) + ellipse(p + CGPoint(x: 0, y: 2), 4, 3, "#E79AAE")
                        + [-6, -2, 2, 6].map { ellipse(p + CGPoint(x: $0, y: -4), 1.8, 1.6, "#E79AAE") }.joined()
                }
                return ellipse(p, 7, 11, hex(.furRim))
            case "ear-L", "ear-R":
                let b = piv["pivot-ear-\(side)"]!
                let tip = b + CGPoint(x: sx * 4, y: -20), o = b + CGPoint(x: sx * 9, y: 4), i = b + CGPoint(x: -sx * 9, y: 2)
                return #"<path d="M\#(f(o.x)),\#(f(o.y)) L\#(f(tip.x)),\#(f(tip.y)) L\#(f(i.x)),\#(f(i.y)) Z" fill="\#(hex(.furBase))"/>"#
                    + ellipse(b + CGPoint(x: sx * 2, y: -6), 3.5, 7, hex(.earInner))
            case "head": return ellipse(CGPoint(x: 100, y: 62), 38, 32, "url(#furVolume)")
            // Whole-head alternates include the ears and sit where they end up.
            case "head-sleep": return ears(dy: 14, flat: 0.5) + ellipse(CGPoint(x: 100, y: 76), 39, 29, "url(#furVolume)")
                + #"<path d="M84,78 Q88,81 92,78 M108,78 Q112,81 116,78" stroke="\#(hex(.eyeLine))" stroke-width="1.2" fill="none"/>"#
            case "head-yawn": return ears(dy: -3, flat: 0.2) + ellipse(CGPoint(x: 100, y: 59), 37, 34, "url(#furVolume)")
                + ellipse(CGPoint(x: 100, y: 76), 6, 7, "#2A171C")
            case "muzzle": return ellipse(layout.mouth + CGPoint(x: 0, y: -1), 9, 6, hex(.furLight))
            case "nose": return ellipse(layout.mouth + CGPoint(x: 0, y: -4), 2.6, 1.8, hex(.nose))
            case "mouth-closed":
                let m = layout.mouth
                return line(m, m + CGPoint(x: -3, y: 2), hex(.mouthLine)) + line(m, m + CGPoint(x: 3, y: 2), hex(.mouthLine))
            case "mouth-open": return ellipse(layout.mouth + CGPoint(x: 0, y: 2), 3, 2.5, "#2A171C")
            case "mouth-yawn": return ellipse(layout.mouth + CGPoint(x: 0, y: 4), 6, 7, "#2A171C") + ellipse(layout.mouth + CGPoint(x: 0, y: 8), 4, 2.5, "#E07A86")
            case "tongue-lick": return ellipse(layout.mouth + CGPoint(x: 0, y: 4), 2.5, 3, "#E07A86")
            case "whiskers-L", "whiskers-R":
                let m = layout.mouth + CGPoint(x: sx * 8, y: 0)
                return line(m, m + CGPoint(x: sx * 20, y: -3), hex(.whisker), 0.8) + line(m + CGPoint(x: 0, y: 3), m + CGPoint(x: sx * 19, y: 4), hex(.whisker), 0.8)
            case _ where id.hasPrefix("eye-"):
                let e = side == "L" ? layout.eyeL : layout.eyeR
                if id.hasSuffix("socket") { return ellipse(e, 7, 7.5, "#0D0D0F") }
                if id.hasSuffix("iris") { return ellipse(e, 6, 6.5, hex(.iris)) + ellipse(e + CGPoint(x: 0, y: -3), 5, 2.5, hex(.irisDark)) }
                if id.hasSuffix("pupil") { return ellipse(e, 3.2, 4.5, "#111113") }
                if id.hasSuffix("glint") { return ellipse(e + CGPoint(x: 2, y: -2.5), 1.3, 1.3, "#FFFFFF") }
                if id.hasSuffix("lid-upper") { return #"<rect x="\#(f(e.x - 8))" y="\#(f(e.y - 17))" width="16" height="9" fill="\#(hex(.furBase))"/>"# }
                if id.hasSuffix("lid-lower") { return #"<rect x="\#(f(e.x - 8))" y="\#(f(e.y + 7.5))" width="16" height="5" fill="\#(hex(.furBase))"/>"# }
                if id.hasSuffix("closed") {
                    return #"<path d="M\#(f(e.x - 5)),\#(f(e.y)) Q\#(f(e.x)),\#(f(e.y + 3)) \#(f(e.x + 5)),\#(f(e.y))" stroke="\#(hex(.eyeLine))" stroke-width="1.2" fill="none"/>"#
                }
                return #"<path d="M\#(f(e.x - 5)),\#(f(e.y + 1)) Q\#(f(e.x)),\#(f(e.y - 4)) \#(f(e.x + 5)),\#(f(e.y + 1))" stroke="\#(hex(.eyeLine))" stroke-width="1.2" fill="none"/>"#
            default:
                return ""
            }
        }
        return ArtTemplate.document(layout: layout, geometry: geometry, defs: defs, pivots: piv, content: content)
    }
}
