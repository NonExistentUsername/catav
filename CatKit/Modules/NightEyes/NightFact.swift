import Foundation

/// How dark it is where the cat is (0 day … 1 night), from the date, the time and a place.
public struct Night: Fact, Equatable {
    public var amount: Double = 0
    public static let initial = Night()
}

/// Keeps `Night`: dark from sunset to sunrise, fading over 40 minutes around each (20 either side).
/// The place: the one the person set, else the time zone's city, else 45° on the person's hemisphere
/// at the longitude of the standard UTC offset.
public struct NightProjection: Projection {
    static let fade: Double = 1200

    public init() {}

    public func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        let a = Self.amount(facts[CalendarDay.self], facts.config.modules, at: t)
        if a != facts[Night.self].amount { facts[Night.self].amount = a }
    }

    static func amount(_ day: CalendarDay, _ m: ModuleSettings, at t: TimeInterval) -> Double {
        if m[NightEyesModule.when] == 1 { return 1 }
        guard day.known else { return 0 }
        let lat: Double, lon: Double
        if m[NightEyesModule.located] {
            (lat, lon) = (m[NightEyesModule.latitude], m[NightEyesModule.longitude])
        } else if let zl = day.zoneLatitude, let zo = day.zoneLongitude {
            (lat, lon) = (zl, zo)
        } else {
            lat = day.southern ? -45 : 45
            lon = (day.utcOffset - (day.daylightSaving ? 3600 : 0)) / 240
        }
        let s = day.secondsIntoDay(at: t).truncatingRemainder(dividingBy: 86400)
        switch Sun.day(month: day.month, day: day.day, utcOffset: day.utcOffset, latitude: lat, longitude: lon) {
        case .polarDay: return 0
        case .polarNight: return 1
        case let .normal(rise, set):
            func ramp(_ edge: Double) -> Double { min(1, max(0, (s - (edge - fade)) / (2 * fade))) }
            let dusk = ramp(set), dawn = 1 - ramp(rise)
            // Daylight runs from sunrise to sunset; across midnight when the place is far from the clock's zone.
            return rise < set ? max(dusk, dawn) : min(dusk, dawn)
        }
    }
}
