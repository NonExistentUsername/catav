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

    public var description: String {
        switch self {
        case .malformed(let why): "The file isn't valid SVG/XML: \(why)"
        case .missingPart(let id): "Missing layer \"\(id)\"."
        case .emptyPart(let id): "Layer \"\(id)\" is empty (nothing visible is drawn in it)."
        case .missingPivot(let id): "Missing pivot marker \"\(id)\" (a small circle with that id)."
        case let .forbidden(element, part):
            "\"\(element)\" isn't allowed\(part.map { " (in \"\($0)\")" } ?? ""): use plain shapes and gradients; draw soft shadows as gradient shapes."
        case let .offPalette(color, part): "Layer \"\(part)\" uses \(color), which isn't one of the palette swatches."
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

        let all = elements(under: root)
        var byID: [String: XMLElement] = [:]
        for e in all { if let id = id(e), byID[id] == nil { byID[id] = e } }

        var problems: [ArtProblem] = []
        func add(_ p: ArtProblem) { if !problems.contains(p) { problems.append(p) } }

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

        // Palette: every color in a fur part must be a token (pad pink on `paw-pads-*` is allowed).
        let tokens = Set(ArtPalette.canonical.values.map(\.hex))
        let partIDs = all.compactMap(id).filter(isPart)
        for pid in partIDs where ArtSpec.isTokenOnly(pid) && !pid.hasPrefix("paw-pads") {
            guard let el = byID[pid] else { continue }
            var colors: [String] = []
            for x in [el] + elements(under: el) { colors += self.colors(of: x, byID: byID) }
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
        return (ArtManifest(parts: parts, pivots: pivots), partSVGs, [])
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

    /// Every element below `e`, in document order.
    private static func elements(under e: XMLElement) -> [XMLElement] {
        var out: [XMLElement] = []
        for c in e.children ?? [] {
            guard let ce = c as? XMLElement else { continue }
            out.append(ce)
            out += elements(under: ce)
        }
        return out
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
            } else if let hex = normalizeHex(v) {
                out.append(hex)
            }
        }
        return out
    }

    private static func normalizeHex(_ v: String) -> String? {
        let t = v.trimmingCharacters(in: .whitespaces)
        guard t.hasPrefix("#") else { return nil }
        let h = t.dropFirst()
        if h.count == 6, h.allSatisfy(\.isHexDigit) { return "#" + h.uppercased() }
        if h.count == 3, h.allSatisfy(\.isHexDigit) { return "#" + h.map { "\($0)\($0)" }.joined().uppercased() }
        return nil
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
