import Foundation

/// Which regions are south of the equator (their winter is June–August).
enum Hemisphere {
    static let southernRegions: Set<String> = [
        "AU", "NZ", "AR", "CL", "UY", "PY", "ZA", "NA", "BW", "LS", "SZ", "MZ", "MG", "BR", "BO", "PE", "FJ",
    ]

    static func isSouthern(region: String?) -> Bool { region.map(southernRegions.contains) ?? false }
}

extension LocalTime {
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

/// The coordinates of a time zone's own city, from macOS's time-zone table (`zone.tab`), so night
/// can be placed without asking where the person is.
public enum ZoneCoordinates {
    nonisolated(unsafe) private static var table: [String: (latitude: Double, longitude: Double)]?
    private static let lock = NSLock()

    public static func lookup(_ identifier: String) -> (latitude: Double, longitude: Double)? {
        lock.lock()
        defer { lock.unlock() }
        if table == nil { table = load() }
        return table?[identifier]
    }

    private static func load() -> [String: (latitude: Double, longitude: Double)] {
        guard let text = try? String(contentsOfFile: "/usr/share/zoneinfo/zone.tab", encoding: .utf8) else { return [:] }
        var out: [String: (latitude: Double, longitude: Double)] = [:]
        for line in text.split(separator: "\n") where !line.hasPrefix("#") {
            let f = line.split(separator: "\t")
            guard f.count >= 3, let c = coordinates(String(f[1])) else { continue }
            out[String(f[2])] = c
        }
        return out
    }

    /// `±DDMM±DDDMM` or `±DDMMSS±DDDMMSS`.
    static func coordinates(_ s: String) -> (latitude: Double, longitude: Double)? {
        guard let split = s.dropFirst().firstIndex(where: { $0 == "+" || $0 == "-" }) else { return nil }
        func angle(_ part: Substring, degrees: Int) -> Double? {
            let sign: Double = part.first == "-" ? -1 : 1
            let digits = Array(part.dropFirst())
            guard digits.count == degrees + 2 || digits.count == degrees + 4 else { return nil }
            func num(_ r: Range<Int>) -> Double? { Double(String(digits[r])) }
            guard let d = num(0..<degrees), let m = num(degrees..<degrees + 2) else { return nil }
            let sec = digits.count == degrees + 4 ? (num(degrees + 2..<degrees + 4) ?? 0) : 0
            return sign * (d + m / 60 + sec / 3600)
        }
        guard let lat = angle(s[s.startIndex..<split], degrees: 2), let lon = angle(s[split...], degrees: 3) else { return nil }
        return (lat, lon)
    }
}
