import Foundation

/// A day's sun at a place: sunrise and sunset in seconds into the local day, or no sunset at all.
public enum SunDay: Equatable, Sendable {
    case normal(sunrise: Double, sunset: Double)
    case polarDay
    case polarNight
}

/// Sunrise and sunset (NOAA's solar formulas, the official zenith of 90.833°). The year is taken as
/// a common one: under two minutes off.
public enum Sun {
    public static func day(month: Int, day: Int, utcOffset: Double, latitude: Double, longitude: Double) -> SunDay {
        let starts = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
        let n = Double(starts[min(max(month, 1), 12) - 1] + day)
        let g = 2 * Double.pi / 365 * (n - 1)
        let eqtime = 229.18 * (0.000075 + 0.001868 * cos(g) - 0.032077 * sin(g) - 0.014615 * cos(2 * g) - 0.040849 * sin(2 * g))
        let decl = 0.006918 - 0.399912 * cos(g) + 0.070257 * sin(g) - 0.006758 * cos(2 * g) + 0.000907 * sin(2 * g)
            - 0.002697 * cos(3 * g) + 0.00148 * sin(3 * g)
        let lat = latitude * .pi / 180
        let x = cos(90.833 * .pi / 180) / (cos(lat) * cos(decl)) - tan(lat) * tan(decl)
        if x > 1 { return .polarNight }
        if x < -1 { return .polarDay }
        let ha = acos(x) * 180 / .pi
        func local(_ minutesUTC: Double) -> Double {
            let s = minutesUTC * 60 + utcOffset
            return (s.truncatingRemainder(dividingBy: 86400) + 86400).truncatingRemainder(dividingBy: 86400)
        }
        return .normal(sunrise: local(720 - 4 * (longitude + ha) - eqtime), sunset: local(720 - 4 * (longitude - ha) - eqtime))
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
