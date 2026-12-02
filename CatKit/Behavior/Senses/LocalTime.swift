import Foundation

/// The Mac's local date and time, as numbers only (for seasonal touches). Sent by the app with its
/// regular activity poll.
public struct LocalTime: Stimulus, Equatable {
    public var month: Int
    public var day: Int
    public var secondsIntoDay: Double
    /// The Mac's region is south of the equator (winter in June–August).
    public var southern: Bool
    /// Seconds east of UTC now (daylight saving included).
    public var utcOffset: Double
    /// The time zone's own city, from macOS's time-zone table; nil if it isn't there.
    public var zoneLatitude: Double?
    public var zoneLongitude: Double?
    /// Daylight saving is in effect (so the standard offset is an hour less).
    public var daylightSaving: Bool

    public init(month: Int, day: Int, secondsIntoDay: Double, southern: Bool, utcOffset: Double = 0,
                zoneLatitude: Double? = nil, zoneLongitude: Double? = nil, daylightSaving: Bool = false) {
        self.month = month
        self.day = day
        self.secondsIntoDay = secondsIntoDay
        self.southern = southern
        self.utcOffset = utcOffset
        self.zoneLatitude = zoneLatitude
        self.zoneLongitude = zoneLongitude
        self.daylightSaving = daylightSaving
    }

    /// The Gregorian month, day and time of day at `date` in `timeZone` (whatever calendar the Mac
    /// itself shows), and whether `region` is south of the equator.
    public static func make(at date: Date, timeZone: TimeZone, region: String?) -> LocalTime {
        var calendar = Foundation.Calendar(identifier: .gregorian)
        calendar.timeZone = timeZone
        let c = calendar.dateComponents([.month, .day, .hour, .minute, .second, .nanosecond], from: date)
        let seconds = Double((c.hour ?? 0) * 3600 + (c.minute ?? 0) * 60 + (c.second ?? 0)) + Double(c.nanosecond ?? 0) / 1e9
        let zone = ZoneCoordinates.lookup(timeZone.identifier)
        return LocalTime(month: c.month ?? 0, day: c.day ?? 0, secondsIntoDay: seconds,
                         southern: Hemisphere.isSouthern(region: region),
                         utcOffset: Double(timeZone.secondsFromGMT(for: date)),
                         zoneLatitude: zone?.latitude, zoneLongitude: zone?.longitude,
                         daylightSaving: timeZone.isDaylightSavingTime(for: date))
    }
}
