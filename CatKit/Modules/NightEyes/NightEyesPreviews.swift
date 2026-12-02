import Foundation

public extension NightEyesModule {
    /// Midsummer in Amsterdam: at sunset (half dark), and at midnight. The person's location, if set,
    /// is left out here so the scenes always show night.
    var previews: [BehaviorPreview] {
        func at(_ seconds: Double) -> [PreviewStep] {
            [.send(LocalTime(month: 6, day: 21, secondsIntoDay: seconds, southern: false, utcOffset: 7200,
                             zoneLatitude: 52.37, zoneLongitude: 4.90, daylightSaving: true), at: 0.1)]
        }
        let sunset: Double = {
            if case let .normal(_, s) = Sun.day(month: 6, day: 21, utcOffset: 7200, latitude: 52.37, longitude: 4.90) { return s }
            return 22 * 3600
        }()
        let here: @Sendable (inout BrainConfig) -> Void = { c in
            c.modules[NightEyesModule.when] = 0
            c.modules[NightEyesModule.located] = false
        }
        return [
            BehaviorPreview(id: "nightfall", title: String(localized: "Nightfall"), when: String(localized: "Around sunset, where you are."),
                            setup: here, steps: at(sunset), length: 8, shows: [.prop(.nightLight, fill: 0.4...0.6)]),
            BehaviorPreview(id: "night", title: String(localized: "Night"), when: String(localized: "After dark."),
                            setup: here, steps: at(3600), length: 6, shows: [.prop(.nightLight, fill: 0.99...1)]),
        ]
    }
}
