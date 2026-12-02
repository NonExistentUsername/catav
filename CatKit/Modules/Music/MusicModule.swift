import Foundation

public extension ModuleID {
    static let music = ModuleID("music")
}

/// Music: while a music app (or a browser, with no video and no call) plays, the cat bobs along when
/// it isn't typing; with headphones on, it closes its eyes and sways.
public struct MusicModule: BehaviorModule {
    public var id: ModuleID { .music }
    public var title: String { String(localized: "Music") }
    public var summary: String { String(localized: "Bobs along when music plays.") }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: MusicProjection())
        catalog.add(.listening)
        catalog.add(.listeningWithHeadphones)
        catalog.add(layer: LayerSpec(name: "musicBob") { _, _ in MusicBobLayer() }, after: "modePose")
    }
}
