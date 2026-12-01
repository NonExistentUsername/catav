import Foundation

/// One day of typing, as counts only. Never which keys, never text.
public struct DayStats: Codable, Sendable, Equatable {
    public var day: String
    public var keys: Int = 0
    public var activeSeconds: Double = 0
    public var wpmSum: Double = 0
    public var wpmCount: Int = 0
    public var peakWPM: Double = 0

    public init(day: String) { self.day = day }

    public var averageWPM: Double? { wpmCount > 0 ? wpmSum / Double(wpmCount) : nil }
}

public struct WeeklyRecap: Sendable, Equatable {
    public var keys: Int
    public var previousWeekKeys: Int
    public var bestDay: String?
    public var averageWPM: Double?
}

/// Local typing statistics, kept for a year in a small JSON file.
public final class StatsStore: @unchecked Sendable {
    public static let retentionDays = 365
    public static let streakThreshold = 500
    public static let activeGap: TimeInterval = 2

    private struct File: Codable {
        var version = 1
        var days: [DayStats]
    }

    private let fileURL: URL?
    private let calendar: Calendar
    private var days: [String: DayStats] = [:]
    private var lastKeyAt: Date?
    private let lock = NSLock()

    public init(fileURL: URL?, calendar: Calendar = .current) {
        self.fileURL = fileURL
        self.calendar = calendar
    }

    /// Default location: ~/Library/Application Support/Catav/stats.json
    public static var defaultURL: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent("Catav", isDirectory: true).appendingPathComponent("stats.json")
    }

    public var allDays: [DayStats] { lock.withLock { days.values.sorted { $0.day < $1.day } } }

    // MARK: Recording

    public func recordKey(at date: Date, producesCharacter: Bool) {
        lock.withLock {
            let key = dayKey(date)
            var d = days[key] ?? DayStats(day: key)
            d.keys += 1
            if let last = lastKeyAt, dayKey(last) == key {
                let gap = date.timeIntervalSince(last)
                if gap > 0, gap < Self.activeGap { d.activeSeconds += gap }
            }
            lastKeyAt = date
            days[key] = d
            prune(now: date)
        }
    }

    public func recordWPM(_ wpm: Double, at date: Date) {
        guard wpm.isFinite, wpm > 0 else { return }
        lock.withLock {
            let key = dayKey(date)
            var d = days[key] ?? DayStats(day: key)
            d.wpmSum += wpm
            d.wpmCount += 1
            d.peakWPM = max(d.peakWPM, wpm)
            days[key] = d
        }
    }

    // MARK: Queries

    public func today(_ now: Date) -> DayStats {
        lock.withLock { days[dayKey(now)] ?? DayStats(day: dayKey(now)) }
    }

    /// Seven days ending on `date` (oldest first), zero-filled.
    public func week(endingOn date: Date) -> [DayStats] {
        lock.withLock {
            (0..<7).reversed().map { back in
                let d = calendar.date(byAdding: .day, value: -back, to: date)!
                return days[dayKey(d)] ?? DayStats(day: dayKey(d))
            }
        }
    }

    /// Consecutive days with at least `threshold` keys, counting today only once it qualifies.
    public func streak(asOf date: Date, threshold: Int = StatsStore.streakThreshold) -> Int {
        lock.withLock {
            var cursor = date
            if (days[dayKey(cursor)]?.keys ?? 0) < threshold {
                cursor = calendar.date(byAdding: .day, value: -1, to: cursor)!
            }
            var count = 0
            while (days[dayKey(cursor)]?.keys ?? 0) >= threshold {
                count += 1
                cursor = calendar.date(byAdding: .day, value: -1, to: cursor)!
            }
            return count
        }
    }

    /// On Mondays: a summary of the week that just ended (Mon–Sun) and the one before it.
    public func recap(for date: Date) -> WeeklyRecap? {
        guard calendar.component(.weekday, from: date) == 2 else { return nil }
        let lastWeek = (1...7).map { calendar.date(byAdding: .day, value: -$0, to: date)! }
        let weekBefore = (8...14).map { calendar.date(byAdding: .day, value: -$0, to: date)! }
        return lock.withLock {
            let stats = lastWeek.compactMap { days[dayKey($0)] }
            let keys = stats.reduce(0) { $0 + $1.keys }
            guard keys > 0 else { return nil }
            let prev = weekBefore.compactMap { days[dayKey($0)] }.reduce(0) { $0 + $1.keys }
            let best = stats.max { $0.keys < $1.keys }?.day
            let sum = stats.reduce(0.0) { $0 + $1.wpmSum }, count = stats.reduce(0) { $0 + $1.wpmCount }
            return WeeklyRecap(keys: keys, previousWeekKeys: prev, bestDay: best,
                               averageWPM: count > 0 ? sum / Double(count) : nil)
        }
    }

    // MARK: Persistence

    public func reset() {
        lock.withLock {
            days.removeAll()
            lastKeyAt = nil
        }
        try? save()
    }

    public func save() throws {
        guard let url = fileURL else { return }
        let data = try lock.withLock {
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.sortedKeys]
            return try encoder.encode(File(days: days.values.sorted { $0.day < $1.day }))
        }
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try data.write(to: url, options: .atomic)
    }

    public func load() throws {
        guard let url = fileURL, FileManager.default.fileExists(atPath: url.path) else { return }
        let file = try JSONDecoder().decode(File.self, from: Data(contentsOf: url))
        lock.withLock {
            days = Dictionary(file.days.map { ($0.day, $0) }, uniquingKeysWith: { a, _ in a })
        }
    }

    // MARK: Internals

    private func dayKey(_ date: Date) -> String {
        let c = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
    }

    private func prune(now: Date) {
        guard let cutoff = calendar.date(byAdding: .day, value: -Self.retentionDays, to: now) else { return }
        let cutoffKey = dayKey(cutoff)
        days = days.filter { $0.key > cutoffKey }
    }
}
