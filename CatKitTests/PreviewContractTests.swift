import Foundation
import Testing
@testable import CatKit

/// Every feature's Settings previews, held to what they say they show.
@MainActor
@Suite struct PreviewContractTests {
    @Test func theScenesEachFeatureOffers() {
        let expected: [ModuleID: [String]] = [
            .sleep: ["fallAsleep", "wake"],
            .routines: ["eat", "wash", "paperClip", "litter"],
            .welcomeBack: ["back"],
            .nightEyes: ["nightfall", "night"],
            .battery: ["low", "flat", "pluggedIn"],
            .music: ["music", "headphones"],
            .idleLife: ["stretch", "yawn", "groom", "slowBlink", "lookAround", "earTwitch", "tailCurl", "sitShift"],
            .petting: ["stroke"],
            .reactions: ["zone", "deleteSpree", "enterTap", "copyPaste", "save", "heldKey", "capsLock"],
            .dozing: ["nodOff", "caught"],
            .breakReminders: ["nudge"],
            .popcorn: ["popcorn", "tea"],
            .headphones: ["putOn"],
            .keyboardBacklight: ["glow"],
            .christmas: ["hatAndSnow", "shake"],
            .newYear: ["garland", "fireworks", "midnight"],
        ]
        for m in BehaviorCatalog.standard.modules {
            guard let ids = expected[m.id] else { continue }
            #expect(m.previews.map(\.id) == ids, "\(m.id)")
        }
    }

    @Test func everyFeatureInSettingsHasAPreview() {
        for m in BehaviorCatalog.standard.settingsOrder {
            #expect(!m.previews.isEmpty, "\(m.id) has no preview")
        }
    }

    /// The person's own long timings don't stall the scenes that stage a wait (Review Focus 3).
    @Test func scenesStageTheirOwnTimings() {
        var options = ModuleSettings()
        options[SleepModule.fallAsleepAfter] = 900
        options[DozingModule.after] = 5400
        options[BreakRemindersModule.every] = 5400
        let staged: Set<ModuleID> = [.sleep, .dozing, .breakReminders]
        var played = 0
        for module in BehaviorCatalog.standard.modules where staged.contains(module.id) {
            for preview in module.previews {
                let player = PreviewPlayer(preview, of: module.id, options: options, theme: .ink,
                                           geometry: .make(.ansi), clock: .manual)
                player.start()
                player.view.advance(by: preview.length, fps: 60)
                #expect(player.isDone, "\(module.id).\(preview.id) reached \(player.reached) of \(preview.shows)")
                played += 1
            }
        }
        #expect(played == 5)
    }

    /// A scene shows its subject even when the person switched that part off (spec §5: whatever a
    /// scene must have on to show itself is forced on, in the sandbox only).
    @Test func everyPreviewShowsItsSubjectWithItsTogglesOff() {
        for module in BehaviorCatalog.standard.modules {
            var options = ModuleSettings()
            for spec in module.settings { if case .toggle = spec.kind { options[spec: spec] = .bool(false) } }
            for preview in module.previews {
                let player = PreviewPlayer(preview, of: module.id, options: options, theme: .ink,
                                           geometry: .make(.ansi), clock: .manual)
                player.start()
                player.view.advance(by: preview.length, fps: 30)
                #expect(player.isDone, "\(module.id).\(preview.id) with toggles off reached \(player.reached) of \(preview.shows)")
            }
        }
    }

    /// With Reduce Motion on (the stage follows the system, as the desktop cat does), every scene
    /// still reaches what it shows.
    @Test func everyPreviewShowsWhatItPromisesWithReducedMotion() {
        for module in BehaviorCatalog.standard.modules {
            for preview in module.previews {
                let player = PreviewPlayer(preview, of: module.id, options: ModuleSettings(), theme: .ink,
                                           geometry: .make(.ansi), clock: .manual, reduceMotion: true)
                #expect(player.view.reduceMotion)
                player.start()
                player.view.advance(by: preview.length, fps: 30)
                #expect(player.isDone, "\(module.id).\(preview.id) with Reduce Motion reached \(player.reached) of \(preview.shows)")
            }
        }
    }

    /// Plays every preview as the stage would (default options, the fixed seed) at a display rate.
    @Test(arguments: [30.0, 60.0])
    func everyPreviewShowsWhatItPromises(fps: Double) {
        for module in BehaviorCatalog.standard.modules {
            for preview in module.previews {
                let player = PreviewPlayer(preview, of: module.id, options: ModuleSettings(), theme: .ink,
                                           geometry: .make(.ansi), clock: .manual)
                player.start()
                player.view.advance(by: preview.length, fps: fps)
                #expect(player.isDone, "\(module.id).\(preview.id) reached \(player.reached) of \(preview.shows)")
            }
        }
    }
}
