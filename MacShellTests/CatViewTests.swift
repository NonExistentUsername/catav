import AppKit
import CCatav
import Foundation
import QuartzCore
import Testing
@testable import MacShell

@MainActor
@Suite struct CatViewTests {
    /// A Large cat (240 pt), out of any window, with a fixed seed.
    func makeView(seed: UInt64 = 7) -> CatView {
        let view = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), seed: seed)
        view.frame = CGRect(x: 0, y: 0, width: 240, height: 206)
        view.layout()
        return view
    }

    /// Whether a text layer under the view holds `s`.
    func showing(_ view: CatView, _ s: String) -> Bool {
        tree(view.layer!).contains { (($0 as? CATextLayer)?.string as? String)?.contains(s) ?? false }
    }

    // MARK: - Drawing

    /// A window-less view stepped by hand: its first tick creates the cat's layer tree under the
    /// canvas, at the backing scale (2 without a window) × k.
    @Test func stepsDrawTheCat() throws {
        let view = makeView()
        #expect(view.layerCount == 0)
        view.tick(at: 0)
        #expect(view.layerCount > 0)
        let layers = tree(try #require(view.layer))
        #expect(layers.contains { $0 is CAShapeLayer })
        #expect(layers.contains { $0 is CATextLayer })
        // Every layer the executor holds is in the view's tree (the view's own layer and the canvas
        // aren't the executor's).
        #expect(layers.count == view.layerCount + 2)
        let k: CGFloat = 240 / 200
        #expect(layers.dropFirst().allSatisfy { $0.contentsScale == 2 * k })

        // Later ticks keep the tree (nothing is created twice).
        for i in 1...30 { view.tick(at: Double(i) / 30) }
        #expect(view.layerCount == tree(view.layer!).count - 2)
    }

    /// A live view (the desktop cat, Settings' and onboarding's) draws its first frame when it's
    /// made, and again when it's laid out at its size until its display link's first frame: shown
    /// before that frame, or in a window that isn't on screen (UI snapshots), it shows the cat as
    /// it is at its size (key labels fade on small cats), never an empty canvas. CatKit's renderer
    /// held the cat's layers from the start.
    @Test func aLiveViewIsDrawnWhenMadeAndAtItsSize() throws {
        let view = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig())
        #expect(view.layerCount > 0)
        #expect(view.layerCount == tree(try #require(view.layer)).count - 2)
        let atMade = keyLabels(view)

        let small = CGRect(x: 0, y: 0, width: 140, height: 120)
        view.frame = small
        view.layout()
        let reference = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), seed: 7)
        reference.frame = small
        reference.layout()
        reference.tick(at: 0)
        #expect(keyLabels(reference) != atMade, "the labels differ at 140 pt")
        #expect(keyLabels(view) == keyLabels(reference))
    }

    /// A stream the executor refuses leaves the tree empty and resyncs: the next tick creates the
    /// whole tree again (a NaN in a display list would make the decoder refuse).
    @Test func aRefusedStreamResyncs() throws {
        let view = makeView()
        view.tick(at: 0)
        let n = view.layerCount
        #expect(n > 0)
        // A stream of an unknown format version.
        [UInt8]([2, 0, 0, 0, 0, 0]).withUnsafeBytes { view.apply($0) }
        #expect(view.layerCount == 0)
        #expect(view.canvasLayer.sublayers?.isEmpty ?? true)
        view.tick(at: 1.0 / 30)
        #expect(view.layerCount == n)
        #expect(view.layerCount == tree(view.layer!).count - 2)
    }

    /// The Zzz run in Core Animation from the frame's clock: a Z starts as its frame is applied,
    /// and one made again after a resync goes on from where its animation is (the frame info's
    /// `now` places the Z's start on the media clock).
    @Test func zzzRunOnTheFramesClock() throws {
        let view = makeView()
        view.tick(at: 0)
        view.receive(NapRequested())
        func animated() -> [CALayer] {
            tree(view.layer!).filter { $0.animation(forKey: LayerExecutor.animationKey) != nil }
        }
        var t = 0.0
        while animated().isEmpty, t < 10 {
            t += 0.1
            let start = CACurrentMediaTime()
            view.tick(at: t)
            if let z = animated().first?.animation(forKey: LayerExecutor.animationKey) {
                #expect(z.beginTime >= start && z.beginTime <= CACurrentMediaTime())
            }
        }
        #expect(animated().count == 1, "no Z within 10 s of a nap")

        // Refused, then made again 0.3 s into the Z's life: it started 0.3 s ago.
        [UInt8]([2, 0, 0, 0, 0, 0]).withUnsafeBytes { view.apply($0) }
        #expect(animated().isEmpty)
        let before = CACurrentMediaTime()
        view.tick(at: t + 0.3)
        let after = CACurrentMediaTime()
        let z = try #require(animated().first?.animation(forKey: LayerExecutor.animationKey))
        #expect(z.beginTime >= before - 0.3 - 1e-6 && z.beginTime <= after - 0.3 + 1e-6)
    }

    // MARK: - Privacy

    /// Review Focus 2: hiding the cat while a pop-up shows. Pausing flushes at once, in the same
    /// main-thread turn: no text layer keeps the typed character, and no later frame (paused or
    /// not) brings it back.
    @Test func pausingFlushesPopupText() {
        let view = makeView()
        for i in 0...15 { view.tick(at: Double(i) / 30) }
        view.handle(KeyEvent(kind: .down, code: .j, characters: "j", time: 0))
        var t = 0.5
        var popped = false
        for _ in 0..<60 {
            t += 1.0 / 60
            view.tick(at: t)
            if showing(view, "j") {
                popped = true
                break
            }
        }
        #expect(popped, "no pop-up for the key")
        view.handle(KeyEvent(kind: .up, code: .j, characters: "j", time: 0))

        view.isPaused = true
        #expect(!showing(view, "j"), "the pop-up's text outlived the pause")

        for _ in 0..<10 {
            t += 1.0 / 30
            view.tick(at: t)
            #expect(!showing(view, "j"))
        }
        view.isPaused = false
        for _ in 0..<60 {
            t += 1.0 / 30
            view.tick(at: t)
            #expect(!showing(view, "j"))
        }
    }

    /// Keys typed while paused only count as activity: nothing pops up once the view resumes.
    @Test func keysWhilePausedPopNothing() {
        let view = makeView()
        for i in 0...15 { view.tick(at: Double(i) / 30) }
        view.isPaused = true
        view.handle(KeyEvent(kind: .down, code: .j, characters: "j", time: 0))
        view.handle(KeyEvent(kind: .up, code: .j, characters: "j", time: 0))
        view.isPaused = false
        var t = 0.5
        for _ in 0..<60 {
            t += 1.0 / 60
            view.tick(at: t)
            #expect(!showing(view, "j"))
        }
    }

    // MARK: - The window

    /// A view taken out of its window (a stage closed, a Settings tab switched) gets no more frames,
    /// so it must not leave a purr playing: it reports the purr stopped as it leaves. Ported from
    /// CatKit's `CatViewWindowTests`.
    @Test func leavingTheWindowStopsThePurr() {
        let view = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), seed: 42)
        view.tracksPointer = false
        var purring = false
        view.onPurrChanged = { purring = $0 }
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 200, height: 172), styleMask: [.borderless],
                              backing: .buffered, defer: true)
        window.contentView = view
        var clock = 0.0
        /// CatView's `advance(by:fps:)`, the pointer sent with its first step.
        func advance(by duration: Double, fps: Double, pointer: CGPoint) {
            var remaining = duration
            var point: CGPoint? = pointer
            while remaining > 1e-9 {
                let d = min(1 / fps, remaining)
                clock += d
                view.tick(at: clock, pointer: point)
                point = nil
                remaining -= d
            }
        }
        var t = 0.0, i = 0
        while t < 4 {
            advance(by: 0.14, fps: 30, pointer: CGPoint(x: i % 2 == 0 ? 86 : 114, y: 52))
            t += 0.14; i += 1
        }
        #expect(purring)
        window.contentView = nil
        #expect(!purring)
    }

    /// A paused cat (hidden, covered, screens asleep) gets no frames, so nothing would end a purr:
    /// pausing reports it stopped, once; a resume reports nothing until a frame says purring again.
    @Test func pausingStopsThePurr() {
        let view = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), seed: 42)
        view.tracksPointer = false
        var reports: [Bool] = []
        view.onPurrChanged = { reports.append($0) }
        var clock = 0.0
        var t = 0.0, i = 0
        while t < 4 {
            var remaining = 0.14
            var point: CGPoint? = CGPoint(x: i % 2 == 0 ? 86 : 114, y: 52)
            while remaining > 1e-9 {
                let d = min(1.0 / 30, remaining)
                clock += d
                view.tick(at: clock, pointer: point)
                point = nil
                remaining -= d
            }
            t += 0.14; i += 1
        }
        #expect(reports.last == true)
        let before = reports.count
        view.isPaused = true
        #expect(Array(reports.dropFirst(before)) == [false])
        view.isPaused = false
        #expect(reports.count == before + 1)
    }

    // MARK: - The bridge's JSON

    /// Each stimulus mirror encodes to the contract's `{"type":"<name>", …fields in camelCase}`,
    /// and a live cat takes each.
    @Test func stimuliEncodeAsTheContract() throws {
        let cases: [(any Stimulus, String)] = [
            (ActivityReport(sinceAnyInput: 1.5, sinceKeyboard: 2),
             #"{"sinceAnyInput":1.5,"sinceKeyboard":2,"type":"activityReport"}"#),
            (LocalTime(month: 12, day: 28, secondsIntoDay: 43200, southern: false),
             #"{"day":28,"daylightSaving":false,"month":12,"secondsIntoDay":43200,"southern":false,"type":"localTime","utcOffset":0,"zoneLatitude":null,"zoneLongitude":null}"#),
            (LocalTime(month: 6, day: 1, secondsIntoDay: 0.5, southern: true, utcOffset: 3600, zoneLatitude: 50.45,
                       zoneLongitude: 30.52, daylightSaving: true),
             #"{"day":1,"daylightSaving":true,"month":6,"secondsIntoDay":0.5,"southern":true,"type":"localTime","utcOffset":3600,"zoneLatitude":50.45,"zoneLongitude":30.52}"#),
            (SecureInputChanged(on: true), #"{"on":true,"type":"secureInputChanged"}"#),
            (ModifiersReported(modifiers: [.shift, .command, .capsLock]), #"{"modifiers":41,"type":"modifiersReported"}"#),
            (ModifiersReported(modifiers: []), #"{"modifiers":0,"type":"modifiersReported"}"#),
            (MacSlept(duration: 3600), #"{"duration":3600,"type":"macSlept"}"#),
            (NapRequested(), #"{"type":"napRequested"}"#),
            (DragBegan(), #"{"type":"dragBegan"}"#),
            (DragEnded(), #"{"type":"dragEnded"}"#),
            (HeadphonesChanged(on: false), #"{"on":false,"type":"headphonesChanged"}"#),
            (KeyboardBacklightChanged(level: 0.25), #"{"level":0.25,"type":"keyboardBacklightChanged"}"#),
            (KeyboardBacklightChanged(level: nil), #"{"level":null,"type":"keyboardBacklightChanged"}"#),
            (VideoPlayingChanged(on: true), #"{"on":true,"type":"videoPlayingChanged"}"#),
            (BatteryChanged(level: 0.5, charging: true), #"{"charging":true,"level":0.5,"type":"batteryChanged"}"#),
            (BatteryChanged(level: nil, charging: false), #"{"charging":false,"level":null,"type":"batteryChanged"}"#),
            (AudioActivityChanged(activity: AudioActivity(musicApp: true, browser: false, microphone: true)),
             #"{"browser":false,"microphone":true,"musicApp":true,"type":"audioActivityChanged"}"#),
            (AudioActivityChanged(activity: .none),
             #"{"browser":false,"microphone":false,"musicApp":false,"type":"audioActivityChanged"}"#),
            (ActivityRequested(activity: .wave), #"{"name":"wave","type":"activityRequested"}"#),
            (ActivityRequested(activity: .slowBlink), #"{"name":"slowBlink","type":"activityRequested"}"#),
        ]
        let cat = try #require(RustCat(setup: .init(layout: .ansi, theme: .ink, config: BrainConfig(), widthPt: 240),
                                       seed: 7))
        for (stimulus, json) in cases {
            #expect(BridgeJSON.stimulus(stimulus) == json)
            #expect(cat.receive(stimulus, now: 0), "the core refused \(type(of: stimulus))")
        }
        // A number JSON can't hold is refused here, not sent.
        #expect(BridgeJSON.stimulus(MacSlept(duration: .nan)) == nil)
        #expect(!cat.receive(MacSlept(duration: .infinity), now: 0))
    }

    /// The setup's theme is CatKit's Codable form, config is `{"settings","mirroringPaused"}` with
    /// switches by module id and options by storage key, labels are keyed by the decimal key code.
    @Test func setupEncodesAsTheContract() throws {
        let ink = #"{"accessory":"none","eyes":"gold","fur":"ink","increaseContrast":false,"keyboard":"spaceGray"}"#
        #expect(BridgeJSON.string(CatTheme.ink) == ink)
        let stored = #"{"fur":"calico","eyes":"blue","accessory":"bowTie","keyboard":"midnight","increaseContrast":true}"#
        let theme = try JSONDecoder().decode(CatTheme.self, from: Data(stored.utf8))
        #expect(theme == CatTheme(fur: .calico, eyes: .blue, accessory: .bowTie, keyboard: .midnight, increaseContrast: true))

        var config = BrainConfig()
        config.mirroringPaused = true
        config.modules.set(.christmas, on: true)
        config.modules[ChristmasModule.when] = 2
        config.sleepDelay = 3
        #expect(config.sleepDelay == 3)
        #expect(BrainConfig().sleepDelay == 120)
        #expect(BridgeJSON.config(config)
            == #"{"mirroringPaused":true,"settings":{"christmas":true,"christmas.when":2,"sleep.fallAsleepAfter":3}}"#)
        #expect(BridgeJSON.labels([0x26: "й", 0x00: "ф"]) == #"{"0":"ф","38":"й"}"#)

        let cat = try #require(RustCat(setup: .init(layout: .iso, theme: theme, config: config, widthPt: 180), seed: 1))
        #expect(cat.setConfig(config))
        #expect(cat.setTheme(.ink))
        #expect(cat.setLabels([0x26: "й"]))
        // A module the catalog doesn't have is refused whole.
        var unknown = config
        unknown.modules.set(ModuleID("noSuchModule"), on: true)
        #expect(!cat.setConfig(unknown))
        #expect(RustCat(setup: .init(layout: .ansi, theme: .ink, config: unknown, widthPt: 240), seed: 1) == nil)
    }

    /// The view's switches and read-outs reach the core: the mode reads back, and a config the core
    /// refuses leaves the view's config as it was.
    @Test func viewPassesSettingsThrough() {
        let view = makeView()
        view.tick(at: 0)
        #expect(view.mode == Mode("idle"))
        var config = BrainConfig()
        config.sleepDelay = 30
        view.config = config
        #expect(view.config == config)
        var unknown = config
        unknown.modules.set(ModuleID("noSuchModule"), on: true)
        view.config = unknown
        #expect(view.config == config)
        view.receive(NapRequested())
        for i in 1...60 { view.tick(at: Double(i) / 30) }
        #expect(view.mode != Mode("idle"))
    }
}

/// Each text layer under `view` (key labels, pop-ups): its string and how opaque it shows (its
/// opacity times its ancestors'), in tree order.
@MainActor
func keyLabels(_ view: CatView) -> [String] {
    tree(view.layer!).compactMap { $0 as? CATextLayer }.map { t in
        var shown = t.opacity
        var up = t.superlayer
        while let l = up {
            shown *= l.isHidden ? 0 : l.opacity
            up = l.superlayer
        }
        return "\(t.string as? String ?? "?") \(t.isHidden ? 0 : shown)"
    }
}
