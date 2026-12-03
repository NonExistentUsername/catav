import AppKit
import CoreGraphics
import MacShell
import Observation

/// Input Monitoring permission: check, request, and keep watching — grant, revoke and re-grant
/// are all noticed while the app runs.
@MainActor
@Observable
final class PermissionManager {
    typealias State = PermissionTracker.State

    private(set) var tracker: PermissionTracker
    var state: State { tracker.state }

    /// Called when access turns on; returns whether the event tap could start.
    @ObservationIgnored var onGranted: (() -> Bool)?
    /// Called when access is revoked while running.
    @ObservationIgnored var onRevoked: (() -> Void)?
    @ObservationIgnored private var timer: Timer?
    @ObservationIgnored private let preflight: () -> Bool

    init(preflight: @escaping () -> Bool = { CGPreflightListenEventAccess() }) {
        self.preflight = preflight
        tracker = PermissionTracker(granted: preflight())
    }

    /// Shows the system prompt (first time) or opens the right System Settings pane.
    func request() {
        if !CGRequestListenEventAccess() { openSettings() }
        startPolling(interval: 1)
    }

    func openSettings() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent") {
            NSWorkspace.shared.open(url)
        }
    }

    /// Polls cheaply in every state (1 s while waiting for a grant, 3 s otherwise).
    func startPolling(interval: TimeInterval = 3) {
        timer?.invalidate()
        timer = Timer.scheduledTimer(withTimeInterval: interval, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.refresh() }
        }
    }

    func markNeedsRelaunch() { tracker.markNeedsRelaunch() }

    func refresh() {
        let change = tracker.update(granted: preflight(), startTap: { onGranted?() ?? true })
        switch change {
        case .granted, .needsRelaunch: startPolling(interval: 3)
        case .revoked: onRevoked?(); startPolling(interval: 1)
        case nil: break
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
