import CoreLocation
import Foundation

/// One location fix, asked of macOS only when the person presses "Use My Location". Rounded to 0.1°
/// (about 10 km) before anyone sees it; never sent anywhere.
@MainActor
final class LocationRequester: NSObject, CLLocationManagerDelegate {
    private let manager = CLLocationManager()
    private var completion: ((CLLocationCoordinate2D?) -> Void)?

    override init() {
        super.init()
        manager.delegate = self
        manager.desiredAccuracy = kCLLocationAccuracyKilometer
    }

    /// Calls back once: the rounded coordinate, or nil when denied or unavailable.
    func request(_ done: @escaping (CLLocationCoordinate2D?) -> Void) {
        completion = done
        switch manager.authorizationStatus {
        case .notDetermined: manager.requestWhenInUseAuthorization()
        case .denied, .restricted: finish(nil)
        default: manager.requestLocation()
        }
    }

    private func finish(_ c: CLLocationCoordinate2D?) {
        let done = completion
        completion = nil
        done?(c.map { CLLocationCoordinate2D(latitude: ($0.latitude * 10).rounded() / 10, longitude: ($0.longitude * 10).rounded() / 10) })
    }

    nonisolated func locationManagerDidChangeAuthorization(_ changed: CLLocationManager) {
        MainActor.assumeIsolated {
            guard completion != nil else { return }
            switch self.manager.authorizationStatus {
            case .notDetermined: break
            case .denied, .restricted: finish(nil)
            default: self.manager.requestLocation()
            }
        }
    }

    nonisolated func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        let c = locations.last?.coordinate
        MainActor.assumeIsolated { finish(c) }
    }

    nonisolated func locationManager(_ manager: CLLocationManager, didFailWithError error: Error) {
        MainActor.assumeIsolated { finish(nil) }
    }
}
