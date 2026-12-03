import CCatav
import Foundation

/// The person's typing statistics and speed in the Rust core: a `StatsBook` and the
/// `TypingMetrics` behind one `CatavStats*`, freed in `deinit`. Not thread-safe: its owner,
/// `StatsStore`, serializes every call with its lock. Days cross as Gregorian dates, times as
/// seconds on the caller's one clock, the rest as JSON.
final class RustStats {
    /// What the menu shows on a day (`catav_stats_report`).
    struct Report: Decodable {
        let today: DayStats
        /// Seven days ending on the day, oldest first.
        let week: [DayStats]
        let streak: Int
        let recap: WeeklyRecap?
    }

    private let stats: OpaquePointer

    /// The version of the stats file the core writes (`StatsBook::FILE_VERSION`), whose days are
    /// Gregorian dates, as an empty book's file carries it. CatKit's 1.0.0 wrote an earlier one.
    static let fileVersion: Int = {
        struct File: Decodable { let version: Int }
        guard let json = RustStats().json(), let file = try? JSONDecoder().decode(File.self, from: Data(json.utf8)) else {
            fatalError("The Rust core wrote no stats file for an empty book")
        }
        return file.version
    }()

    /// An empty book (the core never refuses one).
    init() { stats = catav_stats_new(nil) }

    /// The book in a stats file; nil if the core refuses it (not a stats file, or a number in it
    /// beyond ±1e9).
    init?(json: String) {
        guard let stats = catav_stats_new(json) else { return nil }
        self.stats = stats
    }

    deinit { catav_stats_free(stats) }

    /// A key at `seconds` on `day`; its characters go to the core only for this call (to tell
    /// whether it typed one).
    func recordKey(_ e: KeyEvent, on day: LocalDay, at seconds: Double) {
        e.characters.withCString {
            catav_stats_record_key(stats, CatavKeyEvent(e), $0, day.year, day.month, day.day, seconds)
        }
    }

    func recordWPM(_ wpm: Double, on day: LocalDay) {
        catav_stats_record_wpm(stats, wpm, day.year, day.month, day.day)
    }

    /// nil while there's none.
    func wpm(at seconds: Double) -> Double? {
        let wpm = catav_stats_wpm(stats, seconds)
        return wpm.isNaN ? nil : wpm
    }

    /// nil for a day the core refuses (outside years 1…9999).
    func report(on day: LocalDay) -> Report? {
        BridgeJSON.decode(catav_stats_report(stats, day.year, day.month, day.day))
    }

    /// The book as a stats file.
    func json() -> String? { BridgeJSON.take(catav_stats_to_json(stats)) }

    /// Empties the book; the typing speed's last minute stays.
    func reset() { catav_stats_reset(stats) }
}
