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
        for activity in [Activity.lookAround, .earTwitch, .groom, .stretch, .yawn, .tailCurl, .sitShift, .slowBlink, .wave] {
            catalog.add(activity)
        }
        for clip in [ClipSpec.settleToSleep, .knead, .bigStretch] { catalog.add(clip: clip) }
        for layer in LayerSpec.standard { catalog.add(layer: layer) }
        for projection in BehaviorCatalog.standardProjections { catalog.add(projection: projection) }
        for reaction in BehaviorCatalog.standardReactions { catalog.add(reaction: reaction) }
    }
}
