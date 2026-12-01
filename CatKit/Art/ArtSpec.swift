import CoreGraphics

/// The contract between the illustrator's SVG and the app: every part ID, every pivot ID, what the
/// SVG may contain, and which coats need extra art. The template generator, the importer and the
/// renderer all read this one list.
public enum ArtSpec {
    /// The template artboard is the 200 × 172 canvas at 5× (1000 × 860 px).
    public static let templateScale: CGFloat = 5

    /// Required part layer IDs, back to front. `L`/`R` are the cat's own left and right.
    public static let requiredParts: [String] = {
        var p: [String] = (1...6).map { "tail-\($0)" }
        p += ["body", "body-sleep", "upperarm-L", "upperarm-R", "chest", "forearm-L", "forearm-R"]
        for side in ["L", "R"] {
            for state in ["flat", "curled", "pads", "groom"] { p.append("paw-\(state)-\(side)") }
        }
        p += ["ear-L", "ear-R", "head", "head-sleep", "head-yawn", "muzzle"]
        for side in ["L", "R"] {
            for e in ["socket", "iris", "pupil", "glint", "lid-upper", "lid-lower", "closed", "happy"] {
                p.append("eye-\(side)-\(e)")
            }
        }
        p += ["nose", "mouth-closed", "mouth-open", "mouth-yawn", "tongue-lick", "whiskers-L", "whiskers-R"]
        return p
    }()

    /// Optional layers: coat markings (`marks-ginger…`), coat variants (`coat-snow…`), accessories (`acc-scarf…`).
    public static let optionalPartPrefixes: [String] = ["marks-", "acc-", "coat-"]

    /// Marker circles the illustrator places at joints (`pivot-…`) and reference points (`anchor-…`).
    public static let pivots: [String] = {
        var p = ["pivot-body", "pivot-head", "pivot-ear-L", "pivot-ear-R", "anchor-eye-L", "anchor-eye-R", "anchor-mouth"]
        for side in ["L", "R"] {
            p += ["pivot-shoulder-\(side)", "pivot-elbow-\(side)", "pivot-wrist-\(side)", "anchor-paw-rest-\(side)"]
        }
        p += (1...6).map { "pivot-tail-\($0)" } + ["pivot-tail-tip"]
        return p
    }()

    public static let forbiddenElements: Set<String> = ["filter", "image", "text", "foreignObject"]
    public static let forbiddenAttributes: Set<String> = ["filter", "mix-blend-mode"]

    /// Coats that need art beyond a palette swap. A coat is available when, for each entry, the art
    /// has at least one part whose ID starts with it. Coats not listed come from the palette alone.
    public static let coatRequirements: [FurColor: [String]] = [
        .snow: ["coat-snow"],
        .ginger: ["marks-ginger"],
        .calico: ["marks-calico"],
    ]

    /// Parts whose colors must all be palette tokens (so coats and eye colors can be swapped).
    /// (Iris and lids too: they recolor with eye color and coat.)
    public static func isTokenOnly(_ part: String) -> Bool {
        let prefixes = ["body", "chest", "head", "ear-", "muzzle", "upperarm-", "forearm-", "paw-", "tail-", "whiskers-"]
        if part.hasPrefix("eye-"), part.hasSuffix("-iris") || part.contains("-lid-") { return true }
        return prefixes.contains { part.hasPrefix($0) }
    }
}
