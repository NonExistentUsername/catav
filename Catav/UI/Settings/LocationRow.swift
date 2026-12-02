import CatKit
import SwiftUI

/// A place the person may set for a feature: shown as "Estimated from your time zone (City)" or the
/// rounded coordinates, with "Use My Location" (asks macOS once) and "Clear".
struct LocationRow: View {
    let spec: SettingSpec
    let latitude: SettingKey<Double>
    let longitude: SettingKey<Double>
    @Bindable var settings: AppSettings
    @State private var asking = false
    @State private var requester: LocationRequester?

    private var located: Bool { if case .bool(true) = settings.modules[spec: spec] { true } else { false } }

    var body: some View {
        LabeledContent {
            HStack(spacing: 10) {
                if asking {
                    ProgressView().controlSize(.small)
                } else {
                    Button("Use My Location") { ask() }
                }
                if located { Button("Clear") { settings.modules[spec: spec] = .bool(false) } }
            }
        } label: {
            Text(spec.title)
            Text(place)
        }
    }

    private var place: String {
        guard located else {
            let city = TimeZone.current.identifier.split(separator: "/").last.map { $0.replacingOccurrences(of: "_", with: " ") }
            return city.map { String(localized: "Estimated from your time zone (\($0))") } ?? String(localized: "Estimated from your time zone")
        }
        let lat = settings.modules[latitude], lon = settings.modules[longitude]
        return String(format: "%.1f°%@, %.1f°%@", abs(lat), lat >= 0 ? "N" : "S", abs(lon), lon >= 0 ? "E" : "W")
    }

    private func ask() {
        let r = LocationRequester()
        requester = r
        asking = true
        r.request { c in
            asking = false
            requester = nil
            guard let c else { return }
            settings.modules[latitude] = c.latitude
            settings.modules[longitude] = c.longitude
            settings.modules[spec: spec] = .bool(true)
        }
    }
}
