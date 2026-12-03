import CoreGraphics
import Foundation
import Testing
@testable import CatKit

// StatsPlacementTests' fixtures: CatKit's answers to its questions (`ShellFixtureRecorder`), and
// the stats files its store wrote.

extension ShellFixtureRecorder {
    @Test func statsPlacementTests() throws {
        typealias T = StatsPlacementTests
        try T.withDirectory { dir in
            // 60 days of history from 2026-10-01 (Kyiv: the clocks go back on 10-25; eight Mondays).
            let url = dir.appendingPathComponent("stats.json")
            let old = CatKit.StatsStore(fileURL: url, calendar: T.calendar)
            var rng = T.Rng(state: 8)
            for n in 0..<60 {
                let day = T.calendar.date(byAdding: .day, value: n, to: T.date(2026, 10, 1, 0))!
                Self.typeADay(day, &rng) { old.recordKey(at: $0, producesCharacter: $1) } wpm: { old.recordWPM($0, at: $1) }
            }
            try old.save()
            #expect(old.allDays.count >= 40)
            try FixtureRecorder.write(Self.savedFile(old, at: url), to: "StatsPlacementTests.aCatKitStatsFileLoads.stats.json")
            try FixtureRecorder.write(Self.queries(old, from: T.date(2026, 9, 17), days: 88), "StatsPlacementTests.aCatKitStatsFileLoads")
        }

        try T.withDirectory { dir in
            // Buddhist: BE 2567-02-12 … 03-06 (2024), Mondays on 02-12, 02-19, 02-26 and 03-04, a
            // leap day and a month's end.
            var buddhist = Calendar(identifier: .buddhist)
            buddhist.timeZone = TimeZone(identifier: "Asia/Bangkok")!
            let url = dir.appendingPathComponent("stats.json")
            let old = CatKit.StatsStore(fileURL: url, calendar: buddhist)
            var rng = T.Rng(state: 13)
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
            try FixtureRecorder.write(Self.savedFile(old, at: url), to: "StatsPlacementTests.aNonGregorianCatKitFileKeepsItsHistory.buddhist.json")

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
            try FixtureRecorder.write(Self.savedFile(jOld, at: jURL), to: "StatsPlacementTests.aNonGregorianCatKitFileKeepsItsHistory.japanese.json")

            let from = buddhist.date(byAdding: .day, value: -3, to: start)!
            try FixtureRecorder.write(T.NonGregorian(buddhist: Self.queries(old, from: from, days: 34), leapDay: T.Day(old.today(leapDay)),
                                     japanese: Self.queries(jOld, from: tokyo.date(from: DateComponents(year: 2026, month: 11, day: 27, hour: 12))!,
                                                            days: 9)),
                      "StatsPlacementTests.aNonGregorianCatKitFileKeepsItsHistory")
        }

        try T.withDirectory { dir in
            // Keys recorded as CatKit's `AppModel` recorded them: presses only, no auto-repeats.
            let url = dir.appendingPathComponent("old.json")
            let old = CatKit.StatsStore(fileURL: url, calendar: T.calendar)
            let inputs = T.recordingInputs()
            for input in inputs {
                let at = Date(timeIntervalSinceReferenceDate: input.t)
                let e = T.keys[input.key].catKit(at: input.t)
                if e.kind == .down, !e.isRepeat { old.recordKey(at: at, producesCharacter: e.producesCharacter) }
                if let wpm = input.wpm { old.recordWPM(wpm, at: at) }
            }
            let queries = Self.queries(old, from: T.date(2026, 10, 13), days: 40)
            let days = try Self.savedDays(old, at: url)
            let later = T.calendar.date(byAdding: .day, value: 370, to: Date(timeIntervalSinceReferenceDate: inputs.last!.t))!
            old.recordKey(at: later, producesCharacter: true)
            let daysAYearOn = try Self.savedDays(old, at: url)
            #expect(old.allDays.count == 1)
            old.reset()
            let queriesAfterReset = Self.queries(old, from: T.date(2026, 10, 13), days: 3)
            try FixtureRecorder.write(T.Recording(inputs: T.digest(inputs), queries: queries, days: days, daysAYearOn: daysAYearOn,
                                  daysAfterReset: try Self.savedDays(old, at: url), queriesAfterReset: queriesAfterReset),
                      "StatsPlacementTests.recordingMatchesCatKit")
        }

        // The typing speed, fed as CatKit's `AppModel` fed its `TypingMetrics`.
        var metrics = CatKit.TypingMetrics()
        let keys = T.wpmInputs()
        var wpm: [Double?] = []
        for input in keys {
            let e = T.keys[input.key].catKit(at: input.t)
            if e.kind == .down, !e.isRepeat { metrics.record(CatKit.KeyInput(e), at: input.t) }
            for probe in T.wpmProbes(input.t) { wpm.append(metrics.wpm(at: probe)) }
        }
        try FixtureRecorder.write(T.Wpm(inputs: T.digest(keys.map { (t: $0.t, key: $0.key, wpm: nil) }), wpm: wpm), "StatsPlacementTests.wpmMatchesCatKit")

        // Placement: each distinct answer once.
        let corners = CatKit.ScreenCorner.allCases.map(\.rawValue)
        var placement = T.PlacementAnswers(corners: corners, inputs: "", answers: [], cases: [])
        var index: [[Double]: Int] = [:]
        var digest = InputDigest()
        for c in T.placementCases(corners: corners) {
            digest.add(c.description)
            let answer = Self.answer(c, corners: corners)
            if let i = index[answer] {
                placement.cases.append(i)
            } else {
                index[answer] = placement.answers.count
                placement.cases.append(placement.answers.count)
                placement.answers.append(answer)
            }
        }
        placement.inputs = digest.hex
        #expect(placement.cases.count == 14_742)
        try FixtureRecorder.write(placement, "StatsPlacementTests.placementMatchesCatKit")

        try FixtureRecorder.write(Self.anchors(), "StatsPlacementTests.anchorJSONRoundTrips")

        var fullScreen = T.FullScreenAnswers(inputs: "", answers: [])
        digest = InputDigest()
        for c in T.fullScreenCases() {
            digest.add(c.windows.map(T.describe).joined(separator: ", ") + " on " + T.describe(c.screen))
            fullScreen.answers.append(CatKit.FullScreen.isFullScreen(appWindowBounds: c.windows, screenFrame: c.screen))
        }
        fullScreen.inputs = digest.hex
        try FixtureRecorder.write(fullScreen, "StatsPlacementTests.fullScreenMatchesCatKit")
    }

    // MARK: - Stats

    /// The file CatKit's store saved, which its mirror (`StatsFile`) reads as CatKit does, and
    /// CatKit reads back with the same days.
    static func savedFile(_ old: CatKit.StatsStore, at url: URL) throws -> Data {
        let data = try Data(contentsOf: url)
        #expect(try JSONDecoder().decode(StatsPlacementTests.StatsFile.self, from: data).days == old.allDays.map { .init($0) })
        return data
    }

    /// The days CatKit's store saves now.
    static func savedDays(_ old: CatKit.StatsStore, at url: URL) throws -> [StatsPlacementTests.StatsFile.Day] {
        try old.save()
        return try JSONDecoder().decode(StatsPlacementTests.StatsFile.self, from: savedFile(old, at: url)).days
    }

    /// CatKit's answers at each of `queryDates`.
    static func queries(_ old: CatKit.StatsStore, from start: Date, days: Int) -> StatsPlacementTests.RecordedQueries {
        typealias T = StatsPlacementTests
        var table: [T.Day] = [], index: [T.Day: Int] = [:]
        func row(_ d: CatKit.DayStats) -> Int {
            let day = T.Day(d)
            if let i = index[day] { return i }
            index[day] = table.count
            table.append(day)
            return table.count - 1
        }
        var answers: [T.RecordedQueries.Answer] = []
        for date in T.queryDates(from: start, days: days) {
            answers.append(.init(date: date.timeIntervalSinceReferenceDate, today: row(old.today(date)),
                                 week: old.week(endingOn: date).map(row), streak: old.streak(asOf: date),
                                 recap: old.recap(for: date).map { .init($0) }))
        }
        return .init(days: table, answers: answers)
    }

    /// One day of keys from a random hour (none on some days, 500 or more on others) and a few
    /// speed samples.
    static func typeADay(_ day: Date, _ rng: inout StatsPlacementTests.Rng, key: (Date, Bool) -> Void, wpm: (Double, Date) -> Void) {
        let count = switch rng.int(0...9) {
        case 0, 1: 0
        case 2...4: rng.int(20...400)
        default: rng.int(500...900)
        }
        var t = day.addingTimeInterval(Double(rng.int(6...20)) * 3_600 + rng.unit() * 600)
        for _ in 0..<count {
            t += StatsPlacementTests.gap(&rng, hours: false)
            key(t, rng.int(0...9) < 8)
        }
        for _ in 0..<(count > 0 ? rng.int(0...4) : 0) {
            wpm(20 + rng.unit() * 90, t)
        }
    }

    // MARK: - Placement

    static func answer(_ c: StatsPlacementTests.PlacementCase, corners: [String]) -> [Double] {
        func rect(_ r: CGRect) -> [Double] { [r.origin.x, r.origin.y, r.size.width, r.size.height].map(Double.init) }
        func catKit(_ a: StatsPlacementTests.Anchor) -> CatKit.CornerAnchor {
            CatKit.CornerAnchor(displayID: a.displayID, corner: CatKit.ScreenCorner(rawValue: a.corner)!, offset: a.offset)
        }
        switch c {
        case let .anchor(frame, visible, id):
            let a = CatKit.Placement.anchor(for: frame, on: visible, displayID: id)
            return [Double(a.displayID), Double(corners.firstIndex(of: a.corner.rawValue)!), Double(a.offset.dx), Double(a.offset.dy)]
        case let .clamp(frame, visible):
            return rect(CatKit.Placement.clamp(frame, into: visible))
        case let .defaultFrame(size, visible):
            return rect(CatKit.Placement.defaultFrame(size: size, mainVisible: visible))
        case let .frame(anchor, size, frames, mainID):
            return rect(CatKit.Placement.frame(for: catKit(anchor), size: size, visibleFrames: frames, mainID: mainID))
        case let .target(anchor, size, frames, mainID, preferredID):
            return CatKit.Placement.targetFrame(anchor: anchor.map(catKit), size: size, visibleFrames: frames, mainID: mainID,
                                                preferredID: preferredID).map(rect) ?? []
        }
    }

    /// The anchors 1.0.0 stored (`AppSettings.store`: `JSONEncoder`'s data) and where they place
    /// the cat, and the anchors of two drags.
    static func anchors() throws -> StatsPlacementTests.AnchorAnswers {
        typealias T = StatsPlacementTests
        let sorted = JSONEncoder()
        sorted.outputFormatting = [.sortedKeys]
        let visible = CGRect(x: -1440, y: 25, width: 1440, height: 875)
        let size = CGSize(width: 180, height: 155)
        var out = T.AnchorAnswers(stored: [], dragged: [])
        for input in T.anchorInputs(corners: CatKit.ScreenCorner.allCases.map(\.rawValue)) {
            let old = CatKit.CornerAnchor(displayID: input.displayID, corner: CatKit.ScreenCorner(rawValue: input.corner)!, offset: input.offset)
            let data = try JSONEncoder().encode(old)
            // `Anchor` reads it as CatKit does, and writes it as CatKit does.
            #expect(try JSONDecoder().decode(T.Anchor.self, from: data) == T.Anchor(old))
            #expect(try JSONDecoder().decode(CatKit.CornerAnchor.self, from: data) == old)
            #expect(try sorted.encode(T.Anchor(old)) == sorted.encode(old))
            let frames = [input.displayID: visible, 2: CGRect(x: 0, y: 0, width: 1512, height: 945)]
            let frame = CatKit.Placement.frame(for: old, size: size, visibleFrames: frames, mainID: 2)
            out.stored.append(.init(stored: String(decoding: data, as: UTF8.self), sorted: String(decoding: try sorted.encode(old), as: UTF8.self),
                                    anchor: T.Anchor(old),
                                    frame: [frame.origin.x, frame.origin.y, frame.size.width, frame.size.height].map(Double.init)))
        }
        for frame in [CGRect(x: -237.25, y: 40.5, width: 180, height: 155), CGRect(x: -1400, y: 700.125, width: 240, height: 206)] {
            let old = CatKit.Placement.anchor(for: frame, on: visible, displayID: 4)
            #expect(try JSONDecoder().decode(CatKit.CornerAnchor.self, from: sorted.encode(old)) == old)
            out.dragged.append(.init(sorted: String(decoding: try sorted.encode(old), as: UTF8.self), anchor: T.Anchor(old)))
        }
        return out
    }
}

extension StatsPlacementTests.Key {
    /// The key as CatKit was given it.
    func catKit(at t: TimeInterval) -> CatKit.KeyEvent {
        let k: CatKit.KeyEvent.Kind = switch kind {
        case .down: .down
        case .up: .up
        case .flags: .flagsChanged(isDown: true)
        }
        return CatKit.KeyEvent(kind: k, code: code, isRepeat: isRepeat, characters: characters,
                               modifiers: CatKit.ModifierSet(rawValue: modifiers), time: t)
    }
}

extension StatsPlacementTests.Day {
    init(_ d: CatKit.DayStats) {
        (day, keys, activeSeconds, wpmSum, wpmCount, peakWPM, averageWPM) =
            (d.day, d.keys, d.activeSeconds, d.wpmSum, d.wpmCount, d.peakWPM, d.averageWPM)
    }
}

extension StatsPlacementTests.Recap {
    init(_ r: CatKit.WeeklyRecap) {
        (keys, previousWeekKeys, bestDay, averageWPM) = (r.keys, r.previousWeekKeys, r.bestDay, r.averageWPM)
    }
}

extension StatsPlacementTests.StatsFile.Day {
    init(_ d: CatKit.DayStats) {
        self.init(day: d.day, keys: d.keys, activeSeconds: d.activeSeconds, wpmSum: d.wpmSum, wpmCount: d.wpmCount, peakWPM: d.peakWPM)
    }
}

extension StatsPlacementTests.Anchor {
    init(_ a: CatKit.CornerAnchor) { self.init(displayID: a.displayID, corner: a.corner.rawValue, offset: a.offset) }
}
