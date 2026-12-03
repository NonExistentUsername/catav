import Foundation

/// The brain's configuration (a mirror of CatKit's `BrainConfig`): the module switches and options,
/// and whether mirroring is paused. It crosses the C ABI as the contract's `Config`
/// (`BridgeJSON.config`).
public struct BrainConfig: Sendable, Equatable {
    /// The module switches and option values; empty = everything at its default.
    public var modules = ModuleSettings()
    public var mirroringPaused = false
    public init() {}

    /// Sleep's "Fall asleep after" (`SleepModule.fallAsleepAfter`), in seconds.
    public var sleepDelay: TimeInterval {
        get { if case .number(let v)? = modules.values[Self.sleepDelayKey] { v } else { Self.sleepDelayDefault } }
        set { modules.values[Self.sleepDelayKey] = .number(newValue) }
    }

    /// `SleepModule.fallAsleepAfter`'s storage key and default (catav-core's
    /// `SleepModule::FALL_ASLEEP_AFTER`); Task 7's typed keys replace them.
    static let sleepDelayKey = "sleep.fallAsleepAfter"
    static let sleepDelayDefault: TimeInterval = 120
}
