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
    public private(set) var brain: CatBrain
    private var animator: CatAnimator
    private let clock: CatClock
    private let catLayout: CatLayout

    private var link: CADisplayLink?
    private var manualTime: TimeInterval = 0
    private var lastFrame: TimeInterval?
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
            brain.geometry = geometry
            animator.geometry = geometry
            renderer.setGeometry(geometry)
            renderer.setLabels(labels)
        }
    }
    public var config: BrainConfig {
        get { brain.config }
        set { brain.config = newValue }
    }
    public var showPopups = true
    public var reduceMotion = false { didSet { animator.reduceMotion = reduceMotion } }
    public var bedtime = false { didSet { brain.setBedtime(bedtime) } }
    /// While paused (hidden, covered, screen asleep) keys only count as activity: nothing is
    /// queued and no characters are kept, so nothing typed meanwhile is replayed later.
    public var isPaused = false {
        didSet {
            link?.isPaused = isPaused
            if isPaused, !oldValue {
                popupText.removeAll()
                brain.resetTransientInput()
            }
        }
    }
    /// When set, the cat types this text on a loop (settings preview, onboarding).
    public var demoText: String? { didSet { demoQueue.removeAll(); nextDemoLoop = now + 0.8 } }
    /// When false the cat ignores the real mouse pointer (previews).
    public var tracksPointer = true
    public var onPurrChanged: ((Bool) -> Void)?
    public var mood: CatMood { brain.mood }

    /// With `art`, the illustrator's cat is drawn and the rig follows its pivots (`CatLayout(art:)`).
    public init(geometry: KeyboardGeometry, theme: CatTheme, config: BrainConfig, clock: CatClock,
                layout: CatLayout = .standard, art: ArtLibrary? = nil) {
        let layout = art.map { CatLayout(art: $0.manifest) } ?? layout
        self.geometry = geometry
        self.theme = theme
        self.clock = clock
        self.catLayout = layout
        renderer = CatRenderer(geometry: geometry, theme: theme, layout: layout, art: art)
        let start = clock == .live ? CACurrentMediaTime() : 0
        manualTime = start
        brain = CatBrain(geometry: geometry, config: config, seed: UInt64.random(in: 1...UInt64.max), start: start)
        animator = CatAnimator(layout: layout, geometry: geometry)
        super.init(frame: CGRect(origin: .zero, size: layout.canvas))
        wantsLayer = true
        layer = CALayer()
        layer?.addSublayer(renderer.rootLayer)
        layer?.actions = LayerKit.noActions
        if clock == .manual { brain = CatBrain(geometry: geometry, config: config, seed: 42, start: 0) }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    public override var acceptsFirstResponder: Bool { false }

    private var now: TimeInterval { clock == .live ? CACurrentMediaTime() : manualTime }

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
        step(to: CACurrentMediaTime())
    }

    // MARK: - Inputs

    public func handle(_ event: KeyEvent) {
        var e = event
        e.time = now
        if isPaused {
            brain.activity(secondsSinceAnyInput: 0, secondsSinceKeyboard: 0, at: now)
            return
        }
        if !brain.config.mirroringPaused, e.kind == .down || e.kind == .flagsChanged(isDown: true) {
            let canonical = geometry.cap(for: e.code)?.code ?? e.code
            if let text = popupLabel(for: e) { popupText[canonical] = (text, now) } else { popupText[canonical] = nil }
        }
        brain.key(e)
        // Don't make the first key after a nap wait for a slow frame.
        if let link, clock == .live, link.preferredFrameRateRange.maximum < 60 {
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
        }
    }

    /// Releases held modifiers the system reports as up (lost key-ups).
    public func reconcile(modifiers: ModifierSet) { brain.reconcile(modifiers: modifiers) }

    public func activity(anyInput: TimeInterval, keyboard: TimeInterval) {
        brain.activity(secondsSinceAnyInput: anyInput, secondsSinceKeyboard: keyboard, at: now)
    }

    public func secureInput(_ on: Bool) { brain.secureInput(on) }
    public func nap() { brain.napNow(at: now) }
    public func dragBegan() { brain.dragBegan() }
    /// ⌥ held over the cat (it can be picked up): ears perk.
    public func setGrabbable(_ on: Bool) { animator.anticipatingGrab = on }
    public func dragEnded() { brain.dragEnded() }
    public func play(_ action: IdleAction) { brain.force(action) }

    /// Feeds a pointer position in canvas units (manual clock / tests). Live views poll the mouse.
    public func pointer(canvas point: CGPoint?) {
        brain.pointer(canvasPoint: point, overCat: point.map(isOverCat) ?? false, at: now)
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

    private func step(to t: TimeInterval) {
        let dt = lastFrame.map { min(max(t - $0, 0), 0.1) } ?? (1.0 / 60)
        lastFrame = t
        if clock == .live, tracksPointer { pollPointer(at: t) }
        runDemo(at: t)

        let out = brain.tick(at: t)
        let pose = animator.step(out, dt: dt, now: t)
        renderer.apply(pose)

        let pressed = Set(animator.pressedKeys)
        for code in renderer.downKeys.subtracting(pressed) { renderer.setKey(code, down: false) }
        for code in pressed.subtracting(renderer.downKeys) { renderer.setKey(code, down: true) }
        for code in animator.landedKeys {
            if showPopups, let entry = popupText[code], t - entry.at <= Self.popupTTL { renderer.pop(entry.text, over: code) }
            popupText[code] = nil
        }
        popupText = popupText.filter { t - $0.value.at <= Self.popupTTL }
        if out.purring != lastPurring {
            lastPurring = out.purring
            onPurrChanged?(out.purring)
        }
        if clock == .live { adjustFrameRate(for: out.mood) }
    }

    private func adjustFrameRate(for mood: CatMood) {
        guard let link else { return }
        let range: CAFrameRateRange = switch mood {
        case .asleep: CAFrameRateRange(minimum: 8, maximum: 12, preferred: 10)
        case .typing, .petting, .dragged, .coveringEyes: CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
        default: CAFrameRateRange(minimum: 20, maximum: 60, preferred: 30)
        }
        if link.preferredFrameRateRange != range { link.preferredFrameRateRange = range }
    }

    private func pollPointer(at t: TimeInterval) {
        guard let window else { return }
        let global = NSEvent.mouseLocation
        let inWindow = window.convertPoint(fromScreen: global)
        let local = convert(inWindow, from: nil) // y up
        let k = bounds.width / catLayout.canvas.width
        guard k > 0 else { return }
        let canvasPoint = CGPoint(x: local.x / k, y: (bounds.height - local.y) / k)
        brain.pointer(canvasPoint: canvasPoint, overCat: isOverCat(canvasPoint), at: t)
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
            brain.activity(secondsSinceAnyInput: 0, secondsSinceKeyboard: 0, at: t)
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
