import Foundation

public extension ReactionsModule {
    var previews: [BehaviorPreview] {
        let pangram = "the quick brown fox jumps over the lazy dog "
        let deletes = (0..<6).flatMap { PreviewStep.key(.delete, "\u{7f}", at: 0.5 + 0.22 * Double($0)) }
        return [
            BehaviorPreview(id: "zone", title: String(localized: "In the zone"),
                    when: String(localized: "When you type fast and steady, its ears go forward."),
                    steps: PreviewStep.type(String(repeating: pangram, count: 4), from: 0.5, every: 0.11),
                    length: 12, shows: [.inZone]),
            BehaviorPreview(id: "deleteSpree", title: String(localized: "Delete spree"),
                    when: String(localized: "After a run of deletes, its ears go flat."),
                    steps: deletes, length: 4, shows: [.gesture(.earsFlat)]),
            BehaviorPreview(id: "enterTap", title: String(localized: "Nod at Return"),
                    when: String(localized: "When you press Return."),
                    steps: PreviewStep.type("ok", from: 0.5, every: 0.18) + PreviewStep.key(.return, "\r", at: 1.0),
                    length: 3, shows: [.gesture(.enterTap)]),
            BehaviorPreview(id: "copyPaste", title: String(localized: "Copy and paste"),
                            when: String(localized: "When you press ⌘C, then ⌘V."),
                            setup: { $0.modules[ReactionsModule.copyPaste] = true },
                            steps: Self.chord(.c, at: 0.5) + Self.chord(.v, at: 3.5), length: 5,
                            shows: [.gesture(.pickUpChip), .prop(.copyChip), .gesture(.patChip)]),
            BehaviorPreview(id: "save", title: String(localized: "Save"), when: String(localized: "When you press ⌘S."),
                            setup: { $0.modules[ReactionsModule.save] = true },
                            steps: Self.chord(.s, at: 0.5), length: 2, shows: [.gesture(.saveStamp)]),
            BehaviorPreview(id: "heldKey", title: String(localized: "Held key"),
                            when: String(localized: "When you hold a key down."),
                            setup: { $0.modules[ReactionsModule.heldKey] = true },
                            steps: Self.hold(.delete, from: 0.5, to: 3.2), length: 4, shows: [.gesture(.leanOnKey)]),
            BehaviorPreview(id: "capsLock", title: String(localized: "Caps Lock"),
                            when: String(localized: "When you type with Caps Lock on."),
                            setup: { $0.modules[ReactionsModule.capsLock] = true },
                            steps: [.send(ModifiersReported(modifiers: [.capsLock]), at: 0.3)]
                                + Self.shout("hello", from: 1, every: 0.25)
                                + [.send(ModifiersReported(modifiers: []), at: 4.5)],
                            length: 5, shows: [.prop(.capsLockLight), .gesture(.capsShout)]),
        ]
    }

    /// ⌘ and a key: down, then up 0.08 s later.
    private static func chord(_ code: KeyCode, at t: TimeInterval) -> [PreviewStep] {
        [PreviewStep(at: t, .key(KeyEvent(kind: .down, code: code, characters: "", modifiers: [.command], time: t))),
         PreviewStep(at: t + 0.08, .key(KeyEvent(kind: .up, code: code, characters: "", modifiers: [.command], time: t + 0.08)))]
    }

    /// A key held from `from` (auto-repeating every 0.1 s after half a second) to `to`.
    private static func hold(_ code: KeyCode, from: TimeInterval, to: TimeInterval) -> [PreviewStep] {
        var out = [PreviewStep(at: from, .key(KeyEvent(kind: .down, code: code, characters: "", time: from)))]
        var t = from + 0.5
        while t < to {
            out.append(PreviewStep(at: t, .key(KeyEvent(kind: .down, code: code, isRepeat: true, characters: "", time: t))))
            t += 0.1
        }
        out.append(PreviewStep(at: to, .key(KeyEvent(kind: .up, code: code, characters: "", time: to))))
        return out
    }

    /// Letters typed with Caps Lock on (shown in capitals).
    private static func shout(_ text: String, from: TimeInterval, every: TimeInterval) -> [PreviewStep] {
        var out: [PreviewStep] = [], t = from
        for ch in text {
            guard let code = DemoKeys.code(for: ch) else { t += every; continue }
            let s = String(ch).uppercased()
            out.append(PreviewStep(at: t, .key(KeyEvent(kind: .down, code: code, characters: s, modifiers: [.capsLock], time: t))))
            out.append(PreviewStep(at: t + 0.07, .key(KeyEvent(kind: .up, code: code, characters: s, modifiers: [.capsLock], time: t + 0.07))))
            t += every
        }
        return out
    }
}
