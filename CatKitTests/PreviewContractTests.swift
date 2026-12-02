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
        ]
        for m in BehaviorCatalog.standard.modules {
            guard let ids = expected[m.id] else { continue }
            #expect(m.previews.map(\.id) == ids, "\(m.id)")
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
