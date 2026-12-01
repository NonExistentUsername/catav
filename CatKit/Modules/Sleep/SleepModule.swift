import Foundation

public extension ModuleID {
    static let sleep = ModuleID("sleep")
}

/// Dozing off: drowsy when the person is away, asleep after a while (or on Nap Now), and the startle or gentle wake.
public struct SleepModule: BehaviorModule {
    public var id: ModuleID { .sleep }
    public var title: String { String(localized: "Sleep") }
    public var summary: String { String(localized: "Dozes off when you're away; sleepier at bedtime.") }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(.asleep)
        catalog.add(.drowsy)
        catalog.add(clip: .settleToSleep)
    }
}
