import Foundation

// Mirrors of the stimulus structs the Mac app sends (CatKit/Behavior/Senses/Stimulus.swift,
// LocalTime.swift and the modules' facts), by the same names and fields. Each crosses the C ABI
// as the contract's JSON, `{"type":"<name>", …its fields in camelCase}` (`BridgeJSON.stimulus`).
// Keys, the pointer, bedtime and pausing have calls of their own; the brain sends itself the rest.

/// Something the cat senses, sent with `CatView.receive(_:)`. A small value type that never
/// carries typed text: numbers, flags and names only. Its fields encode as the contract's
/// (`Encodable`); `type` is the contract's name for it.
public protocol Stimulus: Sendable, Encodable {
    static var type: String { get }
}

/// The system's idle times: seconds since any input and since the last keyboard event.
public struct ActivityReport: Stimulus, Equatable {
    public static let type = "activityReport"
    public var sinceAnyInput: TimeInterval
    public var sinceKeyboard: TimeInterval
    public init(sinceAnyInput: TimeInterval, sinceKeyboard: TimeInterval) {
        self.sinceAnyInput = sinceAnyInput
        self.sinceKeyboard = sinceKeyboard
    }
}

/// The Mac's local date and time, as numbers only (for seasonal touches). Sent by the app with its
/// regular activity poll.
public struct LocalTime: Stimulus, Equatable {
    public static let type = "localTime"
    public var month: Int
    public var day: Int
    public var secondsIntoDay: Double
    /// The Mac's region is south of the equator (winter in June–August).
    public var southern: Bool
    /// Seconds east of UTC now (daylight saving included).
    public var utcOffset: Double
    /// The time zone's own city, from macOS's time-zone table; nil if it isn't there.
    public var zoneLatitude: Double?
    public var zoneLongitude: Double?
    /// Daylight saving is in effect (so the standard offset is an hour less).
    public var daylightSaving: Bool

    public init(month: Int, day: Int, secondsIntoDay: Double, southern: Bool, utcOffset: Double = 0,
                zoneLatitude: Double? = nil, zoneLongitude: Double? = nil, daylightSaving: Bool = false) {
        self.month = month
        self.day = day
        self.secondsIntoDay = secondsIntoDay
        self.southern = southern
        self.utcOffset = utcOffset
        self.zoneLatitude = zoneLatitude
        self.zoneLongitude = zoneLongitude
        self.daylightSaving = daylightSaving
    }

    private enum CodingKeys: String, CodingKey {
        case month, day, secondsIntoDay, southern, utcOffset, zoneLatitude, zoneLongitude, daylightSaving
    }

    /// Every field, a missing city as `null`.
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(month, forKey: .month)
        try c.encode(day, forKey: .day)
        try c.encode(secondsIntoDay, forKey: .secondsIntoDay)
        try c.encode(southern, forKey: .southern)
        try c.encode(utcOffset, forKey: .utcOffset)
        try c.encode(zoneLatitude, forKey: .zoneLatitude)
        try c.encode(zoneLongitude, forKey: .zoneLongitude)
        try c.encode(daylightSaving, forKey: .daylightSaving)
    }
}

/// Secure Input (a password field) turned on or off. Sent only on a change; the brain starts with it off.
public struct SecureInputChanged: Stimulus, Equatable {
    public static let type = "secureInputChanged"
    public var on: Bool
    public init(on: Bool) { self.on = on }
}

/// The modifiers the system says are down; held modifiers not in the set are released (lost key-ups).
public struct ModifiersReported: Stimulus, Equatable {
    public static let type = "modifiersReported"
    public var modifiers: ModifierSet
    public init(modifiers: ModifierSet) { self.modifiers = modifiers }
}

/// The Mac woke from sleep after `duration` seconds (wall clock). The brain's clock stops while the
/// Mac sleeps, so the app says how long it was.
public struct MacSlept: Stimulus, Equatable {
    public static let type = "macSlept"
    public var duration: TimeInterval
    public init(duration: TimeInterval) { self.duration = duration }
}

/// "Nap Now": sleep until a key press or a stroke.
public struct NapRequested: Stimulus, Equatable {
    public static let type = "napRequested"
    public init() {}
}

/// The person picked the cat up.
public struct DragBegan: Stimulus, Equatable {
    public static let type = "dragBegan"
    public init() {}
}

/// The person put the cat down.
public struct DragEnded: Stimulus, Equatable {
    public static let type = "dragEnded"
    public init() {}
}

/// The Mac's sound started or stopped going to headphones. Only yes or no: never which device.
public struct HeadphonesChanged: Stimulus, Equatable {
    public static let type = "headphonesChanged"
    public var on: Bool
    public init(on: Bool) { self.on = on }
}

/// The Mac's keyboard backlight level (0 … 1; 0 while it's dimmed for inactivity or switched off),
/// or nil when this Mac doesn't report one. Sent by the app on change, only while it's wanted.
public struct KeyboardBacklightChanged: Stimulus, Equatable {
    public static let type = "keyboardBacklightChanged"
    public var level: Double?
    public init(level: Double?) { self.level = level }

    private enum CodingKeys: String, CodingKey { case level }

    /// No level is `null`.
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(level, forKey: .level)
    }
}

/// A video started or stopped playing on the person's screen. Only yes or no: never which app or
/// what is on screen.
public struct VideoPlayingChanged: Stimulus, Equatable {
    public static let type = "videoPlayingChanged"
    public var on: Bool
    public init(on: Bool) { self.on = on }
}

/// The Mac's battery level (0 … 1; nil: no battery) and whether it's on the charger. Sent by the app
/// on a change, only while the feature is on.
public struct BatteryChanged: Stimulus, Equatable {
    public static let type = "batteryChanged"
    public var level: Double?
    public var charging: Bool
    public init(level: Double?, charging: Bool) { self.level = level; self.charging = charging }

    private enum CodingKeys: String, CodingKey { case level, charging }

    /// No battery is `null`.
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(level, forKey: .level)
        try c.encode(charging, forKey: .charging)
    }
}

/// Which kinds of apps are playing sound, as the app's sensor sees them: booleans only (no app names,
/// no audio ever reaches the cat).
public struct AudioActivity: Equatable, Sendable {
    public var musicApp: Bool
    public var browser: Bool
    public var microphone: Bool
    public init(musicApp: Bool, browser: Bool, microphone: Bool) {
        self.musicApp = musicApp
        self.browser = browser
        self.microphone = microphone
    }
    public static let none = AudioActivity(musicApp: false, browser: false, microphone: false)
}

/// What's playing changed. Sent by the app on a change, only while the feature is on and the cat is
/// on screen.
public struct AudioActivityChanged: Stimulus, Equatable {
    public static let type = "audioActivityChanged"
    public var activity: AudioActivity
    public init(activity: AudioActivity) { self.activity = activity }

    private enum CodingKeys: String, CodingKey { case musicApp, browser, microphone }

    /// The activity's fields, flat.
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(activity.musicApp, forKey: .musicApp)
        try c.encode(activity.browser, forKey: .browser)
        try c.encode(activity.microphone, forKey: .microphone)
    }
}

/// An activity of the core's catalog, by its name (CatKit's `Activity`, as the app names one).
public struct Activity: Equatable, Sendable {
    public let name: String
    public init(name: String) { self.name = name }

    public static let wave = Activity(name: "wave")
    public static let slowBlink = Activity(name: "slowBlink")
}

/// Play `activity` now (menu, settings preview).
public struct ActivityRequested: Stimulus, Equatable {
    public static let type = "activityRequested"
    public var activity: Activity
    public init(activity: Activity) { self.activity = activity }

    private enum CodingKeys: String, CodingKey { case name }

    /// The activity by name.
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(activity.name, forKey: .name)
    }
}
