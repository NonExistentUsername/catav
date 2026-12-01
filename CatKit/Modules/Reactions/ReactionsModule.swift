import Foundation

public extension ModuleID {
    static let reactions = ModuleID("reactions")
}

/// Quick reactions to how the person types: a nod at Return, ears flat after a delete spree.
public struct ReactionsModule: BehaviorModule {
    public var id: ModuleID { .reactions }
    public var title: String { String(localized: "Reactions to typing") }
    public var summary: String { String(localized: "Ears forward when you're in the zone, flattened after a run of deletes.") }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(reaction: EnterTapRule())
        catalog.add(reaction: DeleteSpreeRule())
    }
}
