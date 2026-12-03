import Testing
@testable import MacShell

// Differential test: the keyboard's keys and US labels MacShell asks the core for, held to CatKit's
// tables, 1.0.0's Swift engine, by their recorded copy (`RecordedAnswers`):
// `Fixtures/KeyboardTablesTests.<test>.json`. Each test checks it has every key the live
// comparison with CatKit had.

@Suite struct KeyboardTablesTests {
    /// A key as the tables give it (its position is the core's alone).
    struct Key: Codable, Equatable {
        var code: KeyCode
        /// `character`, `space`, `special` or `modifier:<kind>:<side>`.
        var role: String
        var symbol: String?

        init(_ k: KeyCap) {
            (code, role, symbol) = (k.code, KeyboardTablesTests.name(k.role), k.symbol)
        }
    }

    static func name(_ role: KeyRole) -> String {
        switch role {
        case .character: "character"
        case .space: "space"
        case .special: "special"
        case .modifier(let kind, let side): "modifier:\(kind):\(side)"
        }
    }

    static let layouts: [String: (layout: PhysicalLayout, keys: Int)] = ["ansi": (.ansi, 64), "iso": (.iso, 65), "jis": (.jis, 66)]

    @Test(arguments: ["ansi", "iso", "jis"])
    func keysMatchCatKit(layout name: String) throws {
        let recorded = try RecordedAnswers.load("KeyboardTablesTests.keysMatchCatKit", as: [String: [Key]].self)
        #expect(recorded.count == 3)
        let (layout, count) = try #require(Self.layouts[name])
        let want = try #require(recorded[name])
        #expect(want.count == count)
        let got = KeyboardGeometry.make(layout).keys.map(Key.init)
        #expect(!got.isEmpty)
        #expect(got.count == want.count)
        for (g, w) in zip(got, want) {
            #expect(g.code == w.code)
            #expect(g.role == w.role, "key \(w.code)")
            #expect(g.symbol == w.symbol, "key \(w.code)")
        }
    }

    /// The US labels by key code (decimal).
    @Test func usLabelsMatchCatKit() throws {
        let recorded = try RecordedAnswers.load("KeyboardTablesTests.usLabelsMatchCatKit", as: [String: String].self)
        #expect(recorded.count == 50)
        #expect(!USKeyLabels.labels.isEmpty)
        #expect(Dictionary(uniqueKeysWithValues: USKeyLabels.labels.map { (String($0.key), $0.value) }) == recorded)
    }
}
