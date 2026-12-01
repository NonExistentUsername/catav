import QuartzCore

public extension PropID {
    static let countdown = PropID("countdown")
}

/// The last ten seconds of the year on the number row: 23:59:50 lights 0, then 9, 8 … 1 at
/// 23:59:59, one key per second in white-gold. Scenery: it plays whatever the cat is doing.
/// Its fill is the seconds from midnight (−10 … 0).
public struct Countdown: Prop {
    public static let color = RGBA(0xFFE7A3)
    public init() {}
    public var id: PropID { .countdown }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        guard let s = NewYearClock.secondsFromMidnight(facts, at: t), s >= -10, s < 0 else { return nil }
        return s
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { CountdownDrawing() }
}

/// Lights the second's digit, rising from a third lit to full over its first 0.15 s (never dark
/// legends on a dark key). No layers.
@MainActor
final class CountdownDrawing: PropDrawing {
    static let digits: [KeyCode] = [.zero, .nine, .eight, .seven, .six, .five, .four, .three, .two, .one]

    let parts: [PropPart] = []
    private(set) var lighting: KeyboardLighting?
    private var keycap = RGBA(0x3A3A3C)

    func retheme(_ theme: CatTheme) { keycap = theme.palette.kbKey }

    func apply(_ pose: PropPose) {
        let into = pose.fill + 10   // 0 … 10 s into the countdown
        guard pose.leaving == 0, into >= 0, into < 10 else { lighting = nil; return }
        let k = Int(into)
        let ramp = 0.35 + 0.65 * min(1, (into - Double(k)) / 0.15)
        lighting = KeyboardLighting(keys: [Self.digits[k]: RGBA.mix(keycap, Countdown.color, CGFloat(ramp))])
    }
}
