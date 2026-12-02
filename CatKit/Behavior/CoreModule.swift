import Foundation

/// The cat itself: its senses, its mode tree, its spontaneous activities and gestures, and its
/// animation layers. Always on.
///
///     cat
///     ├─ dragged
///     ├─ asleep            (Sleep)
///     └─ awake
///        ├─ attending      coveringEyes · petting (Petting) · breakNudge (Break reminders)
///        ├─ typing
///        └─ resting        idle · drowsy (Sleep)
public struct CoreModule: BehaviorModule {
    public var id: ModuleID { .core }
    public var title: String { String(localized: "Core") }
    public var summary: String { String(localized: "The cat itself; always on.") }
    public var switchable: Bool { false }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        for spec in [ModeSpec.cat, .awake, .attending, .resting, .dragged, .typing, .idle, .coveringEyes] { catalog.add(spec) }
        catalog.add(.wave)
        for layer in LayerSpec.standard { catalog.add(layer: layer) }
        for projection in BehaviorCatalog.standardProjections { catalog.add(projection: projection) }
        catalog.add(projection: CalendarProjection())
        catalog.add(reaction: LandingRule())
        catalog.add(prop: CapsLockLight())
    }
}
