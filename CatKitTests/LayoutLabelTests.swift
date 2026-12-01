import Carbon
import CoreGraphics
import Testing
@testable import CatKit

@Suite struct LayoutLabelTests {
    let geometry = KeyboardGeometry.make(.ansi)

    @Test func usLayoutLabelsLetters() throws {
        let us = try #require(LayoutLabels.inputSource(id: "com.apple.keylayout.US"))
        let labels = LayoutLabels.labels(for: us, geometry: geometry)
        #expect(labels[.a] == "A")
        #expect(labels[.q] == "Q")
        #expect(labels[.one] == "1")
        #expect(labels[.semicolon] == ";")
    }

    @Test func labelsForNonLatinLayout() throws {
        guard let ua = LayoutLabels.inputSource(id: "com.apple.keylayout.Ukrainian")
            ?? LayoutLabels.inputSource(id: "com.apple.keylayout.Ukrainian-PC") else { return }
        let labels = LayoutLabels.labels(for: ua, geometry: geometry)
        #expect(labels[.a] == "Ф")
    }

    @Test func specialKeysUseSymbols() throws {
        let us = try #require(LayoutLabels.inputSource(id: "com.apple.keylayout.US"))
        let labels = LayoutLabels.labels(for: us, geometry: geometry)
        #expect(labels[.return] == "⏎")
        #expect(labels[.command] == "⌘")
    }

    @Test func reenablesAfterTimeoutEvent() {
        #expect(EventTapLogic.decide(type: .tapDisabledByTimeout, event: nil) == .reenable)
        #expect(EventTapLogic.decide(type: .tapDisabledByUserInput, event: nil) == .reenable)
    }

    @Test func convertsKeyDown() throws {
        let e = try #require(CGEvent(keyboardEventSource: nil, virtualKey: KeyCode.q, keyDown: true))
        e.keyboardSetUnicodeString(stringLength: 1, unicodeString: Array("q".utf16))
        guard case .event(let k) = EventTapLogic.decide(type: .keyDown, event: e) else { Issue.record("no event"); return }
        #expect(k.kind == .down)
        #expect(k.code == .q)
        #expect(k.characters == "q")
    }

    @Test func convertsModifierPressAndRelease() throws {
        let e = try #require(CGEvent(keyboardEventSource: nil, virtualKey: KeyCode.command, keyDown: true))
        e.type = .flagsChanged
        e.flags = CGEventFlags(rawValue: CGEventFlags.maskCommand.rawValue | 0x08)
        guard case .event(let down) = EventTapLogic.decide(type: .flagsChanged, event: e) else { Issue.record("no event"); return }
        #expect(down.kind == .flagsChanged(isDown: true))
        #expect(down.modifiers.contains(.command))
        e.flags = []
        guard case .event(let up) = EventTapLogic.decide(type: .flagsChanged, event: e) else { Issue.record("no event"); return }
        #expect(up.kind == .flagsChanged(isDown: false))
    }

    @Test func otherEventsIgnored() {
        #expect(EventTapLogic.decide(type: .mouseMoved, event: nil) == .ignore)
    }
}
