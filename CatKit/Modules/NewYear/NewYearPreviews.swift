import Foundation

public extension NewYearModule {
    var previews: [Preview] {
        func at(_ month: Int, _ day: Int, _ seconds: Double) -> [PreviewStep] {
            [.send(LocalTime(month: month, day: day, secondsIntoDay: seconds, southern: false), at: 0.1)]
        }
        // The first burst after 8 pm on New Year's Eve (every evening's sky is the same).
        let burst = FireworksSchedule.night(seed: 1231).first { $0.time > -14400 }?.time ?? -3600
        return [
            Preview(id: "garland", title: String(localized: "Garland and scarf"),
                    when: String(localized: "Around New Year, or as you set in “When”."),
                    steps: at(12, 28, 43200), length: 10, shows: [.prop(.garland)]),
            Preview(id: "fireworks", title: String(localized: "Fireworks"),
                    when: String(localized: "On the evening of December 31."),
                    steps: at(12, 31, 86400 + burst - 1.4), length: 6, shows: [.prop(.fireworks)]),
            Preview(id: "midnight", title: String(localized: "Midnight"),
                    when: String(localized: "The last seconds of the year: a countdown, then the finale."),
                    steps: at(12, 31, 86400 - 14), length: 25,
                    shows: [.prop(.countdown), .mode(.newYearsEve), .prop(.sparkler)]),
        ]
    }
}
