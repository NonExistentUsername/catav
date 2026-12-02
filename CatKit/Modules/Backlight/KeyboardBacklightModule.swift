import CoreGraphics
import Foundation

public extension ModuleID {
    static let keyboardBacklight = ModuleID("keyboardBacklight")
}

/// The cat's keyboard backlit like a MacBook's: in sync with this Mac's keyboard backlight, off,
/// or at a brightness of the person's choosing.
public struct KeyboardBacklightModule: BehaviorModule {
    public var id: ModuleID { .keyboardBacklight }
    public var title: String { String(localized: "Keyboard backlight") }
    public var summary: String { String(localized: "The cat's keyboard glows like yours.") }

    public init() {}

    /// 0 Sync with this Mac, 1 Off, 2 Custom.
    public static let mode = SettingKey<Double>(.keyboardBacklight, "mode", default: 0)
    /// The Custom brightness, 0.1 … 1.
    public static let brightness = SettingKey<Double>(.keyboardBacklight, "brightness", default: 0.6)

    public var settings: [SettingSpec] {
        [
            SettingSpec(Self.mode, title: String(localized: "Backlight"),
                        footnote: String(localized: "Sync needs a Mac with a backlit keyboard. The glow shows on the Space Gray and Midnight keyboards; on Silver, as on a real silver keyboard, it hardly shows."), kind: .choice([
                (String(localized: "Sync with this Mac"), 0), (String(localized: "Off"), 1), (String(localized: "Custom"), 2),
            ])),
            SettingSpec(Self.brightness, title: String(localized: "Brightness"), kind: .slider(0.1...1),
                        shownWhen: Self.mode, equals: 2),
        ]
    }

    /// Whether the app should read the Mac's backlight: the feature is on and set to Sync.
    public static func wantsReadings(_ settings: ModuleSettings) -> Bool {
        settings.isOn(.keyboardBacklight, default: true) && settings[mode] == 0
    }

    /// Whether a new reading is worth sending: appearing, disappearing, or a change of more than 1 %.
    public static func shouldReport(old: Double??, new: Double?) -> Bool {
        guard case .some(let last) = old else { return true }
        switch (last, new) {
        case (nil, nil): return false
        case let (a?, b?): return abs(a - b) > 0.01
        default: return true
        }
    }

    /// How a backlight level shows on the little keyboard: a gentle curve, so the Mac's lowest
    /// levels still read.
    public static func shown(_ level: Double) -> CGFloat { CGFloat(pow(min(max(level, 0), 1), 0.6)) }

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: KeyboardBacklightProjection())
        catalog.add(prop: KeyboardBacklightProp())
    }
}
