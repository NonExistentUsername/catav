import Foundation
import IOKit.ps

/// The internal battery's level (0 … 1) and whether the Mac is on the charger; nil level on a Mac
/// without a battery. Public IOKit power-source calls, no permission needed.
struct BatteryReading: Equatable {
    var level: Double?
    var charging: Bool

    /// Worth telling the cat: a whole percent's change, or the charger going in or out.
    static func changed(_ old: BatteryReading?, _ new: BatteryReading) -> Bool {
        guard let old else { return true }
        if old.charging != new.charging || (old.level == nil) != (new.level == nil) { return true }
        return abs((old.level ?? 0) - (new.level ?? 0)) >= 0.01
    }
}

@MainActor
final class BatterySensor {
    func read() -> BatteryReading {
        guard let info = IOPSCopyPowerSourcesInfo()?.takeRetainedValue(),
              let list = IOPSCopyPowerSourcesList(info)?.takeRetainedValue() as? [CFTypeRef] else {
            return BatteryReading(level: nil, charging: false)
        }
        for source in list {
            guard let d = IOPSGetPowerSourceDescription(info, source)?.takeUnretainedValue() as? [String: Any],
                  d[kIOPSTypeKey] as? String == kIOPSInternalBatteryType,
                  let current = d[kIOPSCurrentCapacityKey] as? Int, let max = d[kIOPSMaxCapacityKey] as? Int, max > 0 else { continue }
            let onCharger = d[kIOPSPowerSourceStateKey] as? String == kIOPSACPowerValue
            return BatteryReading(level: Double(current) / Double(max), charging: onCharger)
        }
        return BatteryReading(level: nil, charging: false)
    }
}
