import CoreGraphics
import Foundation

/// What the importer learned from the illustrator's SVG: where each part sits and where each joint
/// is, in canvas units (200 × 172, y down).
public struct ArtManifest: Codable, Sendable, Equatable {
    public var version: Int
    /// Back to front.
    public var parts: [ArtPart]
    public var pivots: [String: CGPoint]

    public init(version: Int = 1, parts: [ArtPart], pivots: [String: CGPoint]) {
        self.version = version
        self.parts = parts
        self.pivots = pivots
    }

    public func has(_ id: String) -> Bool { parts.contains { $0.id == id } }
    public func part(_ id: String) -> ArtPart? { parts.first { $0.id == id } }
}

public struct ArtPart: Codable, Sendable, Equatable {
    public var id: String
    public var frame: CGRect
    public var z: Int

    public init(id: String, frame: CGRect, z: Int) {
        self.id = id
        self.frame = frame
        self.z = z
    }
}

extension CatLayout {
    /// The rig follows the drawing: joints and anchors come from the illustrator's pivot markers.
    public init(art m: ArtManifest) {
        self.init()
        let map: [(String, WritableKeyPath<CatLayout, CGPoint>)] = [
            ("pivot-shoulder-L", \.shoulderL), ("pivot-shoulder-R", \.shoulderR),
            ("anchor-paw-rest-L", \.restPawL), ("anchor-paw-rest-R", \.restPawR),
            ("anchor-eye-L", \.eyeL), ("anchor-eye-R", \.eyeR), ("anchor-mouth", \.mouth),
            ("pivot-ear-L", \.earPivotL), ("pivot-ear-R", \.earPivotR),
            ("pivot-head", \.headPivot), ("pivot-body", \.bodyBase), ("pivot-tail-1", \.tailBase),
        ]
        for (key, path) in map { if let p = m.pivots[key] { self[keyPath: path] = p } }
        if let s = m.pivots["pivot-shoulder-L"], let e = m.pivots["pivot-elbow-L"], let w = m.pivots["pivot-wrist-L"] {
            foreleg.upper = s.distance(to: e)
            foreleg.forearm = e.distance(to: w)
            if let paw = m.part("paw-flat-L")?.frame { foreleg.wristToPaw = w.distance(to: CGPoint(x: paw.midX, y: paw.midY)) }
        }
    }
}
