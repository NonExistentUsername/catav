import CoreGraphics
import Foundation
import Testing
@testable import MacShell

// Differential tests: MacShell's stats store, typing speed and placement (on the Rust core) held
// to what 1.0.0 gave, by its recorded answers (`RecordedAnswers`):
// `Fixtures/StatsPlacementTests.<test>.json`, and the stats files 1.0.0's store wrote
// (`….stats.json`, `….buddhist.json`, `….japanese.json`), which MacShell loads as they are. Each
// test checks it has every case that was recorded, and that it generated the
// same inputs the answers were recorded for (`InputDigest`).

@Suite struct StatsPlacementTests {
    // MARK: - Stats

    /// Upgrading from 1.0.0: a stats file 1.0.0's store wrote (60 days of
    /// history from 2026-10-01: the clocks go back on 10-25 in Kyiv, eight Mondays) loads
    /// unchanged, and every query answers as 1.0.0's over those days and the weeks around them.
    /// The file MacShell then writes holds the days as 1.0.0 read them (a downgrade keeps them).
    @Test func aStatsFileFrom1_0_0Loads() throws {
        let old = try RecordedAnswers.load("StatsPlacementTests.aStatsFileFrom1_0_0Loads", as: RecordedQueries.self)
        let written = try RecordedAnswers.data("StatsPlacementTests.aStatsFileFrom1_0_0Loads.stats.json")
        let oldDays = try JSONDecoder().decode(StatsFile.self, from: written).days
        #expect(oldDays.count == 47)
        #expect(old.answers.count == 264)
        try Self.withDirectory { dir in
            let url = dir.appendingPathComponent("stats.json")
            try Self.put(written, at: url)
            let new = MacShell.StatsStore(fileURL: url, calendar: Self.calendar)
            try new.load()
            #expect(try Data(contentsOf: url) == written, "loading doesn't write")
            let (recaps, longestStreak) = Self.expectSameQueries(new, old, from: Self.date(2026, 9, 17), days: 88)
            #expect(recaps == 9)
            #expect(longestStreak == 6)

            try new.save()
            #expect(try JSONDecoder().decode(StatsFile.self, from: Data(contentsOf: url)).days == oldDays)
        }
    }

    struct NonGregorian: Codable {
        /// Queries over 34 days from BE 2567-02-09, 1.0.0's days in Buddhist years.
        var buddhist: RecordedQueries
        /// Today at BE 2567-02-29 23:00.
        var leapDay: Day
        /// Queries over 9 days from 2026-11-27, 1.0.0's days in Reiwa years.
        var japanese: RecordedQueries
    }

    /// The ruling on 1.0.0's calendars: 1.0.0 named days in the person's calendar, so a Thai
    /// (Buddhist) or Japanese file holds that calendar's year numbers, while MacShell counts
    /// Gregorian days. Loading re-keys such a file's days to their Gregorian dates, once (what it
    /// saves is version 2, which loads as it is), and every query answers as 1.0.0's on the same
    /// dates, the days named in Gregorian. The Buddhist history (BE 2567-02-12 … 03-06, 2024:
    /// Mondays on 02-12, 02-19, 02-26 and 03-04) has a leap day and a month's end.
    @Test func aNonGregorianFileFrom1_0_0KeepsItsHistory() throws {
        let old = try RecordedAnswers.load("StatsPlacementTests.aNonGregorianFileFrom1_0_0KeepsItsHistory", as: NonGregorian.self)
        let written = try RecordedAnswers.data("StatsPlacementTests.aNonGregorianFileFrom1_0_0KeepsItsHistory.buddhist.json")
        let jWritten = try RecordedAnswers.data("StatsPlacementTests.aNonGregorianFileFrom1_0_0KeepsItsHistory.japanese.json")
        let oldDays = try JSONDecoder().decode(StatsFile.self, from: written).days
        #expect(oldDays.count == 16)
        #expect(old.buddhist.answers.count == 102)
        #expect(old.japanese.answers.count == 27)
        #expect(oldDays.allSatisfy { $0.day.hasPrefix("2567-") }, "1.0.0 named the days in Buddhist years")
        #expect(oldDays.contains { $0.day == "2567-02-29" })
        try Self.withDirectory { dir in
            var buddhist = Calendar(identifier: .buddhist)
            buddhist.timeZone = TimeZone(identifier: "Asia/Bangkok")!
            let url = dir.appendingPathComponent("stats.json")
            try Self.put(written, at: url)
            let start = buddhist.date(from: DateComponents(year: 2567, month: 2, day: 12))!
            let leapDay = buddhist.date(from: DateComponents(year: 2567, month: 2, day: 29, hour: 23))!

            let new = MacShell.StatsStore(fileURL: url, calendar: buddhist)
            try new.load()
            let gregorian = { (key: String) in String(Int(key.prefix(4))! - 543) + key.dropFirst(4) }
            let from = buddhist.date(byAdding: .day, value: -3, to: start)!
            let (recaps, longest) = Self.expectSameQueries(new, old.buddhist, from: from, days: 34, rekey: gregorian)
            #expect(recaps == 4)
            #expect(longest == 4)
            #expect(Day(new.today(leapDay)) == old.leapDay.rekeyed(gregorian))
            #expect(Day(new.today(leapDay)).day == "2024-02-29")

            // Saved as version 2 with the same numbers under Gregorian days; a second load and save
            // changes nothing.
            try new.save()
            let first = try Data(contentsOf: url)
            let file = try JSONDecoder().decode(StatsFile.self, from: first)
            #expect(file.version == 2)
            #expect(file.days == oldDays.map { var d = $0; d.day = gregorian(d.day); return d })
            let again = MacShell.StatsStore(fileURL: url, calendar: buddhist)
            try again.load()
            try again.save()
            #expect(try Data(contentsOf: url) == first)
            _ = Self.expectSameQueries(again, old.buddhist, from: from, days: 34, rekey: gregorian)

            // Japanese: years counted in the era (Reiwa 8 is 2026), the era not in the key.
            var japanese = Calendar(identifier: .japanese)
            japanese.timeZone = TimeZone(identifier: "Asia/Tokyo")!
            var tokyo = Calendar(identifier: .gregorian)
            tokyo.timeZone = japanese.timeZone
            #expect(try JSONDecoder().decode(StatsFile.self, from: jWritten).days.map(\.day) == ["0008-11-30", "0008-12-01"])
            let jURL = dir.appendingPathComponent("japanese.json")
            try Self.put(jWritten, at: jURL)
            let jNew = MacShell.StatsStore(fileURL: jURL, calendar: japanese)
            try jNew.load()
            let reiwa = { (key: String) in String(Int(key.prefix(4))! + 2018) + key.dropFirst(4) }
            _ = Self.expectSameQueries(jNew, old.japanese, from: tokyo.date(from: DateComponents(year: 2026, month: 11, day: 27, hour: 12))!,
                                       days: 9, rekey: reiwa)
            #expect(Day(jNew.today(tokyo.date(from: DateComponents(year: 2026, month: 11, day: 30, hour: 12))!)).day == "2026-11-30")
        }
    }

    struct Recording: Codable {
        var inputs: String
        /// Queries over 40 days from 2026-10-13, after the keys.
        var queries: RecordedQueries
        /// The days 1.0.0's store saved after the keys, then a year on after one more key, then
        /// after a reset.
        var days, daysAYearOn, daysAfterReset: [StatsFile.Day]
        /// Queries over 3 days from 2026-10-13, after the reset.
        var queriesAfterReset: RecordedQueries
    }

    /// Keys and speeds recorded into the store (`recordingInputs`), 1.0.0's as its `AppModel`
    /// recorded them (presses only, no auto-repeats), over midnights, the end of daylight saving
    /// and pauses either side of the 2 s active gap; a year later the old days are pruned.
    @Test func recordingMatchesTheRecordedDays() throws {
        let old = try RecordedAnswers.load("StatsPlacementTests.recordingMatchesTheRecordedDays", as: Recording.self)
        #expect(old.queries.answers.count == 120)
        #expect(old.days.count == 15)
        #expect(old.daysAYearOn.count == 1)
        #expect(old.daysAfterReset.isEmpty)
        #expect(old.queriesAfterReset.answers.count == 9)
        let inputs = Self.recordingInputs()
        #expect(inputs.count == 8000)
        #expect(Self.digest(inputs) == old.inputs, "the inputs")
        try Self.withDirectory { dir in
            let url = dir.appendingPathComponent("new.json")
            let new = MacShell.StatsStore(fileURL: url, calendar: Self.calendar)
            for input in inputs {
                let at = Date(timeIntervalSinceReferenceDate: input.t)
                new.recordKey(Self.keys[input.key].shell(at: input.t), at: at)
                if let wpm = input.wpm { new.recordWPM(wpm, at: at) }
            }
            let last = Date(timeIntervalSinceReferenceDate: inputs.last?.t ?? 0)
            let (recaps, longestStreak) = Self.expectSameQueries(new, old.queries, from: Self.date(2026, 10, 13), days: 40)
            #expect(recaps == 3)
            #expect(longestStreak == 2)
            try Self.expectSameDays(new, old.days, at: url)

            // A year on, one key: every older day is pruned.
            let later = Self.calendar.date(byAdding: .day, value: 370, to: last)!
            new.recordKey(Self.keys[0].shell(at: later.timeIntervalSinceReferenceDate), at: later)
            try Self.expectSameDays(new, old.daysAYearOn, at: url)
            #expect(Day(new.today(later)).keys == 1)

            // Reset empties it (and saves).
            new.reset()
            _ = Self.expectSameQueries(new, old.queriesAfterReset, from: Self.date(2026, 10, 13), days: 3)
            #expect(Day(new.today(later)).keys == 0)
            try Self.expectSameDays(new, old.daysAfterReset, at: url)
        }
    }

    struct Wpm: Codable {
        var inputs: String
        /// 1.0.0's speed at each key's `wpmProbes`, in order; nil for none.
        var wpm: [Double?]
    }

    /// The typing speed, fed every key (`wpmInputs`; 1.0.0's `TypingMetrics` was fed as its
    /// `AppModel` fed it, presses only, no auto-repeats), asked after every key and between keys.
    @Test func wpmMatchesTheRecordedSpeeds() throws {
        let old = try RecordedAnswers.load("StatsPlacementTests.wpmMatchesTheRecordedSpeeds", as: Wpm.self)
        let inputs = Self.wpmInputs()
        #expect(inputs.count == 6000)
        #expect(Self.digest(inputs.map { (t: $0.t, key: $0.key, wpm: nil) }) == old.inputs, "the inputs")
        try #require(old.wpm.count == 30_000)
        try #require(inputs.count * Self.wpmProbes(0).count == old.wpm.count, "the probes per key changed")
        let new = MacShell.StatsStore(fileURL: nil, calendar: Self.calendar)
        var speeds = 0, compared = 0, firstMismatch: String?
        for (i, input) in inputs.enumerated() {
            new.recordKey(Self.keys[input.key].shell(at: input.t), at: Date(timeIntervalSinceReferenceDate: input.t))
            for (j, probe) in Self.wpmProbes(input.t).enumerated() {
                let want = old.wpm[i * 5 + j], got = new.wpm(at: Date(timeIntervalSinceReferenceDate: probe))
                if want != nil { speeds += 1 }
                if got != want, firstMismatch == nil {
                    firstMismatch = "key \(i) at +\(probe - input.t): \(String(describing: got)) vs \(String(describing: want))"
                }
                compared += 1
            }
        }
        #expect(firstMismatch == nil, "\(firstMismatch ?? "")")
        #expect(compared == 30_000)
        #expect(speeds == 23_044)
    }

    /// 6000 keys from 2026-12-03 09:00: bursts of fast typing, short pauses, and now and then a
    /// long one; each key's time and index in `keys`.
    static func wpmInputs() -> [(t: TimeInterval, key: Int)] {
        var rng = Rng(state: 5)
        var t = date(2026, 12, 3, 9).timeIntervalSinceReferenceDate
        return (0..<6000).map { i in
            t += i % 400 == 399 ? 40 + rng.unit() * 60 : (rng.int(0...20) == 0 ? 0.5 + rng.unit() * 3 : 0.04 + rng.unit() * 0.3)
            return (t, rng.int(0...keys.count - 1))
        }
    }

    /// When the speed is asked after a key at `t`.
    static func wpmProbes(_ t: TimeInterval) -> [TimeInterval] { [t, t + 0.05, t + 1.9, t + 2.5, t + 61] }

    /// 8000 keys from 2026-10-20 21:00 (`gap` apart) and a speed now and then (a few aren't
    /// speeds): each key's time, index in `keys`, and the speed recorded with it.
    static func recordingInputs() -> [(t: TimeInterval, key: Int, wpm: Double?)] {
        var rng = Rng(state: 3)
        var t = date(2026, 10, 20, 21).timeIntervalSinceReferenceDate
        return (0..<8000).map { _ in
            t += gap(&rng)
            let key = rng.int(0...keys.count - 1)
            let wpm = rng.int(0...30) == 0 ? rng.unit() * 130 - 10 : nil
            return (t, key, wpm)
        }
    }

    static func digest(_ inputs: [(t: TimeInterval, key: Int, wpm: Double?)]) -> String {
        var d = InputDigest()
        for i in inputs { d.add("\(i.t.bitPattern) \(i.key) \(i.wpm.map { "\($0.bitPattern)" } ?? "-")") }
        return d.hex
    }

    // MARK: - Placement

    struct PlacementAnswers: Codable {
        /// `ScreenCorner.allCases`, by raw value.
        var corners: [String]
        var inputs: String
        /// The distinct answers: a frame `[x, y, width, height]`, an anchor `[displayID, its
        /// corner's index in corners, dx, dy]`, or `[]` for none.
        var answers: [[Double]]
        /// Each case's answer, by its index in `answers`.
        var cases: [Int]
    }

    /// Every placement function over a grid of window frames, anchors (each corner, offsets in and
    /// beyond the screen), screen sets (one, two either side, three, none) and display ids
    /// (attached or not; main and preferred or not).
    @Test func placementMatchesTheRecordedPlacements() throws {
        let old = try RecordedAnswers.load("StatsPlacementTests.placementMatchesTheRecordedPlacements", as: PlacementAnswers.self)
        #expect(MacShell.ScreenCorner.allCases.map(\.rawValue) == old.corners)
        let cases = Self.placementCases(corners: old.corners)
        #expect(cases.count == 14_742)
        #expect(old.cases.count == cases.count)
        var digest = InputDigest()
        for c in cases { digest.add(c.description) }
        #expect(digest.hex == old.inputs, "the inputs")
        var compared = 0
        for (c, i) in zip(cases, old.cases) {
            let recorded = old.answers.indices.contains(i) ? old.answers[i] : [.nan]
            #expect(Self.same(c, recorded, corners: old.corners), "\(c): recorded \(recorded)")
            compared += 1
        }
        #expect(compared == 14_742)
        let sizes = Self.placementSizes
        #expect(MacShell.Placement.targetFrame(anchor: nil, size: sizes[0], visibleFrames: [:], mainID: 1, preferredID: 1) == nil)
    }

    /// One question to `Placement`.
    enum PlacementCase: CustomStringConvertible {
        case anchor(frame: CGRect, visible: CGRect, displayID: UInt32)
        case clamp(frame: CGRect, visible: CGRect)
        case defaultFrame(size: CGSize, mainVisible: CGRect)
        case frame(anchor: Anchor, size: CGSize, frames: [UInt32: CGRect], mainID: UInt32)
        case target(anchor: Anchor?, size: CGSize, frames: [UInt32: CGRect], mainID: UInt32?, preferredID: UInt32?)

        var description: String {
            let r = StatsPlacementTests.describe
            func s(_ s: CGSize) -> String { "\(s.width)x\(s.height)" }
            func fs(_ f: [UInt32: CGRect]) -> String { "[" + f.sorted { $0.key < $1.key }.map { "\($0.key): \(r($0.value))" }.joined(separator: ", ") + "]" }
            func a(_ a: Anchor?) -> String { a.map { "\($0.displayID) \($0.corner) \($0.offset.dx) \($0.offset.dy)" } ?? "none" }
            func id(_ i: UInt32?) -> String { i.map { "\($0)" } ?? "none" }
            return switch self {
            case let .anchor(frame, visible, displayID): "anchor for \(r(frame)) on \(r(visible)) display \(displayID)"
            case let .clamp(frame, visible): "clamp \(r(frame)) into \(r(visible))"
            case let .defaultFrame(size, visible): "default \(s(size)) main \(r(visible))"
            case let .frame(anchor, size, frames, mainID): "frame for \(a(anchor)) \(s(size)) in \(fs(frames)) main \(mainID)"
            case let .target(anchor, size, frames, mainID, preferredID):
                "target for \(a(anchor)) \(s(size)) in \(fs(frames)) main \(id(mainID)) preferred \(id(preferredID))"
            }
        }
    }

    static let placementSizes = [CGSize(width: 140, height: 120), CGSize(width: 180, height: 155), CGSize(width: 240, height: 206)]

    /// The questions `placementMatchesTheRecordedPlacements` asks, in order (each screen set's displays by id).
    static func placementCases(corners: [String]) -> [PlacementCase] {
        let screenSets: [[UInt32: CGRect]] = [
            [1: CGRect(x: 0, y: 0, width: 1440, height: 875)],
            [1: CGRect(x: 0, y: 70, width: 1512, height: 875), 5: CGRect(x: -1920, y: -300, width: 1920, height: 1055)],
            [2: CGRect(x: 0, y: 0, width: 2560, height: 1415), 3: CGRect(x: 2560, y: 400, width: 1280, height: 775),
             9: CGRect(x: 0.5, y: 1440, width: 1728.25, height: 1085)],
            [:],
        ]
        let sizes = placementSizes
        let origins = [CGPoint(x: 16, y: 16), CGPoint(x: 1200.5, y: 40.25), CGPoint(x: 700, y: 400), CGPoint(x: 20, y: 760),
                       CGPoint(x: 1300, y: 700), CGPoint(x: -50, y: -30), CGPoint(x: 1500, y: 900), CGPoint(x: -1800, y: 500),
                       CGPoint(x: 2600, y: 1000), CGPoint(x: 100, y: 2400)]
        let ids: [UInt32] = [1, 2, 3, 5, 9, 42]
        let offsets = [CGVector(dx: 16, dy: 16), CGVector(dx: 0, dy: 0), CGVector(dx: -30, dy: 500.5), CGVector(dx: 3000, dy: 12.75)]
        var out: [PlacementCase] = []
        for frames in screenSets {
            for (id, visible) in frames.sorted(by: { $0.key < $1.key }) {
                for origin in origins {
                    for size in sizes {
                        let frame = CGRect(origin: origin, size: size)
                        out.append(.anchor(frame: frame, visible: visible, displayID: id))
                        out.append(.clamp(frame: frame, visible: visible))
                    }
                }
                for size in sizes { out.append(.defaultFrame(size: size, mainVisible: visible)) }
            }
            for corner in corners {
                for offset in offsets {
                    for id in ids {
                        let anchor = Anchor(displayID: id, corner: corner, offset: offset)
                        for size in sizes {
                            // 1.0.0 fell back to an arbitrary display when neither the anchor's nor
                            // the main one is attached (the core takes the lowest id); the app always
                            // passes an attached main display.
                            for mainID in ids where frames[mainID] != nil || frames[id] != nil || frames.count <= 1 {
                                out.append(.frame(anchor: anchor, size: size, frames: frames, mainID: mainID))
                            }
                            for mainID in [nil] + ids {
                                out.append(.target(anchor: anchor, size: size, frames: frames, mainID: mainID, preferredID: nil))
                            }
                        }
                    }
                }
            }
            for size in sizes {
                for mainID in [nil] + ids {
                    for preferredID in [nil] + ids {
                        out.append(.target(anchor: nil, size: size, frames: frames, mainID: mainID, preferredID: preferredID))
                    }
                }
            }
        }
        return out
    }

    /// Whether MacShell answers `c` as recorded, compared as the live test compared them (`==` on
    /// the frame, or on the anchor's fields).
    static func same(_ c: PlacementCase, _ recorded: [Double], corners: [String]) -> Bool {
        func shell(_ a: Anchor) -> MacShell.CornerAnchor? {
            MacShell.ScreenCorner(rawValue: a.corner).map { MacShell.CornerAnchor(displayID: a.displayID, corner: $0, offset: a.offset) }
        }
        switch c {
        case let .anchor(frame, visible, id):
            guard recorded.count == 4, let corner = Int(exactly: recorded[1]), corners.indices.contains(corner),
                  let displayID = UInt32(exactly: recorded[0]) else { return false }
            let old = Anchor(displayID: displayID, corner: corners[corner], offset: CGVector(dx: recorded[2], dy: recorded[3]))
            return Anchor(MacShell.Placement.anchor(for: frame, on: visible, displayID: id)) == old
        case let .clamp(frame, visible):
            return MacShell.Placement.clamp(frame, into: visible) == Self.rect(recorded)
        case let .defaultFrame(size, visible):
            return MacShell.Placement.defaultFrame(size: size, mainVisible: visible) == Self.rect(recorded)
        case let .frame(anchor, size, frames, mainID):
            guard let anchor = shell(anchor) else { return false }
            return MacShell.Placement.frame(for: anchor, size: size, visibleFrames: frames, mainID: mainID) == Self.rect(recorded)
        case let .target(anchor, size, frames, mainID, preferredID):
            let shellAnchor = anchor.flatMap(shell)
            guard (anchor == nil) == (shellAnchor == nil), recorded.isEmpty || recorded.count == 4 else { return false }
            return MacShell.Placement.targetFrame(anchor: shellAnchor, size: size, visibleFrames: frames, mainID: mainID,
                                                  preferredID: preferredID) == Self.rect(recorded)
        }
    }

    struct AnchorAnswers: Codable {
        struct Stored: Codable {
            /// What 1.0.0 stored (`catav.anchor`: `JSONEncoder`'s data, its keys in its order).
            var stored: String
            /// 1.0.0's encoding with sorted keys.
            var sorted: String
            var anchor: Anchor
            /// Where 1.0.0 placed the cat, `[x, y, width, height]`.
            var frame: [Double]
        }

        struct Dragged: Codable {
            var sorted: String
            var anchor: Anchor
        }

        var stored: [Stored]
        var dragged: [Dragged]
    }

    /// The anchor 1.0.0 stored (`catav.anchor`, `JSONEncoder`'s data) reads back as
    /// MacShell's `CornerAnchor` field for field, encodes as 1.0.0's did, and places the cat where
    /// 1.0.0 did through the core; the core's own anchors store the same way. (`Anchor` decodes as
    /// 1.0.0's `CornerAnchor` did: the same keys and types.)
    @Test func anchorJSONRoundTrips() throws {
        let old = try RecordedAnswers.load("StatsPlacementTests.anchorJSONRoundTrips", as: AnchorAnswers.self)
        let suite = "catav.tests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let sorted = JSONEncoder()
        sorted.outputFormatting = [.sortedKeys]
        let visible = CGRect(x: -1440, y: 25, width: 1440, height: 875)
        let size = CGSize(width: 180, height: 155)

        let inputs = Self.anchorInputs(corners: MacShell.ScreenCorner.allCases.map(\.rawValue))
        #expect(inputs.count == 36)
        #expect(old.stored.count == inputs.count)
        for (input, o) in zip(inputs, old.stored) {
            #expect(o.anchor == input, "the inputs")
            defaults.set(Data(o.stored.utf8), forKey: "catav.anchor")   // AppSettings.store

            let data = try #require(defaults.data(forKey: "catav.anchor"))
            let new = try JSONDecoder().decode(MacShell.CornerAnchor.self, from: data)
            #expect(Anchor(new) == o.anchor)
            #expect(String(decoding: try sorted.encode(new), as: UTF8.self) == o.sorted)
            #expect(try JSONDecoder().decode(Anchor.self, from: JSONEncoder().encode(new)) == o.anchor)

            let frames = [input.displayID: visible, 2: CGRect(x: 0, y: 0, width: 1512, height: 945)]
            let frame = MacShell.Placement.frame(for: new, size: size, visibleFrames: frames, mainID: 2)
            #expect(frame == Self.rect(o.frame), "\(o.anchor)")
        }

        // After a drag: the core's anchor stores as 1.0.0's would.
        let drags = [CGRect(x: -237.25, y: 40.5, width: 180, height: 155), CGRect(x: -1400, y: 700.125, width: 240, height: 206)]
        #expect(old.dragged.count == drags.count)
        for (frame, o) in zip(drags, old.dragged) {
            let new = MacShell.Placement.anchor(for: frame, on: visible, displayID: 4)
            #expect(Anchor(new) == o.anchor)
            #expect(String(decoding: try sorted.encode(new), as: UTF8.self) == o.sorted)
            defaults.set(try JSONEncoder().encode(new), forKey: "catav.anchor")
            let stored = try #require(defaults.data(forKey: "catav.anchor"))
            #expect(try JSONDecoder().decode(Anchor.self, from: stored) == o.anchor)
        }
    }

    /// Each corner, with offsets whole, inexact and long, on displays with small and huge ids.
    static func anchorInputs(corners: [String]) -> [Anchor] {
        corners.flatMap { corner in
            [CGVector(dx: 16, dy: 16), CGVector(dx: 0.1 + 0.2, dy: -12.75), CGVector(dx: 1234.5678901234567, dy: 0)].flatMap { offset in
                ([1, 69_733_382, .max] as [UInt32]).map { Anchor(displayID: $0, corner: corner, offset: offset) }
            }
        }
    }

    struct FullScreenAnswers: Codable {
        var inputs: String
        var answers: [Bool]
    }

    /// Full screen: one of the app's windows within 1 pt of the screen's frame, each edge.
    @Test func fullScreenMatchesTheRecordedAnswers() throws {
        let old = try RecordedAnswers.load("StatsPlacementTests.fullScreenMatchesTheRecordedAnswers", as: FullScreenAnswers.self)
        let cases = Self.fullScreenCases()
        #expect(cases.count == 240)
        #expect(old.answers.count == cases.count)
        var digest = InputDigest()
        for c in cases { digest.add(c.windows.map(Self.describe).joined(separator: ", ") + " on " + Self.describe(c.screen)) }
        #expect(digest.hex == old.inputs, "the inputs")
        for (c, o) in zip(cases, old.answers) {
            #expect(MacShell.FullScreen.isFullScreen(appWindowBounds: c.windows, screenFrame: c.screen) == o, "\(c.windows) on \(c.screen)")
        }
        #expect(Set(old.answers) == [true, false])
        let other = CGRect(x: 100, y: 100, width: 800, height: 600)
        for screen in [CGRect(x: 0, y: 0, width: 1440, height: 900), CGRect(x: -1920, y: -180, width: 1920, height: 1080)] {
            #expect(!MacShell.FullScreen.isFullScreen(appWindowBounds: [], screenFrame: screen))
            #expect(!MacShell.FullScreen.isFullScreen(appWindowBounds: [other], screenFrame: screen))
        }
    }

    /// Two screens; a window at each of them, moved, grown, shrunk or inset by up to 2 pt, alone or
    /// with another window before or after it.
    static func fullScreenCases() -> [(windows: [CGRect], screen: CGRect)] {
        let screens = [CGRect(x: 0, y: 0, width: 1440, height: 900), CGRect(x: -1920, y: -180, width: 1920, height: 1080)]
        let other = CGRect(x: 100, y: 100, width: 800, height: 600)
        var out: [(windows: [CGRect], screen: CGRect)] = []
        for screen in screens {
            for delta: CGFloat in [0, 0.5, -0.5, 1, -1, 1.0001, -1.5, 2] {
                let windows = [
                    screen.offsetBy(dx: delta, dy: 0), screen.offsetBy(dx: 0, dy: delta),
                    CGRect(origin: screen.origin, size: CGSize(width: screen.width + delta, height: screen.height)),
                    CGRect(origin: screen.origin, size: CGSize(width: screen.width, height: screen.height - delta)),
                    screen.insetBy(dx: delta, dy: delta),
                ]
                for window in windows {
                    for list in [[window], [other, window], [window, other]] { out.append((list, screen)) }
                }
            }
        }
        return out
    }

    // MARK: - Helpers

    /// A Gregorian calendar in a zone with daylight saving.
    static let calendar: Calendar = {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = TimeZone(identifier: "Europe/Kyiv")!
        return c
    }()

    static func date(_ y: Int, _ m: Int, _ d: Int, _ h: Int = 12) -> Date {
        calendar.date(from: DateComponents(year: y, month: m, day: d, hour: h))!
    }

    /// A deterministic random source (SplitMix64).
    struct Rng {
        var state: UInt64

        mutating func next() -> UInt64 {
            state &+= 0x9E37_79B9_7F4A_7C15
            var z = state
            z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
            z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
            return z ^ (z >> 31)
        }

        mutating func unit() -> Double { Double(next() >> 11) / Double(UInt64(1) << 53) }
        mutating func int(_ r: ClosedRange<Int>) -> Int { r.lowerBound + Int(next() % UInt64(r.count)) }
    }

    /// A key, as MacShell is given it.
    struct Key {
        enum Kind { case down, up, flags }
        var kind = Kind.down
        var code: UInt16
        var characters: String
        var modifiers: UInt8 = 0
        var isRepeat = false

        func shell(at t: TimeInterval) -> MacShell.KeyEvent {
            let k: MacShell.KeyEvent.Kind = switch kind {
            case .down: .down
            case .up: .up
            case .flags: .flagsChanged(isDown: true)
            }
            return MacShell.KeyEvent(kind: k, code: code, isRepeat: isRepeat, characters: characters,
                                     modifiers: MacShell.ModifierSet(rawValue: modifiers), time: t)
        }
    }

    /// Letters most often, then every kind of key that types nothing or isn't a press.
    static let keys: [Key] = [
        Key(code: 0x00, characters: "a"), Key(code: 0x0E, characters: "e"), Key(code: 0x0E, characters: "é"),
        Key(code: 0x11, characters: "t"), Key(code: 0x31, characters: " "), Key(code: 0x12, characters: "!", modifiers: 1),
        Key(code: 0x0C, characters: "🐈"), Key(code: 0x00, characters: "a"), Key(code: 0x0E, characters: "e"),
        Key(code: 0x33, characters: "\u{7f}"), Key(code: 0x75, characters: "\u{F728}"), Key(code: 0x24, characters: "\r"),
        Key(code: 0x7B, characters: "\u{F702}"), Key(code: 0x08, characters: "c", modifiers: 8),
        Key(code: 0x00, characters: "\u{1}", modifiers: 2), Key(code: 0x00, characters: ""),
        Key(kind: .up, code: 0x00, characters: "a"), Key(code: 0x00, characters: "a", isRepeat: true),
        Key(kind: .flags, code: 0x38, characters: "", modifiers: 1),
    ]

    /// Mostly typing pace, sometimes pauses either side of the 2 s active gap, now and then two
    /// keys at once, and (`hours`) now and then hours.
    static func gap(_ rng: inout Rng, hours: Bool = true) -> TimeInterval {
        switch rng.int(0...199) {
        case 0: 0
        case 1, 2: hours ? 3_600 + rng.unit() * 20_000 : 1.5 + rng.unit()
        case 3...14: 1.5 + rng.unit()
        default: 0.05 + rng.unit() * 0.5
        }
    }

    /// A day's numbers.
    struct Day: Codable, Hashable {
        var day: String
        var keys: Int
        var activeSeconds, wpmSum: Double
        var wpmCount: Int
        var peakWPM: Double
        var averageWPM: Double?

        init(_ d: MacShell.DayStats) {
            (day, keys, activeSeconds, wpmSum, wpmCount, peakWPM, averageWPM) =
                (d.day, d.keys, d.activeSeconds, d.wpmSum, d.wpmCount, d.peakWPM, d.averageWPM)
        }

        /// 1.0.0's day key as MacShell names the day (Gregorian).
        func rekeyed(_ rekey: (String) -> String) -> Day {
            var d = self
            d.day = rekey(day)
            return d
        }
    }

    struct Recap: Codable, Equatable {
        var keys, previousWeekKeys: Int
        var bestDay: String?
        var averageWPM: Double?

        init(_ r: MacShell.WeeklyRecap) {
            (keys, previousWeekKeys, bestDay, averageWPM) = (r.keys, r.previousWeekKeys, r.bestDay, r.averageWPM)
        }

        func rekeyed(_ rekey: (String) -> String) -> Recap {
            var r = self
            r.bestDay = bestDay.map(rekey)
            return r
        }
    }

    /// 1.0.0's answers to today, the week, the streak and the recap at each of `queryDates`, its
    /// days in one table.
    struct RecordedQueries: Codable {
        struct Answer: Codable {
            /// `timeIntervalSinceReferenceDate`.
            var date: Double
            /// Indices in `days`.
            var today: Int
            var week: [Int]
            var streak: Int
            var recap: Recap?
        }

        var days: [Day]
        var answers: [Answer]
    }

    /// A stats file as 1.0.0 read it (`StatsStore.File`; the version not looked at), every
    /// day's numbers required.
    struct StatsFile: Codable {
        struct Day: Codable, Equatable {
            var day: String
            var keys: Int
            var activeSeconds, wpmSum: Double
            var wpmCount: Int
            var peakWPM: Double
        }

        var version: Int
        var days: [Day]
    }

    /// Each of `days` days from `start`, early, at noon and late.
    static func queryDates(from start: Date, days: Int) -> [Date] {
        (0..<days).flatMap { n -> [Date] in
            let noon = calendar.date(byAdding: .day, value: n, to: start)!
            return [noon.addingTimeInterval(-11.5 * 3_600), noon, noon.addingTimeInterval(11.75 * 3_600)]
        }
    }

    /// Today, the week, the streak and the recap at each of `queryDates` as recorded; returns how
    /// many recaps there were and the longest streak. `rekey` names 1.0.0's days as MacShell does
    /// (its Gregorian day, for a store on another calendar).
    @discardableResult
    static func expectSameQueries(_ new: MacShell.StatsStore, _ old: RecordedQueries, from start: Date, days: Int,
                                  rekey: (String) -> String = { $0 }, sourceLocation: SourceLocation = #_sourceLocation) -> (Int, Int) {
        let dates = queryDates(from: start, days: days)
        #expect(old.answers.count == dates.count, sourceLocation: sourceLocation)
        func row(_ i: Int) -> Day { old.days[i].rekeyed(rekey) }
        var recaps = 0, longest = 0
        for (date, o) in zip(dates, old.answers) {
            #expect(o.date == date.timeIntervalSinceReferenceDate, "the inputs", sourceLocation: sourceLocation)
            #expect(Day(new.today(date)) == row(o.today), "today \(date)", sourceLocation: sourceLocation)
            #expect(new.week(endingOn: date).map(Day.init) == o.week.map { row($0) }, "week \(date)", sourceLocation: sourceLocation)
            let streak = new.streak(asOf: date)
            #expect(streak == o.streak, "streak \(date)", sourceLocation: sourceLocation)
            #expect(new.recap(for: date).map(Recap.init) == o.recap?.rekeyed(rekey), "recap \(date)", sourceLocation: sourceLocation)
            if o.recap != nil { recaps += 1 }
            longest = max(longest, streak)
        }
        return (recaps / 3, longest)
    }

    /// The store saves the days 1.0.0 saved.
    static func expectSameDays(_ new: MacShell.StatsStore, _ old: [StatsFile.Day], at url: URL,
                               sourceLocation: SourceLocation = #_sourceLocation) throws {
        try new.save()
        let days = try JSONDecoder().decode(StatsFile.self, from: Data(contentsOf: url)).days
        #expect(days == old, sourceLocation: sourceLocation)
    }

    /// A directory of its own, removed after; the stores create it when they save.
    static func withDirectory(_ body: (URL) throws -> Void) throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("catav-tests-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: dir) }
        try body(dir)
    }

    /// A recorded frame, `[x, y, width, height]`; nil for none.
    static func rect(_ v: [Double]) -> CGRect? { v.count == 4 ? CGRect(x: v[0], y: v[1], width: v[2], height: v[3]) : nil }

    static func describe(_ r: CGRect) -> String { "(\(r.origin.x) \(r.origin.y) \(r.size.width) \(r.size.height))" }

    /// Writes recorded bytes where a store will find them.
    static func put(_ data: Data, at url: URL) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try data.write(to: url)
    }

    /// An anchor's fields; decodes and encodes as 1.0.0's `CornerAnchor` did (the same keys and
    /// types, the corner by its raw value).
    struct Anchor: Codable, Equatable {
        var displayID: UInt32
        var corner: String
        var offset: CGVector
    }
}

extension StatsPlacementTests.Anchor {
    init(_ a: MacShell.CornerAnchor) { self.init(displayID: a.displayID, corner: a.corner.rawValue, offset: a.offset) }
}
