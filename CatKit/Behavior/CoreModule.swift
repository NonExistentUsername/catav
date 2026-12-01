import Foundation

/// The cat itself: its senses, its mode tree, its spontaneous activities and gestures, and its
/// animation layers. Always on.
public struct CoreModule: BehaviorModule {
    public var id: ModuleID { .core }
    public var title: String { String(localized: "Core") }
    public var summary: String { String(localized: "The cat itself; always on.") }
    public var switchable: Bool { false }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        for spec in ModeTree.standard.specs { catalog.add(spec) }
        for transition in ModeTree.standard.transitions { catalog.add(transition) }
        catalog.add(.lookAround, clip: .lookAround)
        catalog.add(.earTwitch, clip: .earTwitch)
        catalog.add(.groom, clip: .groom)
        catalog.add(.stretch, clip: .stretch)
        catalog.add(.yawn, clip: .yawn)
        catalog.add(.tailCurl, clip: .tailCurl)
        catalog.add(.sitShift, clip: .sitShift)
        catalog.add(.slowBlink, clip: .slowBlink)
        catalog.add(.wave, clip: .wave)
        for clip in [ClipSpec.startle, .gentleWake, .enterTap, .earsFlat, .landing, .settleToSleep, .knead, .bigStretch] {
            catalog.add(clip: clip)
        }
        for layer in LayerSpec.standard { catalog.add(layer: layer) }
        for projection in BehaviorCatalog.standardProjections { catalog.add(projection: projection) }
        for reaction in BehaviorCatalog.standardReactions { catalog.add(reaction: reaction) }
    }
}
