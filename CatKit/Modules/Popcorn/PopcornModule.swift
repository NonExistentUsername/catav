import Foundation

public extension ModuleID {
    static let popcorn = ModuleID("popcorn")
}

/// Popcorn while the person watches a video: the viewing session, the watching mood, snacking and
/// refills, and the bucket beside the keyboard. Everything popcorn lives in this folder; this is
/// the one place it plugs into a catalog.
public struct PopcornModule: BehaviorModule {
    public var id: ModuleID { .popcorn }
    public var title: String { String(localized: "Popcorn while watching videos") }
    public var summary: String { String(localized: "Snacks beside the keyboard while a video plays.") }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(.watchingVideo)
        catalog.add(Transition(to: .watchingVideo, when: WatchingVideo(), priority: .rest + 20))
        catalog.add(.eatPopcorn, clip: .eatPopcorn)
        catalog.add(.refillPopcorn, clip: .refillPopcorn)
        catalog.add(projection: PopcornProjection())
        catalog.add(prop: .popcornBucket)
        catalog.add(propSource: PopcornBucketSource())
        catalog.add(layer: LayerSpec(name: "popcornMotion") { _, _ in PopcornMotionLayer() }, after: "props")
    }
}
