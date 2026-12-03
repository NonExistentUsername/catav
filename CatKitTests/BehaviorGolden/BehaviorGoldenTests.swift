import Foundation
import Testing
@testable import CatKit

/// Golden master: today's behavior, recorded tick by tick, must be reproduced exactly.
/// Record (on the baseline only): `make golden-record`.
@Suite struct BehaviorGoldenTests {
    // The fixtures moved to rust/ in phase 3b; this file goes away with CatKitTests in Task 4.
    static let fixtures = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appending(path: "../../rust/catav-core/tests/fixtures/golden")

    @Test(arguments: GoldenScenarios.all.map(\.name))
    func matchesRecordedTrace(_ name: String) throws {
        let scenario = try #require(GoldenScenarios.all.first { $0.name == name })
        let trace = GoldenRunner.trace(scenario)
        let url = Self.fixtures.appending(path: "\(name).trace.zlib")
        if ProcessInfo.processInfo.environment["CATAV_RECORD_GOLDEN"] == "1" {
            try FileManager.default.createDirectory(at: Self.fixtures, withIntermediateDirectories: true)
            try (Data(trace.utf8) as NSData).compressed(using: .zlib).write(to: url)
            return
        }
        guard let packed = try? Data(contentsOf: url) else {
            Issue.record("\(name): no fixture — run make golden-record on the baseline")
            return
        }
        let recorded = String(decoding: try (packed as NSData).decompressed(using: .zlib) as Data, as: UTF8.self)
        let a = recorded.split(separator: "\n", omittingEmptySubsequences: false)
        let b = trace.split(separator: "\n", omittingEmptySubsequences: false)
        #expect(a.count == b.count, "\(name): \(a.count) recorded ticks, now \(b.count)")
        for (n, (ra, rb)) in zip(a, b).enumerated() where ra != rb {
            let ta = ra.split(separator: " "), tb = rb.split(separator: " ")
            let i = zip(ta, tb).enumerated().first { _, p in !Self.same(p.0, p.1) }?.offset ?? min(ta.count, tb.count)
            if i == min(ta.count, tb.count), ta.count == tb.count { continue } // only sub-1e-9 differences
            Issue.record("\(name) tick \(n) token \(i): recorded \(i < ta.count ? String(ta[i]) : "∅"), now \(i < tb.count ? String(tb[i]) : "∅")")
            return
        }
    }

    static func same(_ a: Substring, _ b: Substring) -> Bool {
        if a == b { return true }
        guard let x = Double(a), let y = Double(b) else { return false }
        return abs(x - y) <= 1e-9
    }
}
