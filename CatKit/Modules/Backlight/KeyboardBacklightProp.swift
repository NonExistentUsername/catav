import CoreGraphics
import QuartzCore

public extension PropID {
    static let keyboardBacklight = PropID("keyboardBacklight")
}

/// The keyboard's backlight as a prop: its fill is the level to show (Sync: the Mac's; Custom: the
/// slider's). Nothing for Off, or Sync without a lit backlight (so in daylight it costs nothing).
public struct KeyboardBacklightProp: Prop {
    public init() {}
    public var id: PropID { .keyboardBacklight }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        let m = facts.config.modules
        switch m[KeyboardBacklightModule.mode] {
        case 1: return nil
        case 2: return m[KeyboardBacklightModule.brightness]
        default: return facts[KeyboardBacklight.self].reported.flatMap { $0 > 0.001 ? $0 : nil }
        }
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { KeyboardBacklightDrawing() }
}

/// No layers: it lights the keyboard, easing to a new level (half-life 0.3 s, so once-a-second
/// readings of the Mac's own fades read as a fade, not steps; settling exactly once within 0.002)
/// and fading with the prop's pop-in and leave.
@MainActor
final class KeyboardBacklightDrawing: PropDrawing {
    static let halfLife: Double = 0.3

    let parts: [PropPart] = []
    private(set) var lighting: KeyboardLighting?
    private var level: CGFloat?
    private var lastClock: TimeInterval?

    func apply(_ pose: PropPose) {
        let target = KeyboardBacklightModule.shown(pose.fill)
        let dt = max(0, pose.clock - (lastClock ?? pose.clock))
        lastClock = pose.clock
        let current = level ?? target
        let next = current + (target - current) * CGFloat(1 - pow(0.5, dt / Self.halfLife))
        level = abs(target - next) < 0.002 ? target : next
        let fade = min(1, max(0, pose.shown)) * (1 - pose.leaving)
        lighting = KeyboardLighting(backlight: (level ?? target) * fade)
    }
}
