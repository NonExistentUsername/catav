import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct TraitTests {
    static let specs = [
        ModeSpec(id: .cat),
        ModeSpec(id: .awake, parent: .cat, traits: [Breathing(scale: 2)]),
        ModeSpec(id: .typing, parent: .awake, traits: [Blinking(false)]),
        ModeSpec(id: .idle, parent: .awake),
    ]
    static let tree = ModeTree(specs: specs, transitions: [Transition(to: .idle, when: TestAlways(), priority: .fallback)])

    @Test func traitsInheritPerKey() {
        let t = Self.tree
        #expect(t.resolved(.typing)[Breathing.self].scale == 2)
        #expect(t.resolved(.typing)[Blinking.self].on == false)
        #expect(t.resolved(.idle)[Breathing.self].scale == 2)
        #expect(t.resolved(.idle)[Blinking.self].on == true)
        #expect(t.resolved(.cat)[Breathing.self] == Breathing())
    }

    @Test func unsetTraitsUseTheirStandard() {
        let idle = Self.tree.resolved(.idle)
        #expect(idle[Zzz.self].after == nil)
        #expect(idle[StatusText.self].text == "Keeping you company")
        #expect(idle[FrameRatePreference.self] == .calm)
        #expect(idle[UsesPose.self].strategy is NeutralPose)
    }

    @Test func duplicateTraitInOneSpecIsAProblem() {
        let twice = ModeSpec(id: .cat, traits: [Blinking(false), Blinking(true)])
        #expect(!ModeTree.problems(specs: [twice], transitions: []).isEmpty)
        #expect(ModeTree.problems(specs: [ModeSpec(id: .cat, traits: [Blinking(false), Breathing()])], transitions: []).isEmpty)
    }

    /// Every animation trait of a mode, for comparing against the table of today's values.
    private struct Animation: Equatable {
        var breathing = Breathing()
        var earFlicks = EarFlicks(false)
        var blinking = Blinking(true)
        var smoothing = Smoothing()
        var freePaws = FreePaws(halfLife: 0.1)
        var tailSway = TailSway(0.11)
        var zzz = Zzz(after: nil)
        var kneading = Kneading(after: nil)
        var purrTremble = PurrTremble(false)
        var anticipatesGrab = AnticipatesGrab(true)

        init() {}
        init(_ r: ResolvedMode) {
            breathing = r[Breathing.self]; earFlicks = r[EarFlicks.self]; blinking = r[Blinking.self]
            smoothing = r[Smoothing.self]; freePaws = r[FreePaws.self]; tailSway = r[TailSway.self]
            zzz = r[Zzz.self]; kneading = r[Kneading.self]; purrTremble = r[PurrTremble.self]
            anticipatesGrab = r[AnticipatesGrab.self]
        }
    }

    @Test func animationTraitsMatchToday() {
        let tree = BehaviorCatalog.standard.modes
        var asleep = Animation()
        asleep.breathing = Breathing(scale: 1.25, period: 4.3, sighs: true)
        asleep.earFlicks = EarFlicks(true)
        asleep.blinking = Blinking(false)
        asleep.smoothing = Smoothing(eyeHalfLife: 0.25, bodyHalfLife: 0.35)
        asleep.freePaws = FreePaws(halfLife: 0.25)
        asleep.tailSway = TailSway(0.04)
        asleep.zzz = Zzz(after: 1.2)
        asleep.anticipatesGrab = AnticipatesGrab(false)
        var petting = Animation()
        petting.breathing = Breathing(scale: 1.3)
        petting.purrTremble = PurrTremble(true)
        petting.kneading = Kneading(after: 2.5)
        var covering = Animation()
        covering.blinking = Blinking(false)
        var dragged = Animation()
        dragged.anticipatesGrab = AnticipatesGrab(false)
        #expect(Animation(tree.resolved(.asleep)) == asleep)
        #expect(Animation(tree.resolved(.petting)) == petting)
        #expect(Animation(tree.resolved(.coveringEyes)) == covering)
        #expect(Animation(tree.resolved(.dragged)) == dragged)
        for leaf in [Mode.idle, .typing, .drowsy, .breakNudge] { #expect(Animation(tree.resolved(leaf)) == Animation(), "\(leaf)") }
    }
}
