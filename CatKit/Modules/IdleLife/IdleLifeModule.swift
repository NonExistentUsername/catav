import Foundation

public extension ModuleID {
    static let idleLife = ModuleID("idleLife")
}

/// The spontaneous activities of a resting cat, registered in the order the random picker draws them.
public struct IdleLifeModule: BehaviorModule {
    public var id: ModuleID { .idleLife }
    public var title: String { String(localized: "Idle life") }
    public var summary: String { String(localized: "Grooms, stretches, yawns, and watches your pointer.") }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        for activity in [Activity.lookAround, .earTwitch, .groom, .stretch, .yawn, .tailCurl, .sitShift, .slowBlink] {
            catalog.add(activity)
        }
    }
}
