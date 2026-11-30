import Foundation

/// Rolling typing speed and typing "moods" (in the zone, delete spree). Keeps only timestamps.
public struct TypingMetrics: Sendable {
    public static let window: TimeInterval = 60
    public static let maxCountedGap: TimeInterval = 2
    public static let zoneEnter: Double = 70
    public static let zoneExit: Double = 60
    public static let zoneHold: TimeInterval = 5
    public static let spreeCount = 5
    public static let spreeWindow: TimeInterval = 3

    private var charTimes: [TimeInterval] = []
    private var deleteTimes: [TimeInterval] = []
    private var zone = false
    private var aboveSince: TimeInterval?
    private var spreeFired = false

    public init() {}

    public mutating func record(_ e: KeyEvent) {
        if e.producesCharacter, !e.isRepeat {
            charTimes.append(e.time)
            trim(&charTimes, before: e.time - Self.window)
        } else if e.isDelete {
            if let last = deleteTimes.last, e.time - last > Self.spreeWindow { spreeFired = false }
            if deleteTimes.isEmpty { spreeFired = false }
            deleteTimes.append(e.time)
            trim(&deleteTimes, before: e.time - Self.spreeWindow)
        }
    }

    /// Words per minute (chars / 5) over the last minute of *active* typing; gaps count at most 2 s.
    /// `nil` until there are at least 10 characters in the window.
    public func wpm(at t: TimeInterval) -> Double? {
        let times = charTimes.filter { $0 > t - Self.window && $0 <= t }
        guard times.count >= 10 else { return nil }
        var active: TimeInterval = 0
        for i in 1..<times.count { active += min(times[i] - times[i - 1], Self.maxCountedGap) }
        active += min(max(t - times[times.count - 1], 0), Self.maxCountedGap)
        guard active > 0.5 else { return nil }
        return (Double(times.count) / 5) / (active / 60)
    }

    /// Above 70 WPM for 5 s enters the zone; dropping under 60 leaves it.
    public mutating func inZone(at t: TimeInterval) -> Bool {
        let typingNow = charTimes.last.map { t - $0 <= Self.maxCountedGap } ?? false
        let w = typingNow ? (wpm(at: t) ?? 0) : 0
        if zone {
            if w < Self.zoneExit { zone = false; aboveSince = nil }
        } else if w > Self.zoneEnter {
            let since = aboveSince ?? t
            aboveSince = since
            if t - since >= Self.zoneHold { zone = true }
        } else {
            aboveSince = nil
        }
        return zone
    }

    /// True exactly once when 5+ deletes land within 3 s; re-arms after 3 s without a delete.
    public mutating func deleteSpree(at t: TimeInterval) -> Bool {
        let recent = deleteTimes.filter { $0 > t - Self.spreeWindow }
        if recent.isEmpty { return false }
        if recent.count >= Self.spreeCount, !spreeFired {
            spreeFired = true
            return true
        }
        return false
    }

    private func trim(_ a: inout [TimeInterval], before cutoff: TimeInterval) {
        if let i = a.firstIndex(where: { $0 > cutoff }) { a.removeFirst(i) } else { a.removeAll() }
    }
}
