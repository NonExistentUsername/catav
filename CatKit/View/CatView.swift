import AppKit
import QuartzCore

public enum CatClock: Sendable {
    /// Driven by the display link, real time.
    case live
    /// Driven by `advance(by:fps:)` (tests, snapshots).
    case manual
}

/// The living cat: wires brain → animator → renderer on a display link.
@MainActor
public final class CatView: NSView {
    public let renderer: CatRenderer
    private var cat: Cat
    public var brain: CatBrain { cat.brain }
    private let clock: CatClock
    private let catLayout: CatLayout

    private var link: CADisplayLink?
    private var manualTime: TimeInterval = 0
    /// Added to the display's time on a live clock: the brain seconds a `skip(_:)` ran ahead.
    private var timeOffset: TimeInterval = 0
    /// The step time while a `skip(_:)` runs, so stimuli sent from `beforeStep` are stamped with it.
    private var skippingAt: TimeInterval?
    private var lastFrame: TimeInterval?
    /// The brain's time when the view was made.
    private let startTime: TimeInterval
    /// Character to show when a paw lands on a key, kept for at most `popupTTL` seconds.
    private var popupText: [KeyCode: (text: String, at: TimeInterval)] = [:]
    private static let popupTTL: TimeInterval = 0.3
    private var lastPurring = false
    private var demoQueue: [(at: TimeInterval, event: KeyEvent)] = []
    private var nextDemoLoop: TimeInterval = 0

    public var theme: CatTheme { didSet { renderer.setTheme(theme) } }
    public var labels: [KeyCode: String] = [:] { didSet { renderer.setLabels(labels) } }
    public var geometry: KeyboardGeometry {
        didSet {
            cat.geometry = geometry
            renderer.setGeometry(geometry)
            renderer.setLabels(labels)
        }
    }
    public var config: BrainConfig {
        get { brain.config }
        set { brain.config = newValue }
    }
    public var showPopups = true
    public var reduceMotion = false { didSet { cat.reduceMotion = reduceMotion } }
    public var bedtime = false { didSet { if bedtime != oldValue { receive(BedtimeChanged(on: bedtime)) } } }
    /// While paused (hidden, covered, screen asleep) keys only count as activity: nothing is
    /// queued and no characters are kept, so nothing typed meanwhile is replayed later.
    public var isPaused = false {
        didSet {
            link?.isPaused = isPaused
            if isPaused, !oldValue {
                popupText.removeAll()
                receive(TransientInputReset())
            }
        }
    }
    /// When set, the cat types this text on a loop (settings preview, onboarding).
    public var demoText: String? { didSet { demoQueue.removeAll(); nextDemoLoop = now + 0.8 } }
    /// When false the cat ignores the real mouse pointer (previews).
    public var tracksPointer = true
    public var onPurrChanged: ((Bool) -> Void)?
    /// Records why the cat does what it does; each decision is passed to `onDecision` with its time.
    public var tracing: Bool {
        get { cat.tracing }
        set { cat.tracing = newValue }
    }
    public var onDecision: ((TimeInterval, Decision) -> Void)?
    /// Called at the start of every step with its time, before the cat moves (previews fire their steps here).
    public var beforeStep: ((TimeInterval) -> Void)?
    /// Called after every step with its time and what the brain decided.
    public var onFrame: ((TimeInterval, BrainOutput) -> Void)?
    public var mode: Mode { brain.mode }
    /// The frame rate for `frameRateMode`, looked up when the mode changes.
    private var frameRateMode: Mode?
    private var frameRange = CAFrameRateRange.default

    /// `seed` fixes the cat's random choices and starts its clock at 0, so a seeded live cat replays
    /// like a manual one (some choices are seeded by the time); nil picks 42 on a manual clock, and a
    /// random seed and the display's time on a live one.
    public init(geometry: KeyboardGeometry, theme: CatTheme, config: BrainConfig, clock: CatClock,
                layout: CatLayout = .standard, catalog: BehaviorCatalog = .standard, seed: UInt64? = nil) {
        self.geometry = geometry
        self.theme = theme
        self.clock = clock
        self.catLayout = layout
        renderer = CatRenderer(geometry: geometry, theme: theme, layout: layout, catalog: catalog)
        let start = clock == .live && seed == nil ? CACurrentMediaTime() : 0
        if clock == .live, seed != nil { timeOffset = -CACurrentMediaTime() }
        manualTime = start
        startTime = start
        let seed = seed ?? (clock == .manual ? 42 : UInt64.random(in: 1...UInt64.max))
        cat = Cat(layout: layout, geometry: geometry, config: config, seed: seed, start: start, catalog: catalog)
        super.init(frame: CGRect(origin: .zero, size: layout.canvas))
        wantsLayer = true
        layer = CALayer()
        layer?.addSublayer(renderer.rootLayer)
        layer?.actions = LayerKit.noActions
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    public override var acceptsFirstResponder: Bool { false }

    private var now: TimeInterval { skippingAt ?? (clock == .live ? CACurrentMediaTime() + timeOffset : manualTime) }

    /// The view's time: the brain's clock.
    public var currentTime: TimeInterval { now }

    public override func layout() {
        super.layout()
        renderer.layout(bounds: bounds, scale: window?.backingScaleFactor ?? 2)
    }

    public override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        renderer.layout(bounds: bounds, scale: window?.backingScaleFactor ?? 2)
    }

    public override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        // Out of a window there are no more frames to end a purr: end it now (a preview stage closed).
        if window == nil, lastPurring {
            lastPurring = false
            onPurrChanged?(false)
        }
        guard clock == .live else { return }
        link?.invalidate()
        link = nil
        if window != nil {
            let l = displayLink(target: self, selector: #selector(frameTick(_:)))
            l.preferredFrameRateRange = CAFrameRateRange(minimum: 15, maximum: 60, preferred: 60)
            l.isPaused = isPaused
            l.add(to: .main, forMode: .common)
            link = l
        }
    }

    @objc private func frameTick(_ link: CADisplayLink) {
        step(to: now)
    }

    // MARK: - Inputs

    /// Sends what the cat senses to its brain, at the view's current time. Unlike `handle(_:)`, it
    /// doesn't apply the paused-view rule (nothing typed while paused is queued), so keys go
    /// through `handle(_:)`, not here as `KeyInput`.
    public func receive(_ stimulus: any Stimulus) { cat.receive(stimulus, at: now) }

    /// The keyboard entry point: the characters stay here, for the key pop-up; the brain gets a
    /// `KeyInput` without them.
    public func handle(_ e: KeyEvent) {
        if isPaused {
            receive(ActivityReport(sinceAnyInput: 0, sinceKeyboard: 0))
            return
        }
        if !brain.config.mirroringPaused, e.kind == .down || e.kind == .flagsChanged(isDown: true) {
            let canonical = geometry.cap(for: e.code)?.code ?? e.code
            if let text = popupLabel(for: e) { popupText[canonical] = (text, now) } else { popupText[canonical] = nil }
        }
        // Don't make the first key after a nap wait for a slow frame.
        if let link, clock == .live, link.preferredFrameRateRange.maximum < 60 {
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
        }
        receive(KeyInput(e))
    }

    /// ⌥ held over the cat (it can be picked up): ears perk.
    public func setGrabbable(_ on: Bool) { cat.anticipatingGrab = on }

    /// Feeds a pointer position in canvas units (manual clock / tests). Live views poll the mouse.
    public func pointer(canvas point: CGPoint?) {
        receive(PointerMoved(point: point, overCat: point.map(isOverCat) ?? false))
    }

    // MARK: - Manual clock

    public func advance(by duration: TimeInterval, fps: Double) {
        let dt = 1 / fps
        var remaining = duration
        while remaining > 1e-9 {
            let d = min(dt, remaining)
            manualTime += d
            step(to: manualTime)
            remaining -= d
        }
    }

    /// Steps between `skip(_:)`'s frames: 10 fps, the longest frame the animator takes whole.
    static let skipStep: TimeInterval = 0.1

    /// Runs `seconds` of the cat's time at once, unshown: the cat is stepped at 10 fps (hooks
    /// included) and the renderer gets only the last pose. On a live clock the view then runs that
    /// far ahead of the display's time.
    public func skip(_ seconds: TimeInterval) {
        guard seconds > 0 else { return }
        // From the brain's own last time, not the display's, so a seeded cat skips the same way every run.
        let from = lastFrame ?? startTime
        let n = Int((seconds / Self.skipStep - 1e-9).rounded(.up))
        for i in 1...n {
            let t = i == n ? from + seconds : from + Double(i) * Self.skipStep
            skippingAt = t
            if clock == .manual { manualTime = t }
            step(to: t, render: i == n)
        }
        skippingAt = nil
        if clock == .live { timeOffset += from + seconds - now }
    }

    /// Renders the current frame into an image at `scale` pixels per point.
    public func snapshot(scale: CGFloat) -> CGImage? {
        let w = Int(bounds.width * scale), h = Int(bounds.height * scale)
        guard w > 0, h > 0, let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
                                               space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                               bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        renderer.layout(bounds: bounds, scale: scale)
        ctx.scaleBy(x: scale, y: scale)
        renderer.rootLayer.render(in: ctx)
        return ctx.makeImage()
    }

    /// A square head-and-shoulders portrait of a cat in `theme` (settings swatches, avatars).
    public static func portrait(theme: CatTheme, pixels: CGFloat) -> CGImage? {
        let v = CatView(geometry: .make(.ansi), theme: theme, config: BrainConfig(), clock: .manual)
        v.frame = CGRect(x: 0, y: 0, width: 200, height: 172)
        v.advance(by: 0.6, fps: 30)
        let crop = CGRect(x: 56, y: 12, width: 88, height: 88)
        let scale = pixels / crop.width
        guard let full = v.snapshot(scale: scale) else { return nil }
        return full.cropping(to: CGRect(x: crop.minX * scale, y: crop.minY * scale, width: crop.width * scale, height: crop.height * scale))
    }

    // MARK: - Frame

    /// Moves the cat to `t`; with `render` false (a skip) the renderer is left alone.
    private func step(to t: TimeInterval, render: Bool = true) {
        let dt = lastFrame.map { min(max(t - $0, 0), 0.1) } ?? (1.0 / 60)
        lastFrame = t
        if clock == .live, tracksPointer, render { pollPointer(at: t) }
        beforeStep?(t)
        runDemo(at: t)

        let frame = cat.step(dt: dt, now: t)
        let out = frame.output
        for decision in out.decisions { onDecision?(t, decision) }
        onFrame?(t, out)
        if out.purring != lastPurring {
            lastPurring = out.purring
            onPurrChanged?(out.purring)
        }
        guard render else { return }
        renderer.apply(frame.pose)

        let pressed = Set(frame.pressedKeys)
        for code in renderer.downKeys.subtracting(pressed) { renderer.setKey(code, down: false) }
        for code in pressed.subtracting(renderer.downKeys) { renderer.setKey(code, down: true) }
        for code in frame.landedKeys {
            if showPopups, let entry = popupText[code], t - entry.at <= Self.popupTTL { renderer.pop(entry.text, over: code) }
            popupText[code] = nil
        }
        popupText = popupText.filter { t - $0.value.at <= Self.popupTTL }
        if clock == .live { adjustFrameRate(for: out.mode) }
    }

    private func adjustFrameRate(for mode: Mode) {
        guard let link else { return }
        if mode != frameRateMode {
            frameRateMode = mode
            let r = brain.catalog.modes.resolved(mode)[FrameRatePreference.self]
            frameRange = CAFrameRateRange(minimum: r.minimum, maximum: r.maximum, preferred: r.preferred)
        }
        if link.preferredFrameRateRange != frameRange { link.preferredFrameRateRange = frameRange }
    }

    private func pollPointer(at t: TimeInterval) {
        guard let window else { return }
        let global = NSEvent.mouseLocation
        let inWindow = window.convertPoint(fromScreen: global)
        let local = convert(inWindow, from: nil) // y up
        let k = bounds.width / catLayout.canvas.width
        guard k > 0 else { return }
        let canvasPoint = CGPoint(x: local.x / k, y: (bounds.height - local.y) / k)
        cat.receive(PointerMoved(point: canvasPoint, overCat: isOverCat(canvasPoint)), at: t)
    }

    private func isOverCat(_ p: CGPoint) -> Bool {
        catLayout.headHitRect.contains(p) || catLayout.backHitRect.contains(p)
    }

    private func popupLabel(for e: KeyEvent) -> String? {
        if e.producesCharacter {
            let s = e.characters.trimmingCharacters(in: .whitespacesAndNewlines)
            return s.isEmpty ? nil : String(s.prefix(2))
        }
        if let cap = geometry.cap(for: e.code), case .character = cap.role, !e.characters.isEmpty,
           !e.modifiers.contains(.command), !e.modifiers.contains(.control) {
            return nil
        }
        if let cap = geometry.cap(for: e.code), let symbol = cap.symbol { return symbol }
        if e.code == .escape { return "esc" }
        return nil
    }

    // MARK: - Demo typing

    private func runDemo(at t: TimeInterval) {
        guard let text = demoText, !text.isEmpty else { return }
        if demoQueue.isEmpty, t >= nextDemoLoop {
            var at = t
            for ch in text {
                guard let code = DemoKeys.code(for: ch) else { at += 0.2; continue }
                let s = String(ch)
                demoQueue.append((at, KeyEvent(kind: .down, code: code, characters: s, time: at)))
                demoQueue.append((at + 0.07, KeyEvent(kind: .up, code: code, characters: s, time: at + 0.07)))
                at += Double.random(in: 0.13...0.24)
            }
            demoQueue.sort { $0.at < $1.at }
            nextDemoLoop = at + 2.2
        }
        while let first = demoQueue.first, first.at <= t {
            demoQueue.removeFirst()
            handle(first.event)
            cat.receive(ActivityReport(sinceAnyInput: 0, sinceKeyboard: 0), at: t)
        }
    }
}

/// Maps characters to US key codes for demo typing.
public enum DemoKeys {
    public static func code(for ch: Character) -> KeyCode? {
        let s = String(ch).lowercased()
        return map[s]
    }

    private static let map: [String: KeyCode] = {
        var m: [String: KeyCode] = [" ": .space, "\n": .return]
        for (code, label) in USKeyLabels.labels { m[label.lowercased()] = code }
        return m
    }()
}
