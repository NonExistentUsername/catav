import Foundation
import Testing
@testable import CatKit

func keyDown(_ code: KeyCode, _ chars: String, at t: TimeInterval, mods: ModifierSet = [], isRepeat: Bool = false) -> KeyEvent {
    KeyEvent(kind: .down, code: code, isRepeat: isRepeat, characters: chars, modifiers: mods, time: t)
}

@Suite struct TypingMetricsTests {
    let letter = KeyInput(keyDown(.a, "a", at: 0))
    let delete = KeyInput(keyDown(.delete, "\u{7f}", at: 0))

    @Test func producesCharacterRules() {
        #expect(keyDown(.a, "a", at: 0).producesCharacter)
        #expect(keyDown(.space, " ", at: 0).producesCharacter)
        #expect(!keyDown(.return, "\r", at: 0).producesCharacter)
        #expect(!keyDown(.delete, "\u{7f}", at: 0).producesCharacter)
        #expect(!keyDown(.c, "c", at: 0, mods: [.command]).producesCharacter)
        #expect(!keyDown(.leftArrow, "\u{F702}", at: 0).producesCharacter)
        #expect(!keyDown(.a, "", at: 0).producesCharacter)
        let up = KeyEvent(kind: .up, code: .a, isRepeat: false, characters: "a", modifiers: [], time: 0)
        #expect(!up.producesCharacter)
    }

    @Test func wpmFrom60Chars() throws {
        var m = TypingMetrics()
        for i in 0..<300 { m.record(letter, at: Double(i) * 0.2) }
        let wpm = try #require(m.wpm(at: 59.8))
        #expect(abs(wpm - 60) < 1)
    }

    @Test func wpmIgnoresLongGaps() throws {
        var m = TypingMetrics()
        for i in 0..<100 { m.record(letter, at: Double(i) * 0.2) }
        for i in 0..<100 { m.record(letter, at: 29.8 + Double(i) * 0.2) }
        let wpm = try #require(m.wpm(at: 49.6))
        #expect(wpm > 55) // a naive wall-clock average would give ~48
    }

    @Test func wpmNilWithTooFewKeys() {
        var m = TypingMetrics()
        m.record(letter, at: 0)
        #expect(m.wpm(at: 1) == nil)
    }

    @Test func inZoneNeedsFiveSeconds() {
        var m = TypingMetrics()
        var t = 0.0
        var zoneAt3 = true, zoneAt10 = false
        while t < 10.05 {
            m.record(letter, at: t) // 0.12 s spacing = 100 WPM
            let z = m.inZone(at: t)
            if abs(t - 3.0) < 0.07 { zoneAt3 = z }
            zoneAt10 = z
            t += 0.12
        }
        #expect(zoneAt3 == false)
        #expect(zoneAt10 == true)
    }

    @Test func leavesZoneBelowSixty() {
        var m = TypingMetrics()
        var t = 0.0
        while t < 12 { m.record(letter, at: t); _ = m.inZone(at: t); t += 0.12 }
        do { let r = m.inZone(at: t); #expect(r) }
        // stop typing: WPM over the window drops as time passes with no keys
        do { let r = m.inZone(at: t + 30); #expect(r == false) }
    }

    @Test func deleteSpreeFiresOncePerSpree() {
        var m = TypingMetrics()
        var fired: [Bool] = []
        for i in 0..<6 {
            let t = Double(i) * 0.4
            m.record(delete, at: t)
            fired.append(m.deleteSpree(at: t))
        }
        #expect(fired == [false, false, false, false, true, false])
        // a new spree after a quiet period can fire again
        for i in 0..<5 {
            let t = 10 + Double(i) * 0.4
            m.record(delete, at: t)
            let fired = m.deleteSpree(at: t)
            if i == 4 { #expect(fired) }
        }
    }
}
