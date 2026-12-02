import Foundation
import Testing
@testable import CatKit

/// Every feature's Settings previews, held to what they say they show.
@MainActor
@Suite struct PreviewContractTests {
    @Test func theScenesEachFeatureOffers() {
        let expected: [ModuleID: [String]] = [
            .sleep: ["fallAsleep", "wake"],
            .routines: ["eat", "wash", "litter"],
            .idleLife: ["stretch", "yawn", "groom", "slowBlink", "lookAround", "earTwitch", "tailCurl", "sitShift"],
            .petting: ["stroke"],
            .reactions: ["zone", "deleteSpree", "enterTap"],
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
