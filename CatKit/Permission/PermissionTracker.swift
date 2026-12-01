/// Input Monitoring state machine: notices grant, revoke and re-grant in every state.
public struct PermissionTracker: Sendable, Equatable {
    public enum State: Sendable, Equatable { case granted, denied, needsRelaunch }
    public enum Change: Sendable, Equatable { case granted, revoked, needsRelaunch }

    public private(set) var state: State

    public init(granted: Bool) {
        state = granted ? .granted : .denied
    }

    /// Feed the latest `CGPreflightListenEventAccess()` result. `startTap` is called when access
    /// turns on and must return whether a working event tap was created.
    public mutating func update(granted: Bool, startTap: () -> Bool) -> Change? {
        switch (granted, state) {
        case (true, .denied):
            state = startTap() ? .granted : .needsRelaunch
            return state == .granted ? .granted : .needsRelaunch
        case (false, .granted), (false, .needsRelaunch):
            state = .denied
            return .revoked
        default:
            return nil
        }
    }

    /// Access is granted but the tap can't be created (some macOS versions need a relaunch).
    public mutating func markNeedsRelaunch() { state = .needsRelaunch }
}
