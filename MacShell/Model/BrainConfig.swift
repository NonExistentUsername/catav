import Foundation

/// The brain's configuration (a mirror of CatKit's `BrainConfig`): the module switches and options,
/// and whether mirroring is paused. It crosses the C ABI as the contract's `Config`
/// (`BridgeJSON.config`).
public struct BrainConfig: Sendable, Equatable {
    /// The module switches and option values; empty = everything at its default.
    public var modules = ModuleSettings()
    public var mirroringPaused = false
    public init() {}

    /// Sleep › "Fall asleep after", in seconds.
    public var sleepDelay: TimeInterval {
        get { modules[SleepModule.fallAsleepAfter] }
        set { modules[SleepModule.fallAsleepAfter] = newValue }
    }
}
