import CoreGraphics
import Testing
@testable import CatKit

@Suite struct PawPlannerTests {
    func planner() -> PawPlanner { PawPlanner(geometry: .make(.ansi)) }

    @Test func leftHalfKeyUsesLeftPaw() {
        var p = planner()
        do { let r = p.keyDown(.q); #expect(r?.paw == .left) }
    }

    @Test func rightHalfKeyUsesRightPaw() {
        var p = planner()
        do { let r = p.keyDown(.p); #expect(r?.paw == .right) }
    }

    @Test func targetIsNearTopCenterOfKey() throws {
        var p = planner()
        let cap = try #require(KeyboardGeometry.make(.ansi).cap(for: .q))
        let qa = p.keyDown(.q)
        let a = try #require(qa)
        #expect(abs(a.target.x - cap.rect.midX) < 0.001)
        #expect(abs(a.target.y - (cap.rect.minY + 0.25)) < 0.001)
    }

    @Test func shortcutUsesBothPaws() {
        var p = planner()
        let cmd = p.keyDown(.command)
        #expect(cmd?.paw == .left)
        #expect(cmd?.hold == true)
        let c = p.keyDown(.c)
        #expect(c?.paw == .right)
        #expect(c?.hold == false)
    }

    @Test func modifierReleaseFreesPaw() {
        var p = planner()
        _ = p.keyDown(.command)
        do { let r = p.keyUp(.command); #expect(r == .left) }
        #expect(p.held.isEmpty)
        do { let r = p.keyDown(.c); #expect(r?.paw == .left) }
    }

    @Test func rightModifierUsesRightPaw() {
        var p = planner()
        do { let r = p.keyDown(.rightShift); #expect(r?.paw == .right) }
        let pa = p.keyDown(.p)
        #expect(pa?.paw == .left) // right paw is holding shift
    }

    @Test func spaceAlternatesPaws() {
        var p = planner()
        _ = p.keyDown(.a) // left
        do { let r = p.keyDown(.space); #expect(r?.paw == .right) }
        _ = p.keyDown(.l) // right
        do { let r = p.keyDown(.space); #expect(r?.paw == .left) }
    }

    @Test func returnIsMarked() {
        var p = planner()
        do { let r = p.keyDown(.return); #expect(r?.isReturn == true) }
        do { let r = p.keyDown(.keypadEnter); #expect(r?.isReturn == true) }
        do { let r = p.keyDown(.a); #expect(r?.isReturn == false) }
    }

    @Test func unknownKeyIsIgnored() {
        var p = planner()
        do { let r = p.keyDown(0x47); #expect(r == nil) }
        do { let r = p.keyUp(0x47); #expect(r == nil) }
    }

    @Test func fKeysTargetTheStrip() throws {
        var p = planner()
        let fa = p.keyDown(.f1)
        let a = try #require(fa)
        #expect(a.target.y < KeyboardGeometry.rowOrigin)
        #expect(a.paw == .left)
    }

    @Test func fastBurstRetargetsWithoutQueue() {
        var p = planner()
        let keys: [KeyCode] = [.h, .e, .l, .l, .o, .space, .w, .o, .r, .l, .d]
        for i in 0..<30 {
            do { let r = p.keyDown(keys[i % keys.count]); #expect(r != nil) }
        }
        #expect(p.held.isEmpty)
    }

    @Test func capsLockIsATapNotAHold() {
        var p = planner()
        do { let r = p.keyDown(.capsLock); #expect(r?.hold == false) }
        #expect(p.held.isEmpty)
    }
}
