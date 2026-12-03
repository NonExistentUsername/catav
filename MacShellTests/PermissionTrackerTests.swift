import Testing
import MacShell

@Suite struct PermissionTrackerTests {
    // I4: revocation and re-grant are noticed in every state.
    @Test func revokeThenRegrant() {
        var p = PermissionTracker(granted: true)
        var starts = 0
        #expect(p.update(granted: false, startTap: { starts += 1; return true }) == .revoked)
        #expect(p.state == .denied)
        #expect(p.update(granted: true, startTap: { starts += 1; return true }) == .granted)
        #expect(p.state == .granted)
        #expect(starts == 1)
        #expect(p.update(granted: true, startTap: { starts += 1; return true }) == nil)
    }
    @Test func grantWhoseTapFailsNeedsRelaunch() {
        var p = PermissionTracker(granted: false)
        #expect(p.update(granted: true, startTap: { false }) == .needsRelaunch)
        #expect(p.state == .needsRelaunch)
        #expect(p.update(granted: false, startTap: { true }) == .revoked)
    }
}
