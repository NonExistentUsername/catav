import Foundation

public extension BatteryModule {
    var previews: [BehaviorPreview] {
        [
            BehaviorPreview(id: "low", title: String(localized: "Low battery"), when: String(localized: "Below 20 %."),
                            steps: [.send(BatteryChanged(level: 0.15, charging: false), at: 0.3)], length: 5,
                            shows: [.mode(.batteryLow)]),
            BehaviorPreview(id: "flat", title: String(localized: "Nearly empty"),
                            when: String(localized: "Below 10 %, while you’re away."),
                            steps: [.send(BatteryChanged(level: 0.07, charging: false), at: 0.3)], length: 5,
                            shows: [.mode(.batteryFlat)]),
            BehaviorPreview(id: "pluggedIn", title: String(localized: "Plugged in"),
                            when: String(localized: "When you plug in the charger."),
                            steps: [.send(BatteryChanged(level: 0.15, charging: false), at: 0.3),
                                    .send(BatteryChanged(level: 0.15, charging: true), at: 2)],
                            length: 5, shows: [.gesture(.perkUp), .prop(.chargingBolt)]),
        ]
    }
}
