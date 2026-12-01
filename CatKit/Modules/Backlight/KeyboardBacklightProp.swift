import CoreGraphics
import QuartzCore

public extension PropID {
    static let keyboardBacklight = PropID("keyboardBacklight")
}

/// The keyboard's backlight as a prop: its fill is the level to show (Sync: the Mac's; Custom: the
/// slider's). Nothing for Off, or Sync without a reported level.
public struct KeyboardBacklightProp: Prop {
    public init() {}
    public var id: PropID { .keyboardBacklight }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        let m = facts.config.modules
        switch m[KeyboardBacklightModule.mode] {
        case 1: return nil
        case 2: return m[KeyboardBacklightModule.brightness]
        default: return facts[KeyboardBacklight.self].reported
        }
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { KeyboardBacklightDrawing() }
}

/// No layers: it lights the keyboard, easing to a new level (half-life 0.12 s) and fading with the
/// prop's pop-in and leave.
@MainActor
final class KeyboardBacklightDrawing: PropDrawing {
    static let halfLife: Double = 0.12

    let parts: [PropPart] = []
    private(set) var lighting: KeyboardLighting?
    private var level: CGFloat?
    private var lastClock: TimeInterval?

    func apply(_ pose: PropPose) {
        let target = KeyboardBacklightModule.shown(pose.fill)
        let dt = max(0, pose.clock - (lastClock ?? pose.clock))
        lastClock = pose.clock
        let current = level ?? target
        level = current + (target - current) * CGFloat(1 - pow(0.5, dt / Self.halfLife))
        let fade = min(1, max(0, pose.shown)) * (1 - pose.leaving)
        lighting = KeyboardLighting(backlight: (level ?? target) * fade)
    }
}
