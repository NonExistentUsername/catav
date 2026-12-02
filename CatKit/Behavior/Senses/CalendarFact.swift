import Foundation

/// Today, from the Mac's local date. Unknown until the app first says (then nothing is seasonal).
/// Named `CalendarDay` so it doesn't shadow Foundation's `Calendar`.
public struct CalendarDay: Fact, Equatable {
    public var known = false
    public var month = 0
    public var day = 0
    public var secondsIntoDay: Double = 0
    public var southern = false
    public var utcOffset: Double = 0
    public var zoneLatitude: Double?
    public var zoneLongitude: Double?
    public var daylightSaving = false
    /// The brain time of the report, so the time of day runs on between reports.
    public var reportedAt: TimeInterval = 0

    public static let initial = CalendarDay()

    /// Seconds into the day at brain time `t`, running on from the last report (past 86400 when a
    /// report of the new day hasn't come yet).
    public func secondsIntoDay(at t: TimeInterval) -> Double { secondsIntoDay + max(0, t - reportedAt) }

    /// Meteorological winter: December–February in the north, June–August in the south.
    public var isWinter: Bool {
        guard known else { return false }
        return southern ? (6...8).contains(month) : [12, 1, 2].contains(month)
    }

    /// Whether today is within the dates, inclusive; a range that wraps past New Year works.
    public func within(from: (month: Int, day: Int), through: (month: Int, day: Int)) -> Bool {
        guard known else { return false }
        let today = month * 100 + day, start = from.month * 100 + from.day, end = through.month * 100 + through.day
        return start <= end ? (today >= start && today <= end) : (today >= start || today <= end)
    }

    /// Seconds left before midnight when today is that date; nil on any other date.
    public func secondsUntilMidnightEnding(month m: Int, day d: Int) -> Double? {
        guard known, month == m, day == d else { return nil }
        return 86400 - secondsIntoDay
    }
}

/// Keeps `CalendarDay` from `LocalTime`.
public struct CalendarProjection: Projection {
    public init() {}
    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let s = stimulus as? LocalTime else { return }
        facts[CalendarDay.self] = CalendarDay(known: true, month: s.month, day: s.day, secondsIntoDay: s.secondsIntoDay,
                                              southern: s.southern, utcOffset: s.utcOffset, zoneLatitude: s.zoneLatitude,
                                              zoneLongitude: s.zoneLongitude, daylightSaving: s.daylightSaving, reportedAt: t)
    }
}

/// Which regions are south of the equator (their winter is June–August).
public enum Hemisphere {
    static let southernRegions: Set<String> = [
        "AU", "NZ", "AR", "CL", "UY", "PY", "ZA", "NA", "BW", "LS", "SZ", "MZ", "MG", "BR", "BO", "PE", "FJ",
    ]

    public static func isSouthern(region: String?) -> Bool { region.map(southernRegions.contains) ?? false }
}
