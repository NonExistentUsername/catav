import CoreGraphics
import QuartzCore
import Testing
@testable import CatKit

@MainActor @Suite struct IllustratedCatTests {
    func make(_ manifest: ArtManifest = ArtFixture.manifest) -> IllustratedCat {
        let lib = ArtLibrary(manifest: manifest, partSVGs: ArtFixture.partSVGs)
        let c = IllustratedCat(library: lib, layout: CatLayout(art: manifest))
        c.setPixelsPerUnit(2)
        return c
    }

    @Test func closedEyesSwapIn() {
        let c = make(); var p = Pose(); p.eyeOpen = 0; c.apply(p)
        #expect(c.layer("eye-L-closed")!.opacity > 0.99 && c.layer("eye-L-iris")!.isHidden)
    }

    @Test func pawStateShowsExactlyOnePawPart() {
        let c = make(); var p = Pose(); p.pawL.state = .curled; c.apply(p)
        let shown = ["paw-flat-L", "paw-curled-L", "paw-pads-L", "paw-groom-L"].filter { !c.layer($0)!.isHidden && c.layer($0)!.opacity > 0.5 }
        #expect(shown == ["paw-curled-L"])
    }

    @Test func forearmSpansElbowToWrist() {
        let c = make(); var p = Pose()
        p.pawL.elbow = CGPoint(x: 74, y: 112); p.pawL.wrist = CGPoint(x: 70, y: 132); c.apply(p)
        #expect(c.mappedPivots("forearm-L").0.distance(to: p.pawL.elbow) < 0.05)
        #expect(c.mappedPivots("forearm-L").1.distance(to: p.pawL.wrist) < 0.05)
    }

    @Test func sleepBlendCrossfadesHeadAndBody() {
        let c = make(); var p = Pose(); p.sleepBlend = 1; c.apply(p)
        #expect(c.layer("head-sleep")!.opacity > 0.99 && c.layer("head")!.opacity < 0.01)
        #expect(c.layer("body-sleep")!.opacity > 0.99)
    }

    @Test func rescaleRerendersImages() {        // Review Focus 3
        let c = make(); let w1 = (c.layer("head")!.contents as! CGImage).width
        c.setPixelsPerUnit(4)
        #expect((c.layer("head")!.contents as! CGImage).width >= w1 * 2 - 1)
    }

    @Test func themeSwapRecolors() {              // Review Focus 3
        let c = make(); let a = c.layer("head")!.contents as! CGImage
        c.setTheme(CatTheme(fur: .smoke)); let b = c.layer("head")!.contents as! CGImage
        #expect(a !== b)
    }

    @Test func missingAlternatesFallBack() {      // Review Focus 4
        var m = ArtFixture.manifest
        m.parts.removeAll { $0.id == "head-yawn" || $0.id == "head-sleep" }
        let c = make(m)
        var p = Pose(); p.yawn = 1; p.sleepBlend = 1; c.apply(p)
        #expect(c.layer("head")!.opacity > 0.99 && c.layer("mouth-yawn")!.opacity > 0.5)
    }

    // Beyond the brief: raised paws come in front of the face, resting paws sit under the chin.
    // Layer order (not zPosition) decides it, so offscreen snapshots and videos agree with the screen.
    @Test func raisedPawsGoInFrontOfTheHead() {
        let c = make(); var p = Pose()
        func inFront(_ part: String) -> Bool {
            let subs = c.pawContainer.sublayers!, head = c.layer("head")!.superlayer!
            return subs.firstIndex(of: c.layer(part)!.superlayer!)! > subs.firstIndex(of: head)!
        }
        p.pawR.state = .pads; c.apply(p)
        #expect(inFront("paw-pads-R") && inFront("forearm-R") && !inFront("paw-flat-L"))
        p.pawR.state = .flat; c.apply(p)
        #expect(!inFront("paw-flat-R") && !inFront("forearm-R"))
    }

    @Test func raisedPawTurnsWithTheForearm() {
        let c = make(); var p = Pose()
        p.pawR.state = .pads
        p.pawR.elbow = CGPoint(x: 122, y: 100); p.pawR.wrist = CGPoint(x: 118, y: 76); p.pawR.target = CGPoint(x: 117, y: 71)
        c.apply(p)
        // The paw drawing hangs below the wrist as drawn; raised, it must end up beyond the wrist (above it).
        let paw = c.layer("paw-pads-R")!
        let m = CATransform3DGetAffineTransform(paw.superlayer!.transform)
        let centre = CGPoint(x: paw.frame.midX, y: paw.frame.midY).applying(m)
        #expect(centre.y < p.pawR.wrist.y)
    }
}
