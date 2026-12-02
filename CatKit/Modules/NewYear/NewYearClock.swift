import Foundation

/// New Year's Eve time: seconds relative to midnight while the fireworks evening applies.
public enum NewYearClock {
    /// The evening starts at 18:00 and ends at 00:30.
    public static let eveningStart: Double = -6 * 3600
    public static let eveningEnd: Double = 30 * 60

    /// Seconds from the coming (negative) or past (positive) midnight, from 18:00 (−21600) to
    /// 00:30 (+1800), while the fireworks evening applies: Dec 31 into Jan 1, or every evening with
    /// "Always". Nil otherwise, without a date, or with New Year or its fireworks off. Runs smoothly
    /// between the calendar's reports, across the day change too.
    public static func secondsFromMidnight(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        evening(facts, at: t)?.seconds
    }

    /// The seed of every evening's fireworks: the same show each evening, so nothing changes as the
    /// date does at midnight (with "Always" that's every evening, month ends included).
    public static let seed: UInt64 = 1231

    /// `secondsFromMidnight`, with the evening's seed for its fireworks.
    public static func evening(_ facts: BrainFacts, at t: TimeInterval) -> (seconds: Double, seed: UInt64)? {
        let modules = facts.config.modules
        guard modules.isOn(.newYear, default: true), modules[NewYearModule.fireworks] else { return nil }
        let day = facts[CalendarDay.self]
        guard day.known else { return nil }
        let always = modules[NewYearModule.when] == 2
        var s = day.secondsIntoDay(at: t), month = day.month, date = day.day
        if s >= 86400 {   // past midnight, before the new day's report: it's the next day
            s -= 86400
            if month == 12, date == 31 { month = 1; date = 1 } else { date += 1 }
        }
        if s >= 18 * 3600, always || (month == 12 && date == 31) { return (s - 86400, seed) }
        if s <= eveningEnd, always || (month == 1 && date == 1) { return (s, seed) }
        return nil
    }
}
