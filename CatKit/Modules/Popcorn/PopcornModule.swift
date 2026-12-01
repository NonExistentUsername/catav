import Foundation

/// Popcorn while the person watches a video: the viewing session, the watching mood, snacking and
/// refills, and the bucket beside the keyboard. Everything popcorn lives in this folder; this is
/// the one place it plugs into a catalog.
public enum PopcornModule {
    public static func adding(to catalog: BehaviorCatalog) -> BehaviorCatalog {
        let modes = catalog.modes
            .adding(.watchingVideo)
            .adding(transition: Transition(to: .watchingVideo, when: WatchingVideo(), priority: .rest + 20))
        return catalog
            .with(modes: modes)
            .adding(.eatPopcorn, clip: .eatPopcorn)
            .adding(.refillPopcorn, clip: .refillPopcorn)
            .adding(projection: PopcornProjection())
            .adding(prop: .popcornBucket)
            .adding(propSource: PopcornBucketSource())
            .adding(layer: LayerSpec(name: "popcornMotion") { _, _ in PopcornMotionLayer() }, after: "props")
    }
}
