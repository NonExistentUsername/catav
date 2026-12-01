import AppKit
import CoreGraphics
import Observation

/// Input Monitoring permission: check, request, watch for the user granting it.
@MainActor
@Observable
final class PermissionManager {
    enum State: Equatable { case granted, denied, needsRelaunch }

    private(set) var state: State
    /// Called when access turns on; returns whether the event tap could start.
    @ObservationIgnored var onGranted: (() -> Bool)?
    @ObservationIgnored private var timer: Timer?

    init() {
        state = CGPreflightListenEventAccess() ? .granted : .denied
    }

    /// Shows the system prompt (first time) or opens the right System Settings pane.
    func request() {
        if !CGRequestListenEventAccess() { openSettings() }
        startPolling()
    }

    func openSettings() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent") {
            NSWorkspace.shared.open(url)
        }
    }

    func startPolling() {
        timer?.invalidate()
        timer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.refresh() }
        }
    }

    func refresh() {
        let granted = CGPreflightListenEventAccess()
        switch (granted, state) {
        case (true, .denied):
            state = (onGranted?() ?? true) ? .granted : .needsRelaunch
            if state == .granted { timer?.invalidate(); timer = nil }
        case (false, .granted), (false, .needsRelaunch):
            state = .denied
        default:
            break
        }
    }

    /// Some macOS versions only deliver events to a tap created after access was granted.
    func relaunch() {
        let config = NSWorkspace.OpenConfiguration()
        config.createsNewApplicationInstance = true
        NSWorkspace.shared.openApplication(at: Bundle.main.bundleURL, configuration: config) { _, _ in
            DispatchQueue.main.async { NSApp.terminate(nil) }
        }
    }
}
