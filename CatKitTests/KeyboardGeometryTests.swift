import CoreGraphics
import Testing
@testable import CatKit

@Suite struct KeyboardGeometryTests {
    let ansi = KeyboardGeometry.make(.ansi)
    let iso = KeyboardGeometry.make(.iso)
    let jis = KeyboardGeometry.make(.jis)

    private func rowWidths(_ g: KeyboardGeometry) -> [Double] {
        // Group keys by the row their top edge sits in; tall keys count in their top row.
        var rows: [Int: Double] = [:]
        for key in g.keys {
            let row = Int(((key.rect.minY - KeyboardGeometry.rowOrigin) / KeyboardGeometry.rowPitch).rounded())
            if key.rect.height < 0.9 { continue } // stacked half-height arrows counted via their column
            rows[row, default: 0] += key.rect.width
        }
        // the ↑/↓ column is one unit wide in the bottom row
        rows[4, default: 0] += 1
        return (0..<5).map { rows[$0] ?? 0 }
    }

    @Test func ansiRowsAreEqualWidth() {
        for w in rowWidths(ansi) { #expect(abs(w - 14.5) < 0.01) }
        #expect(abs(ansi.size.width - 14.5) < 0.01)
    }

    @Test func ansiQIsLeftOfW() {
        let q = try! #require(ansi.cap(for: KeyCode.q)), w = try! #require(ansi.cap(for: KeyCode.w))
        #expect(q.rect.maxX <= w.rect.minX + 0.001)
        #expect(q.rect.minY == w.rect.minY)
    }

    @Test func ansiAHasCharacterRole() {
        #expect(ansi.cap(for: KeyCode.a)?.role == .character)
        #expect(ansi.cap(for: KeyCode.space)?.role == .space)
    }

    @Test func isoHasSectionKeyTopLeft() {
        let s = try! #require(iso.cap(for: KeyCode.isoSection))
        #expect(s.rect.minX == 0)
        #expect(abs(s.rect.minY - KeyboardGeometry.rowOrigin) < 0.001)
    }

    @Test func isoGraveSitsBetweenLeftShiftAndZ() {
        let shift = try! #require(iso.cap(for: KeyCode.leftShift))
        let grave = try! #require(iso.cap(for: KeyCode.grave))
        let z = try! #require(iso.cap(for: KeyCode.z))
        #expect(shift.rect.maxX <= grave.rect.minX + 0.001)
        #expect(grave.rect.maxX <= z.rect.minX + 0.001)
        #expect(grave.rect.minY == z.rect.minY)
    }

    @Test func isoReturnSpansTwoRows() {
        let ret = try! #require(iso.cap(for: KeyCode.return))
        #expect(abs(ret.rect.height - 2 * KeyboardGeometry.rowPitch) < 0.01)
    }

    @Test func jisHasYenAndKana() {
        #expect(jis.cap(for: KeyCode.jisYen) != nil)
        #expect(jis.cap(for: KeyCode.jisKana) != nil)
        #expect(jis.cap(for: KeyCode.jisEisu) != nil)
        #expect(jis.cap(for: KeyCode.jisUnderscore) != nil)
    }

    @Test func escapeAndFKeysMapToStrip() {
        let esc = try! #require(ansi.stripTarget(for: KeyCode.escape))
        let f5 = try! #require(ansi.stripTarget(for: KeyCode.f5))
        let f12 = try! #require(ansi.stripTarget(for: KeyCode.f12))
        #expect(ansi.stripRect.contains(CGPoint(x: f5.midX, y: f5.midY)))
        #expect(esc.midX < f5.midX && f5.midX < f12.midX)
        #expect(ansi.stripTarget(for: KeyCode.a) == nil)
    }

    @Test func unknownKeyCodeReturnsNil() {
        #expect(ansi.cap(for: 0x47) == nil) // keypad clear
        #expect(ansi.stripTarget(for: 0x47) == nil)
    }

    @Test func modifiersHaveSides() {
        #expect(ansi.cap(for: KeyCode.leftShift)?.role == .modifier(.shift, .left))
        #expect(ansi.cap(for: KeyCode.rightCommand)?.role == .modifier(.command, .right))
        #expect(ansi.cap(for: KeyCode.option)?.role == .modifier(.option, .left))
    }

    @Test func aliasesResolveToCanonicalCaps() {
        // forward delete → delete, keypad 5 → 5, right control → control (MacBooks have no right control)
        #expect(ansi.cap(for: KeyCode.forwardDelete)?.code == KeyCode.delete)
        #expect(ansi.cap(for: KeyCode.keypad5)?.code == KeyCode.five)
        #expect(ansi.cap(for: KeyCode.rightControl)?.code == KeyCode.control)
        #expect(ansi.cap(for: 0x45)?.code == KeyCode.equal) // keypad +
        #expect(ansi.cap(for: 0x4B)?.code == KeyCode.slash) // keypad /
    }

    @Test func everyCapCodeIsUniqueAndLookupRoundTrips() {
        for layout in [ansi, iso, jis] {
            let codes = layout.keys.map(\.code)
            #expect(Set(codes).count == codes.count)
            for key in layout.keys { #expect(layout.cap(for: key.code) == key) }
        }
    }
}
