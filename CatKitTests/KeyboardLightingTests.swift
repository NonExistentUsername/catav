import CoreGraphics
import Foundation
import QuartzCore
import Testing
@testable import CatKit

// Test-only prop that lights the keyboard: a backlight and the "1" key in gold.
private let testLight = PropID("testLight")
private let gold = RGBA(0xF6D27A)
private struct LightProp: Prop {
    var id: PropID { testLight }
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { nil }
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing { LightDrawing() }
}
@MainActor private final class LightDrawing: PropDrawing {
    let parts: [PropPart] = []
    private(set) var lighting: KeyboardLighting?
    func apply(_ pose: PropPose) { lighting = KeyboardLighting(backlight: 0.8 * pose.shown, keys: [.one: gold]) }
}

@MainActor @Suite struct KeyboardLightingTests {
    private func renderer() -> CatRenderer {
        CatRenderer(geometry: .make(.ansi), theme: .ink, catalog: BehaviorCatalog.standard.adding(prop: LightProp()))
    }
    private func lit(_ r: CatRenderer, _ on: Bool) {
        var pose = Pose()
        pose.props = on ? [PropPose(id: testLight, fill: 1, shown: 1, drop: 0)] : []
        r.apply(pose)
    }

    @Test func lightingPropLightsTheKeyboard() {
        let r = renderer()
        #expect(r.keyboardBacklight == 0 && r.litKeys.isEmpty)
        lit(r, true)
        #expect(abs(r.keyboardBacklight - 0.8) < 1e-6)
        #expect(r.litKeys == [.one: gold])
        #expect(r.keyFill(.one) == gold.cgColor)
        lit(r, false)
        #expect(r.keyboardBacklight == 0 && r.litKeys.isEmpty)
        #expect(r.keyFill(.one) == CatTheme.ink.palette.kbKey.cgColor)
    }

    @Test func aPressOnALitKeyShowsThenTheLightReturns() {   // Review Focus 3 (engine plan)
        let r = renderer()
        lit(r, true)
        r.setKey(.one, down: true)
        #expect(r.keyFill(.one) == CatTheme.ink.palette.keyDown.cgColor)
        r.setKey(.one, down: false)
        #expect(r.keyFill(.one) == gold.cgColor)
    }

    @Test func backlightGlowsTheLegendsAndTheGaps() {
        let r = renderer()
        let plain = r.legendColor(.a)
        lit(r, true)
        #expect(r.underglowOpacity > 0)
        #expect(r.legendColor(.a) != plain)
        #expect(r.underglowHasShadowPath)              // no offscreen shadow pass
        #expect(r.labelShadowOpacity(.a) == 0)          // legends glow by color, not by shadow
        lit(r, false)
        #expect(r.underglowOpacity == 0)
        #expect(r.legendColor(.a) == plain)
    }

    @Test func backlightRepaintsOnlyOnVisibleSteps() {   // energy: a fading backlight doesn't repaint every frame
        let r = renderer()
        r.setLighting(backlight: 0.5, keys: [:])
        let n = r.legendRepaints
        r.setLighting(backlight: 0.505, keys: [:])
        #expect(r.legendRepaints == n)
        r.setLighting(backlight: 0.7, keys: [:])
        #expect(r.legendRepaints > n)
    }
}
