import Testing
@testable import CatKit
@testable import MacShell

// Differential test: the keyboard's keys and US labels MacShell asks the core for, against
// CatKit's tables (the reference until phase 3b). Both modules declare the same names
// (`KeyboardGeometry`, `KeyCap`, `KeyRole`, `USKeyLabels`), so each is qualified.

@Suite struct KeyboardTablesTests {
    private static func name(_ role: CatKit.KeyRole) -> String {
        switch role {
        case .character: "character"
        case .space: "space"
        case .special: "special"
        case .modifier(let kind, let side): "modifier:\(kind):\(side)"
        }
    }

    private static func name(_ role: MacShell.KeyRole) -> String {
        switch role {
        case .character: "character"
        case .space: "space"
        case .special: "special"
        case .modifier(let kind, let side): "modifier:\(kind):\(side)"
        }
    }

    @Test(arguments: [(CatKit.PhysicalLayout.ansi, MacShell.PhysicalLayout.ansi),
                      (.iso, .iso), (.jis, .jis)])
    func keysMatchCatKit(old: CatKit.PhysicalLayout, new: MacShell.PhysicalLayout) {
        let want = CatKit.KeyboardGeometry.make(old).keys
        let got = MacShell.KeyboardGeometry.make(new).keys
        #expect(!got.isEmpty)
        #expect(got.count == want.count)
        for (g, w) in zip(got, want) {
            #expect(g.code == w.code)
            #expect(Self.name(g.role) == Self.name(w.role), "key \(w.code)")
            #expect(g.symbol == w.symbol, "key \(w.code)")
        }
    }

    @Test func usLabelsMatchCatKit() {
        #expect(!MacShell.USKeyLabels.labels.isEmpty)
        #expect(MacShell.USKeyLabels.labels == CatKit.USKeyLabels.labels)
    }
}
