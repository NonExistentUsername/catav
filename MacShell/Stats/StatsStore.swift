import Foundation

// Mirrors of CatKit's `DayStats`, `WeeklyRecap` and `StatsStore` (CatKit/Stats/StatsStore.swift), by
// the same names, for the Mac app on the Rust core. The file, the lock and the calendar stay here;
// the counting, the queries and the typing speed (CatKit's `TypingMetrics`, which `AppModel` kept
// beside the store) are the core's, behind one `RustStats`. A file 1.0.0 wrote loads unchanged; on
// a calendar that isn't Gregorian, its days are re-keyed to their Gregorian dates (`load`).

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

public struct WeeklyRecap: Sendable, Equatable, Decodable {
    public var keys: Int
    public var previousWeekKeys: Int
    public var bestDay: String?
    public var averageWPM: Double?
}

/// A local calendar day, Gregorian (the core's `LocalDay`).
struct LocalDay: Equatable {
    var year, month, day: Int32
}

/// Local typing statistics, kept for a year in a small JSON file, and the typing speed.
public final class StatsStore: @unchecked Sendable {
    private let fileURL: URL?
    /// Turns dates into the core's days: Gregorian, in the given calendar's time zone.
    private let calendar: Calendar
    /// The calendar given, when it isn't Gregorian: 1.0.0 named its days in it (see `load`).
    private let namingCalendar: Calendar?
    private var book = RustStats()
    private let lock = NSLock()

    /// Days are Gregorian dates in `calendar`'s time zone: the core counts Gregorian days, so
    /// another calendar (Buddhist, Japanese) gives its time zone, and reads 1.0.0's file.
    public init(fileURL: URL?, calendar: Calendar = .current) {
        self.fileURL = fileURL
        if calendar.identifier == .gregorian {
            self.calendar = calendar
            namingCalendar = nil
        } else {
            var gregorian = Calendar(identifier: .gregorian)
            gregorian.timeZone = calendar.timeZone
            self.calendar = gregorian
            namingCalendar = calendar
        }
    }

    /// Default location: ~/Library/Application Support/Catav/stats.json
    public static var defaultURL: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent("Catav", isDirectory: true).appendingPathComponent("stats.json")
    }

    // MARK: Recording

    /// Every key as it comes, as CatKit's `AppModel` handed keys to its store and metrics: a press
    /// that isn't an auto-repeat counts toward the day's keys and active time and, if it types a
    /// character, toward the typing speed. Its characters go to the core for this call only.
    public func recordKey(_ e: KeyEvent, at date: Date) {
        let day = localDay(date)
        lock.withLock { book.recordKey(e, on: day, at: date.timeIntervalSinceReferenceDate) }
    }

    public func recordWPM(_ wpm: Double, at date: Date) {
        let day = localDay(date)
        lock.withLock { book.recordWPM(wpm, on: day) }
    }

    /// Words per minute over the last minute of active typing, on the clock keys were recorded
    /// with; nil until there are 10 characters in the minute.
    public func wpm(at date: Date) -> Double? {
        lock.withLock { book.wpm(at: date.timeIntervalSinceReferenceDate) }
    }

    // MARK: Queries

    public func today(_ now: Date) -> DayStats { report(now)?.today ?? DayStats(day: "") }

    /// Seven days ending on `date` (oldest first), zero-filled.
    public func week(endingOn date: Date) -> [DayStats] { report(date)?.week ?? [] }

    /// Consecutive days with at least 500 keys, counting today only once it qualifies.
    public func streak(asOf date: Date) -> Int { report(date)?.streak ?? 0 }

    /// On Mondays: a summary of the week that just ended (Mon–Sun) and the one before it.
    public func recap(for date: Date) -> WeeklyRecap? { report(date)?.recap }

    // MARK: Persistence

    public func reset() {
        lock.withLock { book.reset() }
        try? save()
    }

    public func save() throws {
        guard let url = fileURL else { return }
        guard let json = lock.withLock({ book.json() }) else { throw CocoaError(.fileWriteUnknown) }
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data(json.utf8).write(to: url, options: .atomic)
    }

    /// The file's days replace the book's; the active-time gap and the typing speed start over
    /// (`AppModel` loads once, before any key). On a calendar that isn't Gregorian, 1.0.0's file
    /// (version 1) has its days re-keyed to their Gregorian dates first; the next save writes
    /// version 2, which loads as it is.
    public func load() throws {
        guard let url = fileURL, FileManager.default.fileExists(atPath: url.path) else { return }
        let data = try Data(contentsOf: url)
        let text = if let namingCalendar {
            Self.gregorianFile(data, namedIn: namingCalendar, gregorian: calendar)
        } else {
            String(data: data, encoding: .utf8)
        }
        guard let text, let loaded = RustStats(json: text) else { throw CocoaError(.fileReadCorruptFile) }
        lock.withLock { book = loaded }
    }

    // MARK: Internals

    /// nil only for a date outside years 1…9999.
    private func report(_ date: Date) -> RustStats.Report? {
        let day = localDay(date)
        return lock.withLock { book.report(on: day) }
    }

    private func localDay(_ date: Date) -> LocalDay {
        let c = calendar.dateComponents([.year, .month, .day], from: date)
        return LocalDay(year: Int32(clamping: c.year ?? 0), month: Int32(clamping: c.month ?? 0), day: Int32(clamping: c.day ?? 0))
    }
}

// MARK: - 1.0.0's calendars

extension StatsStore {
    /// The file version whose days are Gregorian dates: what the core writes
    /// (`catav_stats_to_json`). CatKit's 1.0.0 wrote 1, naming each day in `Calendar.current`.
    static let gregorianFileVersion = 2

    /// A stats file with Gregorian days, as text: as it is if its version says so; else (1.0.0's)
    /// each day re-keyed from `naming`, the calendar it was named in, to its Gregorian date. The
    /// decision is the file's version, never the keys, so a file is re-keyed once. nil if it isn't
    /// a stats file.
    static func gregorianFile(_ data: Data, namedIn naming: Calendar, gregorian: Calendar) -> String? {
        struct File: Codable {
            var version: Int
            var days: [DayStats]
        }
        guard var file = try? JSONDecoder().decode(File.self, from: data) else { return nil }
        if file.version >= gregorianFileVersion { return String(data: data, encoding: .utf8) }
        // The key leaves the era out: 1.0.0's days (a year at most) are in today's, as CatKit read them.
        let era = naming.component(.era, from: Date())
        for i in file.days.indices {
            if let key = gregorianKey(file.days[i].day, namedIn: naming, era: era, gregorian: gregorian) {
                file.days[i].day = key
            }
        }
        file.version = gregorianFileVersion
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        return (try? encoder.encode(file)).map { String(decoding: $0, as: UTF8.self) }
    }

    /// The Gregorian day key (CatKit's `"%04d-%02d-%02d"`) of `key`, a day named in `naming` in
    /// `era`; nil if `key` isn't a day of that calendar (it is kept as it is).
    static func gregorianKey(_ key: String, namedIn naming: Calendar, era: Int, gregorian: Calendar) -> String? {
        let parts = key.split(separator: "-", omittingEmptySubsequences: false).map { Int($0) }
        guard parts.count == 3, let y = parts[0], let m = parts[1], let d = parts[2],
              let date = naming.date(from: DateComponents(era: era, year: y, month: m, day: d, hour: 12))
        else { return nil }
        // `date(from:)` rolls a day that doesn't exist (a 30 February) into the next month.
        let named = naming.dateComponents([.year, .month, .day], from: date)
        guard named.year == y, named.month == m, named.day == d else { return nil }
        let c = gregorian.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
    }
}
