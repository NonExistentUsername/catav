import Foundation

public extension ModuleID {
    static let battery = ModuleID("battery")
}

/// The laptop's battery: the cat droops when it runs low, flops when it's nearly empty, and perks up
/// when the charger goes in. Nothing on a Mac without a battery.
public struct BatteryModule: BehaviorModule {
    public var id: ModuleID { .battery }
    public var title: String { String(localized: "Battery") }
    public var summary: String { String(localized: "Droops when your battery runs low; perks up when plugged in.") }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: BatteryProjection())
        catalog.add(.batteryLow)
        catalog.add(.batteryFlat)
        catalog.add(reaction: PlugInRule())
        catalog.add(prop: ChargingBolt())
    }
}
