import AVFoundation
import CoreGraphics
import Foundation
import Testing
@testable import CatKit

// Regression tests for the final whole-branch review findings.

@Suite struct ReviewFixBrainTests {
    func brain(_ c: BrainConfig = BrainConfig()) -> CatBrain { CatBrain(geometry: .make(.ansi), config: c, seed: 1, start: 0) }

    // C2 backstop: a brain that isn't ticking must not grow without bound.
    @Test func pendingCommandsAreCapped() {
        let b = brain()
        for i in 0..<20_000 { b.receive(KeyInput(kind: .down, code: .a, typesText: true), at: Double(i) * 0.001) }
        #expect(b.tick(at: 30).pawCommands.count <= KeyMirror.maxPendingCommands)
    }

    @Test func pendingGesturesAreCapped() {
        let b = brain()
        for i in 0..<20_000 { b.receive(KeyInput(kind: .down, code: .return), at: Double(i) * 0.001) }
        #expect(b.tick(at: 30).gestures.count == CatBrain.maxPendingGestures)
    }

    // I2: a modifier whose key-up was lost is released by the next event's real modifier state.
    @Test func lostModifierKeyUpIsReconciledOnNextKey() {
        let b = brain()
        b.receive(KeyInput(kind: .flagsChanged(isDown: true), code: .command, modifiers: [.command]), at: 1)
        _ = b.tick(at: 1.01)
        b.receive(KeyInput(kind: .down, code: .a, typesText: true), at: 5)
        let out = b.tick(at: 5.01)
        #expect(out.pawCommands.contains(.release(.left, code: .command)))
        #expect(out.pawCommands.contains { if case .press(.left, _, _, _, .a) = $0 { return true }; return false })
    }

    @Test func reconcileModifiersReleasesStaleHolds() {
        let b = brain()
        b.receive(KeyInput(kind: .flagsChanged(isDown: true), code: .rightShift, modifiers: [.shift]), at: 1)
        _ = b.tick(at: 1.01)
        b.receive(ModifiersReported(modifiers: []), at: 1.01)
        #expect(b.tick(at: 1.5).pawCommands.contains(.release(.right, code: .rightShift)))
    }

    @Test func holdsReleasedWhenFallingAsleep() {
        let b = brain()
        b.receive(KeyInput(kind: .flagsChanged(isDown: true), code: .command, modifiers: [.command]), at: 1)
        var released = false
        var t = 1.01
        while t < 400 {
            if b.tick(at: t).pawCommands.contains(.release(.left, code: .command)) { released = true }
            t += 0.5
        }
        #expect(b.mode == .asleep)
        #expect(released)
    }

    // I3: Nap Now must survive the click that triggered it and ordinary mouse movement.
    @Test func napNowSurvivesTriggeringClickAndMouseMoves() {
        let b = brain()
        _ = b.tick(at: 10)
        b.receive(NapRequested(), at: 10.02)
        #expect(b.tick(at: 10.033).mode == .asleep)
        b.receive(ActivityReport(sinceAnyInput: 0.49, sinceKeyboard: 900), at: 10.5)
        #expect(b.tick(at: 10.6).mode == .asleep)
        b.receive(PointerMoved(point: CGPoint(x: 10, y: 10), overCat: false), at: 20)
        b.receive(PointerMoved(point: CGPoint(x: 60, y: 30), overCat: false), at: 20.1)
        b.receive(ActivityReport(sinceAnyInput: 0, sinceKeyboard: 900), at: 20.2)
        #expect(b.tick(at: 20.3).mode == .asleep)
    }

    @Test func napEndsOnKey() {
        let b = brain()
        _ = b.tick(at: 10)
        b.receive(NapRequested(), at: 10)
        _ = b.tick(at: 11)
        b.receive(KeyInput(kind: .down, code: .a, typesText: true), at: 30)
        let out = b.tick(at: 30.05)
        #expect(out.mode == .typing)
        #expect(out.gestures.contains(.startle))
    }
}

@Suite struct ReviewFixAnimatorTests {
    // I1: a held key with auto-repeat stays lit until it is released.
    @Test func heldKeyWithRepeatsStaysLit() {
        let g = KeyboardGeometry.make(.ansi)
        var a = CatAnimator(layout: .standard, geometry: g)
        let cap = g.cap(for: .k)!
        let target = CGPoint(x: cap.rect.midX, y: cap.rect.minY + 0.12)
        func out(_ cmds: [PawCommand]) -> BrainOutput {
            BrainOutput(mode: .typing, startedActivity: nil, gestures: [], pawCommands: cmds, gaze: .none, inZone: false, purring: false)
        }
        let dt = 1.0 / 60
        var t = 0.0
        _ = a.step(out([.press(.right, target: target, hold: false, isReturn: false, code: .k)]), dt: dt, now: t)
        var nextRepeat = 0.5
        var litAt: [Double: Bool] = [:]
        while t < 1.2 {
            t += dt
            var cmds: [PawCommand] = []
            if t >= nextRepeat { cmds.append(.press(.right, target: target, hold: false, isReturn: false, code: .k)); nextRepeat += 0.033 }
            _ = a.step(out(cmds), dt: dt, now: t)
            for probe in [0.3, 0.6, 0.9, 1.15] where abs(t - probe) < dt / 2 + 1e-9 { litAt[probe] = a.pressedKeys.contains(.k) }
        }
        #expect(litAt[0.3] == true)
        #expect(litAt[0.6] == true)
        #expect(litAt[0.9] == true)
        #expect(litAt[1.15] == true)
    }
}

@MainActor
@Suite struct ReviewFixViewTests {
    // C2: keys typed while the cat is hidden/paused are never queued or shown later.
    @Test func pausedViewDoesNotQueueOrPopKeys() {
        let v = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), clock: .manual)
        v.frame = CGRect(x: 0, y: 0, width: 200, height: 172)
        v.advance(by: 0.3, fps: 60)
        v.isPaused = true
        for ch in "correcthorsebatterystaple" {
            guard let code = DemoKeys.code(for: ch) else { continue }
            v.handle(KeyEvent(kind: .down, code: code, characters: String(ch), time: 0))
            v.handle(KeyEvent(kind: .up, code: code, characters: String(ch), time: 0))
        }
        v.isPaused = false
        var maxPopups = 0, maxDown = 0
        for _ in 0..<12 {
            v.advance(by: 1.0 / 60, fps: 60)
            maxPopups = max(maxPopups, v.renderer.activePopupCount)
            maxDown = max(maxDown, v.renderer.downKeys.count)
        }
        #expect(maxPopups == 0)
        #expect(maxDown == 0)
    }

    @Test func mirroringPausedKeepsNoPopupText() {
        var c = BrainConfig(); c.mirroringPaused = true
        let v = CatView(geometry: .make(.ansi), theme: .ink, config: c, clock: .manual)
        v.frame = CGRect(x: 0, y: 0, width: 200, height: 172)
        v.handle(KeyEvent(kind: .down, code: .c, characters: "c", time: 0))
        v.advance(by: 0.5, fps: 60)
        var c2 = c; c2.mirroringPaused = false
        v.config = c2
        v.handle(KeyEvent(kind: .down, code: .c, characters: "c", modifiers: [.command], time: 0))
        var maxPopups = 0
        for _ in 0..<12 { v.advance(by: 1.0 / 60, fps: 60); maxPopups = max(maxPopups, v.renderer.activePopupCount) }
        #expect(maxPopups == 0) // ⌘C shows no stale "c"
    }
}

@Suite struct ReviewFixPermissionTests {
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

@Suite struct ReviewFixPlacementTests {
    // I5: no displays attached must not crash and must not move the window.
    @Test func noDisplaysGivesNoFrame() {
        #expect(Placement.targetFrame(anchor: nil, size: CGSize(width: 180, height: 155), visibleFrames: [:], mainID: nil, preferredID: nil) == nil)
    }

    @Test func defaultUsesPreferredThenMainDisplay() throws {
        let frames: [UInt32: CGRect] = [1: CGRect(x: 0, y: 0, width: 1000, height: 800), 2: CGRect(x: 1000, y: 0, width: 1000, height: 800)]
        let f = try #require(Placement.targetFrame(anchor: nil, size: CGSize(width: 180, height: 155), visibleFrames: frames, mainID: 1, preferredID: 2))
        #expect(f.minX >= 1000)
        let g = try #require(Placement.targetFrame(anchor: nil, size: CGSize(width: 180, height: 155), visibleFrames: frames, mainID: 1, preferredID: 9))
        #expect(g.maxX <= 1000)
    }
}

@Suite struct ReviewFixPurrTests {
    // C1: the purr render block must run on the real-time audio thread without trapping.
    @MainActor
    @Test func purrRendersOnBackgroundThread() async throws {
        let engine = AVAudioEngine()
        let format = AVAudioFormat(standardFormatWithSampleRate: 44_100, channels: 1)!
        try engine.enableManualRenderingMode(.offline, format: format, maximumFrameCount: 512)
        let purr = PurrGenerator()
        purr.volume = 1
        purr.setPlaying(true)
        let node = PurrGenerator.makeNode(generator: purr, sampleRate: 44_100)
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: format)
        try engine.start()
        nonisolated(unsafe) let e = engine
        let peak: Float = await withCheckedContinuation { cont in
            Thread.detachNewThread {
                let buffer = AVAudioPCMBuffer(pcmFormat: e.manualRenderingFormat, frameCapacity: 512)!
                var peak: Float = 0
                for _ in 0..<120 {
                    _ = try? e.renderOffline(512, to: buffer)
                    let p = buffer.floatChannelData![0]
                    for i in 0..<Int(buffer.frameLength) { peak = max(peak, abs(p[i])) }
                }
                cont.resume(returning: peak)
            }
        }
        #expect(peak > 0.001)
    }
}
