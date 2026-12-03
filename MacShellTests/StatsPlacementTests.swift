import CoreGraphics
import Foundation
import Testing
@testable import CatKit
@testable import MacShell

// Differential tests: MacShell's stats store, typing speed and placement (on the Rust core) against
// CatKit's, the reference until phase 3b records them as fixtures. Both modules declare the same
// names (`StatsStore`, `DayStats`, `Placement`, `KeyEvent`, …), so every shared name here is
// qualified with its module, and key codes are numbers (both declare the named ones on `UInt16`).
// CatKit is imported only in the differential test files.

@Suite struct StatsPlacementTests {
    // MARK: - Stats

    /// Review Focus 1, upgrading from 1.0.0: a stats file CatKit's store wrote loads unchanged, and
    /// every query answers as CatKit's over 60 days of history and the weeks around them. The file
    /// MacShell then writes loads back in CatKit with the same days (a downgrade keeps them).
    @Test func aCatKitStatsFileLoads() throws {
        try Self.withDirectory { dir in
            let url = dir.appendingPathComponent("stats.json")
            let old = CatKit.StatsStore(fileURL: url, calendar: Self.calendar)
            var rng = Rng(state: 8)
            // 2026-10-01 … 11-29: the clocks go back on 10-25 (Kyiv), eight Mondays.
            for n in 0..<60 {
                let day = Self.calendar.date(byAdding: .day, value: n, to: Self.date(2026, 10, 1, 0))!
                Self.typeADay(day, &rng) { old.recordKey(at: $0, producesCharacter: $1) } wpm: { old.recordWPM($0, at: $1) }
            }
            try old.save()
            let written = try Data(contentsOf: url)

            let new = MacShell.StatsStore(fileURL: url, calendar: Self.calendar)
            try new.load()
            #expect(try Data(contentsOf: url) == written, "loading doesn't write")
            let (recaps, longestStreak) = Self.expectSameQueries(new, old, from: Self.date(2026, 9, 17), days: 88)
            #expect(recaps >= 7)
            #expect(longestStreak >= 3)

            try new.save()
            let reloaded = CatKit.StatsStore(fileURL: url, calendar: Self.calendar)
            try reloaded.load()
            #expect(reloaded.allDays == old.allDays)
            #expect(old.allDays.count >= 40)
        }
    }

    /// The ruling on 1.0.0's calendars: CatKit named days in the person's calendar, so a Thai
    /// (Buddhist) or Japanese file holds that calendar's year numbers, while MacShell counts
    /// Gregorian days. Loading re-keys such a file's days to their Gregorian dates, once (what it
    /// saves is version 2, which loads as it is), and every query answers as CatKit's on the same
    /// dates, the days named in Gregorian. The history has a leap day (BE 2567 is 2024) and a
    /// month's end.
    @Test func aNonGregorianCatKitFileKeepsItsHistory() throws {
        try Self.withDirectory { dir in
            var buddhist = Calendar(identifier: .buddhist)
            buddhist.timeZone = TimeZone(identifier: "Asia/Bangkok")!
            let url = dir.appendingPathComponent("stats.json")
            let old = CatKit.StatsStore(fileURL: url, calendar: buddhist)
            var rng = Rng(state: 13)
            // BE 2567-02-12 … 03-06 (2024): Mondays on 02-12, 02-19, 02-26 and 03-04.
            let start = buddhist.date(from: DateComponents(year: 2567, month: 2, day: 12))!
            for n in 0..<24 {
                let day = buddhist.date(byAdding: .day, value: n, to: start)!
                Self.typeADay(day, &rng) { old.recordKey(at: $0, producesCharacter: $1) } wpm: { old.recordWPM($0, at: $1) }
            }
            let leapDay = buddhist.date(from: DateComponents(year: 2567, month: 2, day: 29, hour: 23))!
            for i in 0..<3 { old.recordKey(at: leapDay.addingTimeInterval(Double(i)), producesCharacter: true) }
            try old.save()
            #expect(old.allDays.allSatisfy { $0.day.hasPrefix("2567-") }, "CatKit named the days in Buddhist years")
            #expect(old.allDays.contains { $0.day == "2567-02-29" })

            let new = MacShell.StatsStore(fileURL: url, calendar: buddhist)
            try new.load()
            let gregorian = { (key: String) in String(Int(key.prefix(4))! - 543) + key.dropFirst(4) }
            let from = buddhist.date(byAdding: .day, value: -3, to: start)!
            let (recaps, longest) = Self.expectSameQueries(new, old, from: from, days: 34, rekey: gregorian)
            #expect(recaps >= 3)
            #expect(longest >= 1)
            #expect(Self.day(new.today(leapDay)) == Self.day(old.today(leapDay), gregorian))
            #expect(Self.day(new.today(leapDay)).day == "2024-02-29")

            // Saved as version 2 with the same numbers under Gregorian days; a second load and save
            // changes nothing.
            try new.save()
            let first = try Data(contentsOf: url)
            let file = try JSONDecoder().decode(StatsFile.self, from: first)
            #expect(file.version == 2)
            #expect(file.days == old.allDays.map { var d = $0; d.day = gregorian(d.day); return d })
            let again = MacShell.StatsStore(fileURL: url, calendar: buddhist)
            try again.load()
            try again.save()
            #expect(try Data(contentsOf: url) == first)
            _ = Self.expectSameQueries(again, old, from: from, days: 34, rekey: gregorian)

            // Japanese: years counted in the era (Reiwa 8 is 2026), the era not in the key.
            var japanese = Calendar(identifier: .japanese)
            japanese.timeZone = TimeZone(identifier: "Asia/Tokyo")!
            var tokyo = Calendar(identifier: .gregorian)
            tokyo.timeZone = japanese.timeZone
            let jURL = dir.appendingPathComponent("japanese.json")
            let jOld = CatKit.StatsStore(fileURL: jURL, calendar: japanese)
            for (day, keys) in [(30, 600), (31, 120)] {
                let morning = tokyo.date(from: DateComponents(year: 2026, month: day == 30 ? 11 : 12, day: day == 30 ? 30 : 1, hour: 9))!
                for i in 0..<keys { jOld.recordKey(at: morning.addingTimeInterval(Double(i) * 0.3), producesCharacter: i % 5 != 0) }
                jOld.recordWPM(61.5, at: morning)
            }
            try jOld.save()
            #expect(jOld.allDays.map(\.day) == ["0008-11-30", "0008-12-01"])
            let jNew = MacShell.StatsStore(fileURL: jURL, calendar: japanese)
            try jNew.load()
            let reiwa = { (key: String) in String(Int(key.prefix(4))! + 2018) + key.dropFirst(4) }
            _ = Self.expectSameQueries(jNew, jOld, from: tokyo.date(from: DateComponents(year: 2026, month: 11, day: 27, hour: 12))!,
                                       days: 9, rekey: reiwa)
            #expect(Self.day(jNew.today(tokyo.date(from: DateComponents(year: 2026, month: 11, day: 30, hour: 12))!)).day == "2026-11-30")
        }
    }

    /// Keys and speeds recorded into both stores, as CatKit's `AppModel` recorded them (presses
    /// only, no auto-repeats), over midnights, the end of daylight saving and pauses either side of
    /// the 2 s active gap; a year later the old days are pruned from both.
    @Test func recordingMatchesCatKit() throws {
        try Self.withDirectory { dir in
            let old = CatKit.StatsStore(fileURL: dir.appendingPathComponent("old.json"), calendar: Self.calendar)
            let new = MacShell.StatsStore(fileURL: dir.appendingPathComponent("new.json"), calendar: Self.calendar)
            var rng = Rng(state: 3)
            var t = Self.date(2026, 10, 20, 21).timeIntervalSinceReferenceDate
            for _ in 0..<8000 {
                t += Self.gap(&rng)
                let key = Self.keys[rng.int(0...Self.keys.count - 1)]
                let at = Date(timeIntervalSinceReferenceDate: t)
                let e = key.catKit(at: t)
                if e.kind == .down, !e.isRepeat { old.recordKey(at: at, producesCharacter: e.producesCharacter) }
                new.recordKey(key.shell(at: t), at: at)
                if rng.int(0...30) == 0 {
                    let wpm = rng.unit() * 130 - 10   // a few aren't speeds
                    old.recordWPM(wpm, at: at)
                    new.recordWPM(wpm, at: at)
                }
            }
            let last = Date(timeIntervalSinceReferenceDate: t)
            let (recaps, longestStreak) = Self.expectSameQueries(new, old, from: Self.date(2026, 10, 13), days: 40)
            #expect(recaps >= 2)
            #expect(longestStreak >= 2)
            try Self.expectSameDays(new, old, in: dir)

            // A year on, one key: every older day is pruned.
            let later = Self.calendar.date(byAdding: .day, value: 370, to: last)!
            old.recordKey(at: later, producesCharacter: true)
            new.recordKey(Self.keys[0].shell(at: later.timeIntervalSinceReferenceDate), at: later)
            try Self.expectSameDays(new, old, in: dir)
            #expect(old.allDays.count == 1)
            #expect(Self.day(new.today(later)).keys == 1)

            // Reset empties both (and saves).
            old.reset()
            new.reset()
            _ = Self.expectSameQueries(new, old, from: Self.date(2026, 10, 13), days: 3)
            #expect(Self.day(new.today(later)).keys == 0)
            try Self.expectSameDays(new, old, in: dir)
        }
    }

    /// The typing speed, fed as CatKit's `AppModel` fed its `TypingMetrics` (presses only, no
    /// auto-repeats), asked after every key and between keys.
    @Test func wpmMatchesCatKit() {
        var metrics = CatKit.TypingMetrics()
        let new = MacShell.StatsStore(fileURL: nil, calendar: Self.calendar)
        var rng = Rng(state: 5)
        var t = Self.date(2026, 12, 3, 9).timeIntervalSinceReferenceDate
        var speeds = 0, firstMismatch: String?
        for i in 0..<6000 {
            // Bursts of fast typing, short pauses, and now and then a long one.
            t += i % 400 == 399 ? 40 + rng.unit() * 60 : (rng.int(0...20) == 0 ? 0.5 + rng.unit() * 3 : 0.04 + rng.unit() * 0.3)
            let key = Self.keys[rng.int(0...Self.keys.count - 1)]
            let e = key.catKit(at: t)
            if e.kind == .down, !e.isRepeat { metrics.record(CatKit.KeyInput(e), at: t) }
            new.recordKey(key.shell(at: t), at: Date(timeIntervalSinceReferenceDate: t))
            for probe in [t, t + 0.05, t + 1.9, t + 2.5, t + 61] {
                let old = metrics.wpm(at: probe), got = new.wpm(at: Date(timeIntervalSinceReferenceDate: probe))
                if old != nil { speeds += 1 }
                if got != old, firstMismatch == nil { firstMismatch = "key \(i) at +\(probe - t): \(String(describing: got)) vs \(String(describing: old))" }
            }
        }
        #expect(firstMismatch == nil, "\(firstMismatch ?? "")")
        #expect(speeds > 10_000)
    }

    // MARK: - Placement

    /// Every placement function over a grid of window frames, anchors (each corner, offsets in and
    /// beyond the screen), screen sets (one, two either side, three, none) and display ids
    /// (attached or not; main and preferred or not).
    @Test func placementMatchesCatKit() {
        let screenSets: [[UInt32: CGRect]] = [
            [1: CGRect(x: 0, y: 0, width: 1440, height: 875)],
            [1: CGRect(x: 0, y: 70, width: 1512, height: 875), 5: CGRect(x: -1920, y: -300, width: 1920, height: 1055)],
            [2: CGRect(x: 0, y: 0, width: 2560, height: 1415), 3: CGRect(x: 2560, y: 400, width: 1280, height: 775),
             9: CGRect(x: 0.5, y: 1440, width: 1728.25, height: 1085)],
            [:],
        ]
        let sizes = [CGSize(width: 140, height: 120), CGSize(width: 180, height: 155), CGSize(width: 240, height: 206)]
        let origins = [CGPoint(x: 16, y: 16), CGPoint(x: 1200.5, y: 40.25), CGPoint(x: 700, y: 400), CGPoint(x: 20, y: 760),
                       CGPoint(x: 1300, y: 700), CGPoint(x: -50, y: -30), CGPoint(x: 1500, y: 900), CGPoint(x: -1800, y: 500),
                       CGPoint(x: 2600, y: 1000), CGPoint(x: 100, y: 2400)]
        let ids: [UInt32] = [1, 2, 3, 5, 9, 42]
        let offsets = [CGVector(dx: 16, dy: 16), CGVector(dx: 0, dy: 0), CGVector(dx: -30, dy: 500.5), CGVector(dx: 3000, dy: 12.75)]
        var compared = 0
        func same<T: Equatable>(_ new: T, _ old: T, _ what: @autoclosure () -> String) {
            compared += 1
            #expect(new == old, "\(what())")
        }

        for frames in screenSets {
            for (id, visible) in frames {
                for origin in origins {
                    for size in sizes {
                        let frame = CGRect(origin: origin, size: size)
                        let new = MacShell.Placement.anchor(for: frame, on: visible, displayID: id)
                        let old = CatKit.Placement.anchor(for: frame, on: visible, displayID: id)
                        same(Self.anchor(new), Self.anchor(old), "anchor \(frame) on \(visible)")
                        same(MacShell.Placement.clamp(frame, into: visible), CatKit.Placement.clamp(frame, into: visible), "clamp \(frame)")
                    }
                }
                for size in sizes {
                    same(MacShell.Placement.defaultFrame(size: size, mainVisible: visible),
                         CatKit.Placement.defaultFrame(size: size, mainVisible: visible), "default \(size)")
                }
            }
            for corner in CatKit.ScreenCorner.allCases {
                for offset in offsets {
                    for id in ids {
                        let old = CatKit.CornerAnchor(displayID: id, corner: corner, offset: offset)
                        let new = MacShell.CornerAnchor(displayID: id, corner: MacShell.ScreenCorner(rawValue: corner.rawValue)!, offset: offset)
                        for size in sizes {
                            // CatKit falls back to an arbitrary display when neither the anchor's nor
                            // the main one is attached (the core takes the lowest id); the app always
                            // passes an attached main display.
                            for mainID in ids where frames[mainID] != nil || frames[id] != nil || frames.count <= 1 {
                                same(MacShell.Placement.frame(for: new, size: size, visibleFrames: frames, mainID: mainID),
                                     CatKit.Placement.frame(for: old, size: size, visibleFrames: frames, mainID: mainID),
                                     "frame for \(old) main \(mainID) in \(frames)")
                            }
                            for mainID in [nil] + ids {
                                same(MacShell.Placement.targetFrame(anchor: new, size: size, visibleFrames: frames, mainID: mainID, preferredID: nil),
                                     CatKit.Placement.targetFrame(anchor: old, size: size, visibleFrames: frames, mainID: mainID, preferredID: nil),
                                     "target for \(old) main \(String(describing: mainID))")
                            }
                        }
                    }
                }
            }
            for size in sizes {
                for mainID in [nil] + ids {
                    for preferredID in [nil] + ids {
                        same(MacShell.Placement.targetFrame(anchor: nil, size: size, visibleFrames: frames, mainID: mainID, preferredID: preferredID),
                             CatKit.Placement.targetFrame(anchor: nil, size: size, visibleFrames: frames, mainID: mainID, preferredID: preferredID),
                             "target main \(String(describing: mainID)) preferred \(String(describing: preferredID)) in \(frames)")
                    }
                }
            }
        }
        #expect(compared > 10_000)
        #expect(MacShell.Placement.targetFrame(anchor: nil, size: sizes[0], visibleFrames: [:], mainID: 1, preferredID: 1) == nil)
    }

    /// Review Focus 1: the anchor 1.0.0 stored (`catav.anchor`, `JSONEncoder`'s data) reads back as
    /// MacShell's `CornerAnchor` field for field, encodes as CatKit's did, and places the cat where
    /// CatKit does through the core; the core's own anchors store the same way.
    @Test func anchorJSONRoundTrips() throws {
        let suite = "catav.tests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let sorted = JSONEncoder()
        sorted.outputFormatting = [.sortedKeys]
        let visible = CGRect(x: -1440, y: 25, width: 1440, height: 875)
        let size = CGSize(width: 180, height: 155)

        for corner in CatKit.ScreenCorner.allCases {
            for offset in [CGVector(dx: 16, dy: 16), CGVector(dx: 0.1 + 0.2, dy: -12.75), CGVector(dx: 1234.5678901234567, dy: 0)] {
                for id: UInt32 in [1, 69_733_382, .max] {
                    let old = CatKit.CornerAnchor(displayID: id, corner: corner, offset: offset)
                    defaults.set(try JSONEncoder().encode(old), forKey: "catav.anchor")   // AppSettings.store

                    let data = try #require(defaults.data(forKey: "catav.anchor"))
                    let new = try JSONDecoder().decode(MacShell.CornerAnchor.self, from: data)
                    #expect(Self.anchor(new) == Self.anchor(old))
                    #expect(try sorted.encode(new) == sorted.encode(old))
                    #expect(try JSONDecoder().decode(CatKit.CornerAnchor.self, from: JSONEncoder().encode(new)) == old)

                    let frames = [id: visible, 2: CGRect(x: 0, y: 0, width: 1512, height: 945)]
                    #expect(MacShell.Placement.frame(for: new, size: size, visibleFrames: frames, mainID: 2)
                        == CatKit.Placement.frame(for: old, size: size, visibleFrames: frames, mainID: 2))
                }
            }
        }

        // After a drag: the core's anchor stores as CatKit's would.
        for frame in [CGRect(x: -237.25, y: 40.5, width: 180, height: 155), CGRect(x: -1400, y: 700.125, width: 240, height: 206)] {
            let new = MacShell.Placement.anchor(for: frame, on: visible, displayID: 4)
            let old = CatKit.Placement.anchor(for: frame, on: visible, displayID: 4)
            #expect(try sorted.encode(new) == sorted.encode(old))
            defaults.set(try JSONEncoder().encode(new), forKey: "catav.anchor")
            let stored = try #require(defaults.data(forKey: "catav.anchor"))
            #expect(try JSONDecoder().decode(CatKit.CornerAnchor.self, from: stored) == old)
        }
    }

    /// Full screen: one of the app's windows within 1 pt of the screen's frame, each edge.
    @Test func fullScreenMatchesCatKit() {
        let screens = [CGRect(x: 0, y: 0, width: 1440, height: 900), CGRect(x: -1920, y: -180, width: 1920, height: 1080)]
        let other = CGRect(x: 100, y: 100, width: 800, height: 600)
        var answers: Set<Bool> = []
        for screen in screens {
            for delta: CGFloat in [0, 0.5, -0.5, 1, -1, 1.0001, -1.5, 2] {
                let windows = [
                    screen.offsetBy(dx: delta, dy: 0), screen.offsetBy(dx: 0, dy: delta),
                    CGRect(origin: screen.origin, size: CGSize(width: screen.width + delta, height: screen.height)),
                    CGRect(origin: screen.origin, size: CGSize(width: screen.width, height: screen.height - delta)),
                    screen.insetBy(dx: delta, dy: delta),
                ]
                for window in windows {
                    for list in [[window], [other, window], [window, other]] {
                        let new = MacShell.FullScreen.isFullScreen(appWindowBounds: list, screenFrame: screen)
                        #expect(new == CatKit.FullScreen.isFullScreen(appWindowBounds: list, screenFrame: screen), "\(list) on \(screen)")
                        answers.insert(new)
                    }
                }
            }
            #expect(!MacShell.FullScreen.isFullScreen(appWindowBounds: [], screenFrame: screen))
            #expect(!MacShell.FullScreen.isFullScreen(appWindowBounds: [other], screenFrame: screen))
        }
        #expect(answers == [true, false])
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

    /// A key as both modules see it.
    struct Key {
        enum Kind { case down, up, flags }
        var kind = Kind.down
        var code: UInt16
        var characters: String
        var modifiers: UInt8 = 0
        var isRepeat = false

        func catKit(at t: TimeInterval) -> CatKit.KeyEvent {
            let k: CatKit.KeyEvent.Kind = switch kind {
            case .down: .down
            case .up: .up
            case .flags: .flagsChanged(isDown: true)
            }
            return CatKit.KeyEvent(kind: k, code: code, isRepeat: isRepeat, characters: characters,
                                   modifiers: CatKit.ModifierSet(rawValue: modifiers), time: t)
        }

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

    /// One day of keys from a random hour (none on some days, 500 or more on others) and a few
    /// speed samples.
    static func typeADay(_ day: Date, _ rng: inout Rng, key: (Date, Bool) -> Void, wpm: (Double, Date) -> Void) {
        let count = switch rng.int(0...9) {
        case 0, 1: 0
        case 2...4: rng.int(20...400)
        default: rng.int(500...900)
        }
        var t = day.addingTimeInterval(Double(rng.int(6...20)) * 3_600 + rng.unit() * 600)
        for _ in 0..<count {
            t += gap(&rng, hours: false)
            key(t, rng.int(0...9) < 8)
        }
        for _ in 0..<(count > 0 ? rng.int(0...4) : 0) {
            wpm(20 + rng.unit() * 90, t)
        }
    }

    /// A day's numbers, comparable across the two modules.
    struct Day: Equatable {
        let day: String
        let keys: Int
        let activeSeconds, wpmSum: Double
        let wpmCount: Int
        let peakWPM: Double
        let averageWPM: Double?
    }

    /// `rekey`: CatKit's day key as MacShell names the day (Gregorian).
    static func day(_ d: CatKit.DayStats, _ rekey: (String) -> String = { $0 }) -> Day {
        Day(day: rekey(d.day), keys: d.keys, activeSeconds: d.activeSeconds, wpmSum: d.wpmSum, wpmCount: d.wpmCount,
            peakWPM: d.peakWPM, averageWPM: d.averageWPM)
    }

    static func day(_ d: MacShell.DayStats) -> Day {
        Day(day: d.day, keys: d.keys, activeSeconds: d.activeSeconds, wpmSum: d.wpmSum, wpmCount: d.wpmCount,
            peakWPM: d.peakWPM, averageWPM: d.averageWPM)
    }

    /// A stats file as both stores write it.
    struct StatsFile: Decodable {
        let version: Int
        let days: [CatKit.DayStats]
    }

    struct Recap: Equatable {
        let keys, previousWeekKeys: Int
        let bestDay: String?
        let averageWPM: Double?
    }

    static func recap(_ r: CatKit.WeeklyRecap?, _ rekey: (String) -> String = { $0 }) -> Recap? {
        r.map { Recap(keys: $0.keys, previousWeekKeys: $0.previousWeekKeys, bestDay: $0.bestDay.map(rekey), averageWPM: $0.averageWPM) }
    }

    static func recap(_ r: MacShell.WeeklyRecap?) -> Recap? {
        r.map { Recap(keys: $0.keys, previousWeekKeys: $0.previousWeekKeys, bestDay: $0.bestDay, averageWPM: $0.averageWPM) }
    }

    struct Anchor: Equatable {
        let displayID: UInt32
        let corner: String
        let offset: CGVector
    }

    static func anchor(_ a: CatKit.CornerAnchor) -> Anchor { Anchor(displayID: a.displayID, corner: a.corner.rawValue, offset: a.offset) }
    static func anchor(_ a: MacShell.CornerAnchor) -> Anchor { Anchor(displayID: a.displayID, corner: a.corner.rawValue, offset: a.offset) }

    /// Today, the week, the streak and the recap on each of `days` days from `start`, early, at noon
    /// and late; returns how many recaps there were and the longest streak. `rekey` names CatKit's
    /// days as MacShell does (its Gregorian day, for a store on another calendar).
    @discardableResult
    static func expectSameQueries(_ new: MacShell.StatsStore, _ old: CatKit.StatsStore, from start: Date, days: Int,
                                  rekey: (String) -> String = { $0 }) -> (Int, Int) {
        var recaps = 0, longest = 0
        for n in 0..<days {
            let noon = calendar.date(byAdding: .day, value: n, to: start)!
            for date in [noon.addingTimeInterval(-11.5 * 3_600), noon, noon.addingTimeInterval(11.75 * 3_600)] {
                #expect(day(new.today(date)) == day(old.today(date), rekey), "today \(date)")
                #expect(new.week(endingOn: date).map { day($0) } == old.week(endingOn: date).map { day($0, rekey) }, "week \(date)")
                let streak = new.streak(asOf: date)
                #expect(streak == old.streak(asOf: date), "streak \(date)")
                #expect(recap(new.recap(for: date)) == recap(old.recap(for: date), rekey), "recap \(date)")
                if old.recap(for: date) != nil { recaps += 1 }
                longest = max(longest, streak)
            }
        }
        return (recaps / 3, longest)
    }

    /// Both stores save the same days.
    static func expectSameDays(_ new: MacShell.StatsStore, _ old: CatKit.StatsStore, in dir: URL) throws {
        struct File: Decodable { let days: [CatKit.DayStats] }
        try new.save()
        try old.save()
        let newDays = try JSONDecoder().decode(File.self, from: Data(contentsOf: dir.appendingPathComponent("new.json"))).days
        let oldDays = try JSONDecoder().decode(File.self, from: Data(contentsOf: dir.appendingPathComponent("old.json"))).days
        #expect(newDays == oldDays)
        #expect(newDays == old.allDays)
    }

    /// A directory of its own, removed after; the stores create it when they save.
    static func withDirectory(_ body: (URL) throws -> Void) throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("catav-tests-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: dir) }
        try body(dir)
    }
}
