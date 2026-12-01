import AppKit
import Foundation

public enum ArtProblem: Sendable, Equatable, CustomStringConvertible {
    case malformed(String)
    case missingPart(String)
    case emptyPart(String)
    case missingPivot(String)
    case forbidden(element: String, inPart: String?)
    case offPalette(color: String, part: String)
    case unknownID(String, suggestion: String?)
    case geometry(String)
    case unsupportedStyle(String)

    public var description: String {
        switch self {
        case .malformed(let why): "The file isn't valid SVG/XML: \(why)"
        case .missingPart(let id): "Missing layer \"\(id)\"."
        case .emptyPart(let id): "Layer \"\(id)\" is empty (nothing visible is drawn in it)."
        case .missingPivot(let id): "Missing pivot marker \"\(id)\" (a small circle with that id)."
        case let .forbidden(element, part):
            "\"\(element)\" isn't allowed\(part.map { " (in \"\($0)\")" } ?? ""): use plain shapes and gradients; draw soft shadows as gradient shapes."
        case let .offPalette(color, part): "Layer \"\(part)\" uses \(color), which isn't one of the palette swatches."
        case .geometry(let why): why
        case .unsupportedStyle(let rule):
            "The CSS rule \"\(rule)\" can't be read. Export with presentation attributes, or use simple class rules (.name { fill: … })."
        case let .unknownID(id, suggestion):
            "Unknown layer \"\(id)\"\(suggestion.map { " — did you mean \"\($0)\"?" } ?? ".")"
        }
    }
}

/// Turns the illustrator's single layered SVG into an art bundle: one SVG per part plus a manifest
/// of frames and pivots in canvas units. Everything is measured by rendering (not by reading raw
/// coordinates), so nested groups and transforms from any design tool come out right.
@MainActor
public enum ArtImporter {
    public static func run(svg: String) -> (manifest: ArtManifest?, partSVGs: [String: String], problems: [ArtProblem]) {
        let doc: XMLDocument
        do { doc = try XMLDocument(xmlString: svg, options: [.nodePreserveAll]) } catch {
            return (nil, [:], [.malformed(error.localizedDescription)])
        }
        guard let root = doc.rootElement() else { return (nil, [:], [.malformed("no root element")]) }
        var problems: [ArtProblem] = []
        func add(_ p: ArtProblem) { if !problems.contains(p) { problems.append(p) } }

        // Normalize what design tools emit into one form before checking and splitting: CSS class
        // rules inlined into `style`, and every color written as #RRGGBB (+ an opacity when needed),
        // so the palette check and the coat/eye recolor see every color.
        for bad in inlineClassStyles(root) { add(.unsupportedStyle(bad)) }
        normalizeColors(root)

        let all = elements(under: root)
        var byID: [String: XMLElement] = [:]
        for e in all { if let id = id(e), byID[id] == nil { byID[id] = e } }

        for id in ArtSpec.requiredParts where byID[id] == nil { add(.missingPart(id)) }
        for id in ArtSpec.pivots where byID[id] == nil { add(.missingPivot(id)) }

        // Unknown ids: only "loose" ones. Ids on layers inside a known part, in <defs>, or on wrapper
        // groups that hold known layers are normal output of design tools.
        let suggestions = Dictionary((ArtSpec.requiredParts + ArtSpec.pivots).map { (normalize($0), $0) }, uniquingKeysWith: { a, _ in a })
        for e in all {
            guard let id = id(e), !isLayer(id), !inside(e, where: { $0.localName == "defs" }) else { continue }
            if inside(e, where: { self.id($0).map(isLayer) ?? false }) { continue }
            if elements(under: e).contains(where: { self.id($0).map(isLayer) ?? false }) { continue }
            add(.unknownID(id, suggestion: suggestions[normalize(id)]))
        }

        // Forbidden features (the template's own helper layers are exempt).
        for e in all where !isOrInside(e, where: { self.id($0)?.hasPrefix("template-") ?? false }) {
            let part = enclosingLayer(e)
            let name = e.localName ?? e.name ?? ""
            if ArtSpec.forbiddenElements.contains(name) { add(.forbidden(element: name, inPart: part)) }
            for a in e.attributes ?? [] {
                if let n = a.localName ?? a.name, ArtSpec.forbiddenAttributes.contains(n) { add(.forbidden(element: n, inPart: part)) }
            }
            if let style = e.attribute(forName: "style")?.stringValue {
                for f in ArtSpec.forbiddenAttributes where style.range(of: #"(^|;)\s*\#(f)\s*:"#, options: .regularExpression) != nil {
                    add(.forbidden(element: f, inPart: part))
                }
            }
        }

        // Palette: every color in a fur, iris or lid part must be a token. Exceptions: pad pink on
        // `paw-pads-*`, and the open mouth inside `head-yawn` (which must still use the fur tokens).
        // Layers nested inside a part (another part, a pivot marker) are checked as themselves.
        let tokens = Set(ArtPalette.canonical.values.map(\.hex))
        let furTokens = Set([PaletteToken.furBase, .furLight, .furShadow].map { ArtPalette.canonical[$0]!.hex })
        let partIDs = all.compactMap(id).filter(isPart)
        for pid in partIDs where ArtSpec.isTokenOnly(pid) {
            guard let el = byID[pid] else { continue }
            var colors: [String] = []
            for x in [el] + elements(under: el, skippingLayers: true) { colors += self.colors(of: x, byID: byID) }
            if pid.hasPrefix("paw-pads") { continue }
            if pid == "head-yawn" {
                if colors.allSatisfy({ !furTokens.contains($0) }) { add(.offPalette(color: colors.first ?? "none", part: pid)) }
                continue
            }
            for c in Set(colors).sorted() where !tokens.contains(c) { add(.offPalette(color: c, part: pid)) }
        }
        guard problems.isEmpty else { return (nil, [:], problems) }

        // Measure every part and pivot by rendering it alone at the template's pixel size.
        let k = ArtSpec.templateScale
        let px = CGSize(width: CatLayout.standard.canvas.width * k, height: CatLayout.standard.canvas.height * k)
        let vb = viewBox(root) ?? CGRect(origin: .zero, size: px)
        var parts: [ArtPart] = [], partSVGs: [String: String] = [:], pivots: [String: CGPoint] = [:]
        for (z, pid) in partIDs.enumerated() {
            guard let iso = isolate(doc, pid), let img = SVGRasterizer.image(svg: iso.xmlString, pixelSize: px),
                  let b = SVGRasterizer.alphaBounds(img) else {
                if ArtSpec.requiredParts.contains(pid) { add(.emptyPart(pid)) }
                continue
            }
            let r = b.insetBy(dx: -1, dy: -1)
            let sx = vb.width / px.width, sy = vb.height / px.height
            setAttr(iso.rootElement(), "viewBox",
                    "\(num(vb.minX + r.minX * sx)) \(num(vb.minY + r.minY * sy)) \(num(r.width * sx)) \(num(r.height * sy))")
            setAttr(iso.rootElement(), "width", num(r.width))
            setAttr(iso.rootElement(), "height", num(r.height))
            parts.append(ArtPart(id: pid, frame: CGRect(x: r.minX / k, y: r.minY / k, width: r.width / k, height: r.height / k), z: z))
            partSVGs[pid] = iso.xmlString
        }
        for pv in ArtSpec.pivots {
            guard let iso = isolate(doc, pv), let img = SVGRasterizer.image(svg: iso.xmlString, pixelSize: px),
                  let c = SVGRasterizer.alphaCentroid(img) else { add(.missingPivot(pv)); continue }
            pivots[pv] = CGPoint(x: c.x / k, y: c.y / k)
        }
        guard problems.isEmpty else { return (nil, [:], problems) }
        let manifest = ArtManifest(parts: parts, pivots: pivots)
        for g in geometryProblems(manifest) { add(g) }
        guard problems.isEmpty else { return (nil, [:], problems) }
        return (manifest, partSVGs, [])
    }

    /// Sanity checks that catch a drawing that would import but break in the rig: mirrored sides,
    /// bones that don't reach their joints, paws drawn away from the wrist.
    static func geometryProblems(_ m: ArtManifest) -> [ArtProblem] {
        var out: [ArtProblem] = []
        let mid = CatLayout.standard.canvas.width / 2
        func side(_ id: String) -> String? {
            if id.hasSuffix("-L") || id.contains("-L-") { return "L" }
            if id.hasSuffix("-R") || id.contains("-R-") { return "R" }
            return nil
        }
        var located: [(String, CGPoint)] = m.parts.map { ($0.id, CGPoint(x: $0.frame.midX, y: $0.frame.midY)) }
        located += m.pivots.map { ($0.key, $0.value) }
        for (id, p) in located.sorted(by: { $0.0 < $1.0 }) {
            guard let s = side(id) else { continue }
            if (s == "L" && p.x >= mid) || (s == "R" && p.x <= mid) {
                out.append(.geometry("\"\(id)\" is on the \(s == "L" ? "right" : "left") of the picture. -L layers belong on the picture's left (the cat's own right side), -R on the picture's right."))
            }
        }
        func bone(_ part: String, _ a: String, _ b: String) {
            guard let f = m.part(part)?.frame.insetBy(dx: -2, dy: -2), let pa = m.pivots[a], let pb = m.pivots[b] else { return }
            if !f.contains(pa) || !f.contains(pb) {
                out.append(.geometry("\"\(part)\" must run from \"\(a)\" to \"\(b)\": draw the bone between those two markers (or move the markers onto its ends)."))
            }
        }
        for s in ["L", "R"] {
            bone("upperarm-\(s)", "pivot-shoulder-\(s)", "pivot-elbow-\(s)")
            bone("forearm-\(s)", "pivot-elbow-\(s)", "pivot-wrist-\(s)")
            guard let wrist = m.pivots["pivot-wrist-\(s)"] else { continue }
            for state in PawState.allCases {
                let id = "paw-\(state.rawValue)-\(s)"
                guard let f = m.part(id)?.frame else { continue }
                if wrist.distance(to: CGPoint(x: f.midX, y: f.midY)) > max(f.width, f.height) + 2 {
                    out.append(.geometry("\"\(id)\" is drawn away from \"pivot-wrist-\(s)\". Every paw drawing attaches at the wrist, at the end of the straight forearm."))
                }
            }
        }
        for i in 1...6 { bone("tail-\(i)", "pivot-tail-\(i)", i < 6 ? "pivot-tail-\(i + 1)" : "pivot-tail-tip") }
        return out
    }

    public static func write(manifest: ArtManifest, partSVGs: [String: String], to dir: URL) throws {
        let fm = FileManager.default
        try fm.createDirectory(at: dir.appending(path: "parts"), withIntermediateDirectories: true)
        let enc = JSONEncoder()
        enc.outputFormatting = [.prettyPrinted, .sortedKeys]
        try enc.encode(manifest).write(to: dir.appending(path: "manifest.json"))
        for (id, svg) in partSVGs {
            try svg.write(to: dir.appending(path: "parts/\(fileName(id)).svg"), atomically: true, encoding: .utf8)
        }
    }

    /// Clears an existing art bundle at `dir` (manifest and parts only). Refuses a folder that holds
    /// anything else, so a mistyped `--out` can never wipe unrelated files.
    public static func prepareOutput(_ dir: URL) throws {
        let fm = FileManager.default
        guard let items = try? fm.contentsOfDirectory(atPath: dir.path) else { return }
        let bundleItems: Set<String> = ["manifest.json", "parts", "README.md", ".DS_Store"]
        let foreign = items.filter { !bundleItems.contains($0) }
        guard foreign.isEmpty else {
            throw CocoaError(.fileWriteFileExists, userInfo: [NSLocalizedDescriptionKey:
                "\(dir.path) isn't an art bundle (it contains \(foreign.sorted().prefix(3).joined(separator: ", "))); refusing to overwrite it."])
        }
        for name in ["manifest.json", "parts"] where items.contains(name) {
            try fm.removeItem(at: dir.appending(path: name))
        }
    }

    public static func read(from dir: URL) throws -> (ArtManifest, [String: String]) {
        let m = try JSONDecoder().decode(ArtManifest.self, from: Data(contentsOf: dir.appending(path: "manifest.json")))
        var parts: [String: String] = [:]
        for p in m.parts {
            parts[p.id] = try String(contentsOf: dir.appending(path: "parts/\(fileName(p.id)).svg"), encoding: .utf8)
        }
        return (m, parts)
    }

    // MARK: - Helpers

    private static func fileName(_ id: String) -> String {
        id.map { $0.isLetter || $0.isNumber || $0 == "-" || $0 == "_" ? String($0) : "_" }.joined()
    }

    private static func id(_ e: XMLElement) -> String? { e.attribute(forName: "id")?.stringValue }

    private static func isPart(_ id: String) -> Bool {
        ArtSpec.requiredParts.contains(id) || ArtSpec.optionalPartPrefixes.contains { id.hasPrefix($0) }
    }

    private static func isLayer(_ id: String) -> Bool {
        isPart(id) || ArtSpec.pivots.contains(id) || id.hasPrefix("template-")
    }

    private static func normalize(_ id: String) -> String {
        id.lowercased().replacingOccurrences(of: #"[\s_]+"#, with: "-", options: .regularExpression)
    }

    /// Every element below `e`, in document order. With `skippingLayers`, subtrees rooted at another
    /// part, pivot or template layer are left out.
    private static func elements(under e: XMLElement, skippingLayers: Bool = false) -> [XMLElement] {
        var out: [XMLElement] = []
        for c in e.children ?? [] {
            guard let ce = c as? XMLElement else { continue }
            if skippingLayers, let i = id(ce), isLayer(i) { continue }
            out.append(ce)
            out += elements(under: ce, skippingLayers: skippingLayers)
        }
        return out
    }

    // MARK: - Normalization

    /// Inlines simple class rules (`.a, .b { fill: … }`) from `<style>` elements into each element's
    /// `style` (class rules first, so an existing inline style still wins), then removes the
    /// `<style>` elements. Returns rules that couldn't be read.
    private static func inlineClassStyles(_ root: XMLElement) -> [String] {
        var unsupported: [String] = []
        var rules: [(classes: [String], decls: String)] = []
        for st in elements(under: root) where st.localName == "style" {
            let css = (st.stringValue ?? "").replacingOccurrences(of: #"/\*[\s\S]*?\*/"#, with: "", options: .regularExpression)
            for m in css.matches(of: /([^{}]+)\{([^{}]*)\}/) {
                let selectors = m.1.split(separator: ",").map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                if selectors.allSatisfy({ $0.wholeMatch(of: /\.[A-Za-z_][\w-]*/) != nil }) {
                    rules.append((selectors.map { String($0.dropFirst()) }, String(m.2).trimmingCharacters(in: .whitespacesAndNewlines)))
                } else {
                    unsupported.append(String(m.1).trimmingCharacters(in: .whitespacesAndNewlines))
                }
            }
            st.detach()
        }
        guard !rules.isEmpty else { return unsupported }
        for e in elements(under: root) {
            guard let cls = e.attribute(forName: "class")?.stringValue else { continue }
            let mine = Set(cls.split(separator: " ").map(String.init))
            let decls = rules.filter { !mine.isDisjoint(with: $0.classes) }.map(\.decls).joined(separator: ";")
            guard !decls.isEmpty else { continue }
            let existing = e.attribute(forName: "style")?.stringValue ?? ""
            setAttr(e, "style", existing.isEmpty ? decls : decls + ";" + existing)
            e.removeAttribute(forName: "class")
        }
        return unsupported
    }

    /// Rewrites `fill`, `stroke` and `stop-color` (attributes and `style` declarations) to #RRGGBB,
    /// moving any alpha into the matching opacity property.
    private static func normalizeColors(_ root: XMLElement) {
        let props = ["fill": "fill-opacity", "stroke": "stroke-opacity", "stop-color": "stop-opacity"]
        for e in [root] + elements(under: root) {
            for (prop, opacityProp) in props {
                guard let v = e.attribute(forName: prop)?.stringValue, let (hex, alpha) = parseColor(v) else { continue }
                setAttr(e, prop, hex)
                if alpha < 1, e.attribute(forName: opacityProp) == nil { setAttr(e, opacityProp, num(CGFloat(alpha))) }
            }
            guard let style = e.attribute(forName: "style")?.stringValue else { continue }
            var decls: [String] = []
            for d in style.split(separator: ";") {
                let kv = d.split(separator: ":", maxSplits: 1).map { $0.trimmingCharacters(in: .whitespaces) }
                guard kv.count == 2 else { continue }
                if let opacityProp = props[kv[0]], let (hex, alpha) = parseColor(kv[1]) {
                    decls.append("\(kv[0]):\(hex)")
                    if alpha < 1 { decls.append("\(opacityProp):\(num(CGFloat(alpha)))") }
                } else {
                    decls.append("\(kv[0]):\(kv[1])")
                }
            }
            setAttr(e, "style", decls.joined(separator: ";"))
        }
    }

    private static let namedColors: [String: String] = [
        "black": "#000000", "white": "#FFFFFF", "gray": "#808080", "grey": "#808080", "silver": "#C0C0C0",
        "red": "#FF0000", "maroon": "#800000", "orange": "#FFA500", "yellow": "#FFFF00", "olive": "#808000",
        "lime": "#00FF00", "green": "#008000", "aqua": "#00FFFF", "cyan": "#00FFFF", "teal": "#008080",
        "blue": "#0000FF", "navy": "#000080", "fuchsia": "#FF00FF", "magenta": "#FF00FF", "purple": "#800080",
        "pink": "#FFC0CB", "brown": "#A52A2A",
    ]

    /// `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`, `rgb()`, `rgba()` (numbers or percentages) and common
    /// color names → (#RRGGBB, alpha). `nil` for anything else (none, url(…), currentColor, …).
    static func parseColor(_ raw: String) -> (String, Double)? {
        let v = raw.trimmingCharacters(in: .whitespaces)
        if let named = namedColors[v.lowercased()] { return (named, 1) }
        if v.hasPrefix("#") {
            let h = Array(v.dropFirst())
            guard h.allSatisfy(\.isHexDigit) else { return nil }
            func byte(_ s: String) -> Int { Int(s, radix: 16) ?? 0 }
            switch h.count {
            case 3, 4:
                let rgb = "#" + h.prefix(3).map { "\($0)\($0)" }.joined().uppercased()
                return (rgb, h.count == 4 ? Double(byte("\(h[3])\(h[3])")) / 255 : 1)
            case 6, 8:
                let rgb = "#" + String(h.prefix(6)).uppercased()
                return (rgb, h.count == 8 ? Double(byte(String(h[6...7]))) / 255 : 1)
            default: return nil
            }
        }
        guard let m = v.lowercased().wholeMatch(of: /rgba?\(\s*([^,\s]+)\s*,\s*([^,\s]+)\s*,\s*([^,\s)]+)\s*(?:,\s*([^)\s]+)\s*)?\)/) else { return nil }
        func channel(_ s: Substring) -> Int {
            s.hasSuffix("%") ? Int(((Double(s.dropLast()) ?? 0) * 2.55).rounded()) : Int((Double(s) ?? 0).rounded())
        }
        let (r, g, b) = (min(max(channel(m.1), 0), 255), min(max(channel(m.2), 0), 255), min(max(channel(m.3), 0), 255))
        var alpha = 1.0
        if let a = m.4 { alpha = a.hasSuffix("%") ? (Double(a.dropLast()) ?? 100) / 100 : (Double(a) ?? 1) }
        return (String(format: "#%02X%02X%02X", r, g, b), min(max(alpha, 0), 1))
    }

    private static func inside(_ e: XMLElement, where test: (XMLElement) -> Bool) -> Bool {
        var n = e.parent
        while let x = n as? XMLElement {
            if test(x) { return true }
            n = x.parent
        }
        return false
    }

    private static func isOrInside(_ e: XMLElement, where test: (XMLElement) -> Bool) -> Bool {
        test(e) || inside(e, where: test)
    }

    private static func enclosingLayer(_ e: XMLElement) -> String? {
        var n: XMLNode? = e
        while let x = n as? XMLElement {
            if let i = id(x), isLayer(i), !i.hasPrefix("template-") { return i }
            n = x.parent
        }
        return nil
    }

    /// Hex colors used by `fill`, `stroke` and `stop-color` on this element, following
    /// `url(#gradient)` references (and one `href` hop) to their stops.
    private static func colors(of e: XMLElement, byID: [String: XMLElement]) -> [String] {
        var values: [String] = []
        for n in ["fill", "stroke", "stop-color"] { if let v = e.attribute(forName: n)?.stringValue { values.append(v) } }
        if let style = e.attribute(forName: "style")?.stringValue {
            for decl in style.split(separator: ";") {
                let kv = decl.split(separator: ":", maxSplits: 1).map { $0.trimmingCharacters(in: .whitespaces) }
                if kv.count == 2, ["fill", "stroke", "stop-color"].contains(kv[0]) { values.append(kv[1]) }
            }
        }
        var out: [String] = []
        for v in values {
            if let ref = v.firstMatch(of: /url\(\s*['"]?#([^)'"]+)['"]?\s*\)/)?.1, let g = byID[String(ref)] {
                var grads = [g]
                if let href = (g.attribute(forName: "href") ?? g.attribute(forName: "xlink:href"))?.stringValue,
                   href.hasPrefix("#"), let g2 = byID[String(href.dropFirst())] { grads.append(g2) }
                for gr in grads { for s in elements(under: gr) { out += colors(of: s, byID: [:]) } }
            } else if let (hex, _) = parseColor(v) {
                out.append(hex)
            } else if !["none", "transparent", "currentcolor", "inherit", ""].contains(v.trimmingCharacters(in: .whitespaces).lowercased()),
                      !v.contains("url(") {
                out.append(v.trimmingCharacters(in: .whitespaces)) // unreadable color: report it rather than miss it
            }
        }
        return out
    }

    private static func viewBox(_ root: XMLElement) -> CGRect? {
        guard let s = root.attribute(forName: "viewBox")?.stringValue else { return nil }
        let n = s.split(whereSeparator: { $0 == " " || $0 == "," }).compactMap { Double($0) }
        return n.count == 4 ? CGRect(x: n[0], y: n[1], width: n[2], height: n[3]) : nil
    }

    /// A copy of the document holding only `target` (and the containers on its path, plus `<defs>`).
    private static func isolate(_ doc: XMLDocument, _ target: String) -> XMLDocument? {
        guard let copy = doc.copy() as? XMLDocument, let root = copy.rootElement(),
              let t = elements(under: root).first(where: { id($0) == target }) else { return nil }
        var path = Set<ObjectIdentifier>()
        var n: XMLNode? = t.parent
        while let x = n as? XMLElement { path.insert(ObjectIdentifier(x)); n = x.parent }
        func prune(_ e: XMLElement) {
            for c in e.children ?? [] {
                guard let ce = c as? XMLElement else { continue }
                if ce.localName == "defs" || ce === t { continue }
                if path.contains(ObjectIdentifier(ce)) { prune(ce) } else { ce.detach() }
            }
        }
        prune(root)
        for d in elements(under: t) where id(d).map(isLayer) ?? false { d.detach() } // other parts nested inside
        return copy
    }

    private static func setAttr(_ e: XMLElement?, _ name: String, _ value: String) {
        guard let e else { return }
        if let a = e.attribute(forName: name) { a.stringValue = value } else {
            e.addAttribute(XMLNode.attribute(withName: name, stringValue: value) as! XMLNode)
        }
    }

    private static func num(_ v: CGFloat) -> String { ArtTemplate.fmt(v) }
}
