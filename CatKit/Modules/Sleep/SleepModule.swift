import Foundation

public extension ModuleID {
    static let sleep = ModuleID("sleep")
}

/// Dozing off: drowsy when the person is away, asleep after a while (or on Nap Now), and the startle or gentle wake.
public struct SleepModule: BehaviorModule {
    public var id: ModuleID { .sleep }
    public var title: String { String(localized: "Sleep") }
    public var summary: String { String(localized: "Dozes off when you're away; sleepier at bedtime.") }

    /// Seconds without input before the cat falls asleep (halved at bedtime; drowsy at half that, at most a minute).
    public static let fallAsleepAfter = SettingKey<Double>(.sleep, "fallAsleepAfter", default: 120)
    public static let bedtime = SettingKey<Bool>(.sleep, "bedtime", default: true)
    /// Minutes from midnight.
    public static let bedtimeStart = SettingKey<Double>(.sleep, "bedtimeStart", default: 23 * 60)
    public static let bedtimeEnd = SettingKey<Double>(.sleep, "bedtimeEnd", default: 6 * 60)

    /// Whether it's bedtime at this minute of the day: Sleep on, Bedtime on, and inside From–To
    /// (which wraps past midnight when From is later than To).
    public static func isBedtime(_ settings: ModuleSettings, minuteOfDay m: Int) -> Bool {
        guard settings.isOn(.sleep, default: true), settings[bedtime] else { return false }
        let start = Int(settings[bedtimeStart]), end = Int(settings[bedtimeEnd])
        return start <= end ? (m >= start && m < end) : (m >= start || m < end)
    }

    public var settings: [SettingSpec] {
        [
            SettingSpec(Self.fallAsleepAfter, title: String(localized: "Fall asleep after"), kind: .choice([
                (String(localized: "30 seconds"), 30), (String(localized: "1 minute"), 60),
                (String(localized: "2 minutes"), 120), (String(localized: "3 minutes"), 180),
                (String(localized: "5 minutes"), 300), (String(localized: "10 minutes"), 600),
                (String(localized: "15 minutes"), 900),
            ])),
            SettingSpec(Self.bedtime, title: String(localized: "Bedtime")),
            SettingSpec(Self.bedtimeStart, title: String(localized: "From"), kind: .timeOfDay, shownWhen: Self.bedtime),
            SettingSpec(Self.bedtimeEnd, title: String(localized: "To"), kind: .timeOfDay, shownWhen: Self.bedtime),
        ]
    }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(.asleep)
        catalog.add(.drowsy)
        catalog.add(clip: .settleToSleep)
    }
}
