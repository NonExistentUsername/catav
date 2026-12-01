import CoreGraphics
import Testing
@testable import CatKit

@Suite struct ArtSpecTests {
    @Test func requiredPartsCoverTheSpecsPartsList() {
        for id in ["body", "chest", "body-sleep", "head", "head-sleep", "head-yawn", "muzzle", "nose", "ear-L", "ear-R",
                   "whiskers-L", "whiskers-R", "mouth-closed", "mouth-open", "mouth-yawn", "tongue-lick",
                   "tail-1", "tail-6"] { #expect(ArtSpec.requiredParts.contains(id)) }
        for side in ["L", "R"] {
            for e in ["socket", "iris", "pupil", "glint", "lid-upper", "lid-lower", "closed", "happy"] {
                #expect(ArtSpec.requiredParts.contains("eye-\(side)-\(e)"))
            }
            for l in ["upperarm", "forearm", "paw-flat", "paw-curled", "paw-pads", "paw-groom"] {
                #expect(ArtSpec.requiredParts.contains("\(l)-\(side)"))
            }
        }
        #expect(Set(ArtSpec.requiredParts).count == ArtSpec.requiredParts.count)
    }

    @Test func pivotsCoverEveryJoint() {
        for p in ["pivot-body", "pivot-head", "pivot-ear-L", "pivot-ear-R", "anchor-eye-L", "anchor-eye-R", "anchor-mouth",
                  "pivot-shoulder-L", "pivot-elbow-L", "pivot-wrist-L", "anchor-paw-rest-L",
                  "pivot-shoulder-R", "pivot-elbow-R", "pivot-wrist-R", "anchor-paw-rest-R",
                  "pivot-tail-1", "pivot-tail-6", "pivot-tail-tip"] { #expect(ArtSpec.pivots.contains(p)) }
    }

    @Test func tokensAreDistinct() {
        let hexes = PaletteToken.allCases.map { ArtPalette.canonical[$0]!.hex }
        #expect(Set(hexes).count == hexes.count)
    }

    @Test func recolorSwapsExactTokenValuesOnly() {
        let svg = ##"<path fill="\##(ArtPalette.canonical[.furBase]!.hex)" stroke="#123456"/>"##
        let out = ArtPalette.recolor(svg, to: [.furBase: RGBA(0xABCDEF)])
        #expect(out.contains("#ABCDEF") && out.contains("#123456"))
    }

    @Test func eyeColorChangesOnlyIris() {
        let gold = ArtPalette.values(coat: .ink, eyes: .gold), blue = ArtPalette.values(coat: .ink, eyes: .blue)
        for t in PaletteToken.allCases where t != .iris && t != .irisDark { #expect(gold[t] == blue[t]) }
        #expect(gold[.iris] != blue[.iris])
    }

    @Test func snowGingerCalicoNeedExtraArt() {
        #expect(ArtSpec.coatRequirements[.ink] == nil && ArtSpec.coatRequirements[.smoke] == nil)
        #expect(ArtSpec.coatRequirements[.snow] == ["coat-snow"])
        #expect(ArtSpec.coatRequirements[.ginger] == ["marks-ginger"])
        #expect(ArtSpec.coatRequirements[.calico] == ["marks-calico"])
    }

    // Beyond the brief: Ink + gold must be the identity recolor, and swaps must not chain.
    @Test func inkGoldIsTheCanonicalPalette() {
        let v = ArtPalette.values(coat: .ink, eyes: .gold)
        for t in PaletteToken.allCases { #expect(v[t]?.hex == ArtPalette.canonical[t]?.hex) }
    }

    @Test func recolorIsSinglePassAndHandlesStyleAndCase() {
        let a = ArtPalette.canonical[.furBase]!.hex, b = ArtPalette.canonical[.furLight]!.hex
        let svg = #"<stop stop-color="\#(a.lowercased())"/><path style="fill:\#(b);stroke:#000"/>"#
        let out = ArtPalette.recolor(svg, to: [.furBase: ArtPalette.canonical[.furLight]!, .furLight: RGBA(0x111111)])
        #expect(out.contains(#"stop-color="\#(b)""#))   // base → light, not then light → 111111
        #expect(out.contains("fill:#111111"))
    }
}
