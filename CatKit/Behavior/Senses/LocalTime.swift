import Foundation

/// The Mac's local date and time, as numbers only (for seasonal touches). Sent by the app with its
/// regular activity poll.
public struct LocalTime: Stimulus, Equatable {
    public var month: Int
    public var day: Int
    public var secondsIntoDay: Double
    /// The Mac's region is south of the equator (winter in June–August).
    public var southern: Bool

    public init(month: Int, day: Int, secondsIntoDay: Double, southern: Bool) {
        self.month = month
        self.day = day
        self.secondsIntoDay = secondsIntoDay
        self.southern = southern
    }

    /// The Gregorian month, day and time of day at `date` in `timeZone` (whatever calendar the Mac
    /// itself shows), and whether `region` is south of the equator.
    public static func make(at date: Date, timeZone: TimeZone, region: String?) -> LocalTime {
        var calendar = Foundation.Calendar(identifier: .gregorian)
        calendar.timeZone = timeZone
        let c = calendar.dateComponents([.month, .day, .hour, .minute, .second, .nanosecond], from: date)
        let seconds = Double((c.hour ?? 0) * 3600 + (c.minute ?? 0) * 60 + (c.second ?? 0)) + Double(c.nanosecond ?? 0) / 1e9
        return LocalTime(month: c.month ?? 0, day: c.day ?? 0, secondsIntoDay: seconds,
                         southern: Hemisphere.isSouthern(region: region))
    }
}
