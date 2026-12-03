import Carbon
import Foundation
import MacShell

/// Tracks the physical keyboard type and the active input source's keycap labels.
@MainActor
final class KeyboardLayoutProvider {
    private(set) var geometry: KeyboardGeometry
    private(set) var labels: [KeyCode: String] = [:]
    var onChange: (() -> Void)?
    private var observer: NSObjectProtocol?

    init() {
        geometry = .make(LayoutLabels.physicalLayout())
        reload()
        observer = DistributedNotificationCenter.default().addObserver(
            forName: NSNotification.Name(kTISNotifySelectedKeyboardInputSourceChanged as String),
            object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.reload()
                self?.onChange?()
            }
        }
    }

    func reload() {
        let physical = LayoutLabels.physicalLayout()
        if physical != geometry.layout { geometry = .make(physical) }
        if let source = LayoutLabels.current() {
            labels = LayoutLabels.labels(for: source, geometry: geometry)
        }
    }
}
