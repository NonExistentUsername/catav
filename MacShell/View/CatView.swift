import AppKit
import CCatav
import QuartzCore

/// The living cat on the Rust core, drawn by Core Animation (a mirror of CatKit's `CatView` as the
/// Mac app uses it: `CatKit/View/CatView.swift` is the behavior reference).
///
/// Each frame of the display link is one `catav_step` (the clock, the pointer, one session step and
/// the renderer's drawing), then one `catav_layer_ops`, applied by the `LayerExecutor` in one
/// transaction with actions disabled; an unchanged frame applies nothing. The session's clock is the
/// display's time since the view was made, so every cat starts at 0, with a random seed. The Zzz run
/// in Core Animation, started from the step's `now`.
///
/// Typed characters go to the core for the key pop-up only, inside `handle(_:)`. Pausing drops the
/// pop-ups and flushes their layers at once, in the same main-thread turn. Nothing here logs a key,
/// a label or an op.
///
/// The same view shows a Settings preview (`PreviewPlayer`'s view, over a preview's `RustCat`):
/// the core moves the scene on by the view's clock, and its cat senses only its scene. Demo typing
/// (`demoText`) types the given text only; `portrait(theme:pixels:)` draws a still cat.
@MainActor
public final class CatView: NSView {
    private let cat: RustCat
    /// The canvas layer the executor fills (its handle 0), placed in the view's layer.
    private let canvas: CALayer
    private let executor: LayerExecutor
    private var link: CADisplayLink?
    /// The display's time when the view was made: the session's clock is the display's time minus it.
    private let startTime: TimeInterval
    /// Set by `tick(at:pointer:)` (tests): the view's time is then the last hand-stepped time.
    private var manualTime: TimeInterval?
    private var lastPurring = false
    /// Demo typing's keys still to press, in time order (tests read it).
    private(set) var demoQueue: [(at: TimeInterval, event: KeyEvent)] = []
    private var nextDemoLoop: TimeInterval = 0
    /// The session's time at the last step (its frame info's `now`): where the ops' animations
    /// start on the media clock.
    private var frameNow: TimeInterval?
    /// The config the core took last.
    private var acceptedConfig: BrainConfig
    /// A live view, or a started preview, before its display link's first frame: drawn at once
    /// and again at each relayout, so it shows the cat as it is at its size before any frame.
    private var awaitingFirstFrame = false

    public var theme: CatTheme { didSet { cat.setTheme(theme) } }
    public var labels: [KeyCode: String] = [:] { didSet { cat.setLabels(labels) } }
    public var geometry: KeyboardGeometry {
        didSet {
            cat.setPhysicalLayout(geometry.layout)
            cat.setLabels(labels)
        }
    }
    /// A config the core refuses (a module or option it doesn't have) is dropped: the view keeps the
    /// one before.
    public var config: BrainConfig {
        get { acceptedConfig }
        set { if cat.setConfig(newValue) { acceptedConfig = newValue } }
    }
    public var showPopups = true { didSet { cat.setShowPopups(showPopups) } }
    public var reduceMotion = false { didSet { cat.setReduceMotion(reduceMotion) } }
    public var bedtime = false { didSet { cat.setBedtime(bedtime) } }
    /// While paused (hidden, covered, screen asleep) keys only count as activity: nothing is
    /// queued and no characters are kept, so nothing typed meanwhile is replayed later. Pausing
    /// drops the pop-ups and removes their layers before it returns.
    public var isPaused = false {
        didSet {
            if isPaused != oldValue {
                cat.setPaused(isPaused)
                // The flush: the pop-ups' layers and text go now, not at the next frame (none comes
                // while paused).
                if isPaused {
                    applyOps()
                    // No frame comes to end a purr either: end it now, as leaving the window does.
                    if lastPurring {
                        lastPurring = false
                        onPurrChanged?(false)
                    }
                }
            }
            link?.isPaused = isPaused
        }
    }
    /// When set, the cat types this text on a loop (settings preview, onboarding).
    public var demoText: String? { didSet { demoQueue.removeAll(); nextDemoLoop = now + 0.8 } }
    /// Demo typing's time from one key press to the next, drawn per key: CatKit's 0.13–0.24 s
    /// (about 5.4 keys/s). Only the energy probe's `typing` preset changes it (a steady 1/8 s), so
    /// it is the `Probe` SPI's, not the app's API.
    @_spi(Probe) public var demoKeyInterval: ClosedRange<TimeInterval> = 0.13...0.24
    /// When false the cat ignores the real mouse pointer (previews).
    public var tracksPointer = true
    public var onPurrChanged: ((Bool) -> Void)?
    public var mode: Mode { Mode(cat.mode) }

    /// A live cat with a random seed, its clock starting at 0. Until its display link's first
    /// frame it is drawn at once, and again whenever it's laid out (key labels fade on small
    /// cats), so it never shows an empty canvas or one drawn at another size.
    public convenience init(geometry: KeyboardGeometry, theme: CatTheme, config: BrainConfig) {
        self.init(geometry: geometry, theme: theme, config: config, seed: UInt64.random(in: 1...UInt64.max))
        awaitingFirstFrame = true
        drawBeforeFirstFrame()
    }

    /// `seed` fixes the cat's random choices (tests). A config the core refuses is replaced by the
    /// default one.
    convenience init(geometry: KeyboardGeometry, theme: CatTheme, config: BrainConfig, seed: UInt64) {
        let width = LayerExecutor.canvasBounds.width
        func make(_ config: BrainConfig) -> RustCat? {
            RustCat(setup: .init(layout: geometry.layout, theme: theme, config: config, widthPt: width), seed: seed)
        }
        if let cat = make(config) {
            self.init(cat: cat, geometry: geometry, theme: theme, config: config)
        } else if let cat = make(BrainConfig()) {
            self.init(cat: cat, geometry: geometry, theme: theme, config: BrainConfig())
        } else {
            fatalError("The Rust core refused a default cat")
        }
    }

    /// The view of `cat`, made on `geometry` in `theme` with `config` (as the core took them), its
    /// clock starting at 0: a live cat, or a preview's.
    init(cat: RustCat, geometry: KeyboardGeometry, theme: CatTheme, config: BrainConfig) {
        let size = LayerExecutor.canvasBounds.size
        self.cat = cat
        acceptedConfig = config
        self.geometry = geometry
        self.theme = theme
        startTime = CACurrentMediaTime()
        canvas = LayerExecutor.makeCanvas()
        executor = LayerExecutor(canvas: canvas)
        super.init(frame: CGRect(origin: .zero, size: size))
        wantsLayer = true
        layer = CALayer()
        layer?.addSublayer(canvas)
        layer?.actions = LayerKit.noActions
        relayout()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    public override var acceptsFirstResponder: Bool { false }

    /// The view's time: the session's clock.
    private var now: TimeInterval { manualTime ?? CACurrentMediaTime() - startTime }

    public override func layout() {
        super.layout()
        relayout()
    }

    public override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        relayout()
    }

    /// The canvas scaled to the view's width (k = width / 200), every layer at the display's
    /// backing scale × k, and the width sent to the core (key labels fade on small cats), as
    /// `CatRenderer.layout(bounds:scale:)` does.
    private func relayout() {
        let bounds = bounds
        guard bounds.width > 0, bounds.height > 0 else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        LayerExecutor.place(canvas: canvas, in: bounds)
        CATransaction.commit()
        executor.setContentsScale((window?.backingScaleFactor ?? 2) * bounds.width / LayerExecutor.canvasBounds.width)
        cat.setWidth(bounds.width)
        drawBeforeFirstFrame()
    }

    /// The drawing before the display link's first frame (a live view, a started preview): a step
    /// at the view's time, the pointer untracked; none while paused.
    private func drawBeforeFirstFrame() {
        guard awaitingFirstFrame, !isPaused else { return }
        step(to: now, pointer: .untracked)
    }

    public override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        // Out of a window there are no more frames to end a purr: end it now (a preview stage closed).
        if window == nil, lastPurring {
            lastPurring = false
            onPurrChanged?(false)
        }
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
        awaitingFirstFrame = false
        step(to: now, pointer: polledPointer())
    }

    // MARK: - Inputs

    /// Sends what the cat senses to its brain, at the view's current time. Unlike `handle(_:)`, it
    /// doesn't apply the paused-view rule, so keys go through `handle(_:)`.
    public func receive(_ stimulus: any Stimulus) { cat.receive(stimulus, now: now) }

    /// The keyboard entry point: the characters go to the core for the key pop-up only; the brain
    /// gets the key without them. While paused a key only counts as activity.
    public func handle(_ e: KeyEvent) { handle(e, at: now) }

    /// A key stamped at `t` (demo typing's, at its step's time).
    private func handle(_ e: KeyEvent, at t: TimeInterval) {
        // Don't make the first key after a nap wait for a slow frame.
        if !isPaused, let link, link.preferredFrameRateRange.maximum < 60 {
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
        }
        cat.handle(e, now: t)
    }

    /// ⌥ held over the cat (it can be picked up): ears perk.
    public func setGrabbable(_ on: Bool) { cat.setGrabbable(on) }

    // MARK: - Frame

    /// One frame at `t`: demo typing's keys due by then, the step, the purr's change, then the
    /// layer ops applied, and the display link set to the mode's frame rate. (CatKit sent the
    /// pointer before the demo keys; here it goes with the step, after them, at the same time.)
    private func step(to t: TimeInterval, pointer: RustCat.Pointer) {
        runDemo(at: t)
        let info = cat.step(now: t, pointer: pointer)
        frameNow = info.now
        if info.purring != lastPurring {
            lastPurring = info.purring
            onPurrChanged?(info.purring)
        }
        applyOps()
        adjustFrameRate(info)
    }

    /// Applies the ops since the last frame (none when nothing changed). A stream the executor
    /// refuses leaves its layers alone: they are dropped and the core resyncs, so the next frame
    /// creates the whole tree again. The stream is never logged (it holds pop-up text).
    private func applyOps() {
        let ops = cat.layerOps()
        guard !ops.isEmpty else { return }
        apply(ops)
    }

    /// Applies what the core drew outside a frame (a preview's skip, `PreviewPlayer.start()`) at
    /// once, and draws again at each relayout until the display link's first frame, so a new view
    /// shows it, at its size, before that frame.
    func flush() {
        applyOps()
        awaitingFirstFrame = true
    }

    func apply(_ ops: UnsafeRawBufferPointer) {
        if !executor.apply(ops, now: frameNow) {
            executor.reset()
            cat.resync()
        }
    }

    private func adjustFrameRate(_ info: CatavFrameInfo) {
        guard let link else { return }
        let range = CAFrameRateRange(minimum: info.fps_min, maximum: info.fps_max, preferred: info.fps_preferred)
        if link.preferredFrameRateRange != range { link.preferredFrameRateRange = range }
    }

    /// The mouse in canvas units (y down), while the view tracks it and is in a window.
    private func polledPointer() -> RustCat.Pointer {
        guard tracksPointer, let window else { return .untracked }
        let global = NSEvent.mouseLocation
        let inWindow = window.convertPoint(fromScreen: global)
        let local = convert(inWindow, from: nil) // y up
        let k = bounds.width / LayerExecutor.canvasBounds.width
        guard k > 0 else { return .untracked }
        return .at(CGPoint(x: local.x / k, y: (bounds.height - local.y) / k))
    }

    // MARK: - Portraits

    /// A square head-and-shoulders portrait of a cat in `theme` (settings swatches, avatars), as
    /// CatKit's: a cat seeded as a manual CatKit view is (42), 0.6 s in at 30 fps, drawn in a
    /// 200 × 172 view at `pixels` / 88 pixels a point and cropped to (56, 12, 88, 88). nil if the
    /// core refuses the theme or the image can't be made.
    public static func portrait(theme: CatTheme, pixels: CGFloat) -> CGImage? {
        let size = CGSize(width: 200, height: 172)
        guard let cat = RustCat(setup: .init(layout: .ansi, theme: theme, config: BrainConfig(), widthPt: size.width),
                                seed: 42) else { return nil }
        cat.advance(by: 0.6, fps: 30)
        let crop = CGRect(x: 56, y: 12, width: 88, height: 88)
        let scale = pixels / crop.width
        guard let full = LayerExecutor.snapshot(canvasSize: size, scale: scale, stream: Data(cat.layerOps())) else {
            return nil
        }
        return full.cropping(to: CGRect(x: crop.minX * scale, y: crop.minY * scale, width: crop.width * scale,
                                        height: crop.height * scale))
    }

    // MARK: - Demo typing

    /// What each demo key tells the brain: activity just now. The same every time, so it is
    /// encoded once (encoding it for every key cost more than the rest of demo typing).
    private static let demoReport = BridgeJSON.stimulus(ActivityReport(sinceAnyInput: 0, sinceKeyboard: 0))

    /// Presses the demo text's keys due by `t`, each at `t`, queueing the next pass of the text
    /// when the last one is done and its pause is over.
    private func runDemo(at t: TimeInterval) {
        guard let text = demoText, !text.isEmpty else { return }
        if demoQueue.isEmpty, t >= nextDemoLoop {
            var at = t
            for ch in text {
                guard let code = DemoKeys.code(for: ch) else { at += 0.2; continue }
                let s = String(ch)
                demoQueue.append((at, KeyEvent(kind: .down, code: code, characters: s, time: at)))
                demoQueue.append((at + 0.07, KeyEvent(kind: .up, code: code, characters: s, time: at + 0.07)))
                at += Double.random(in: demoKeyInterval)
            }
            demoQueue.sort { $0.at < $1.at }
            nextDemoLoop = at + 2.2
        }
        while let first = demoQueue.first, first.at <= t {
            demoQueue.removeFirst()
            handle(first.event, at: t)
            if let report = Self.demoReport { cat.receive(json: report, now: t) }
        }
    }

    // MARK: - Tests

    /// One frame at `t` on the view's own clock, stopped there (tests): with `pointer` the pointer
    /// is sent at that canvas point, else as a display-link frame would send it.
    func tick(at t: TimeInterval, pointer: CGPoint? = nil) {
        manualTime = t
        step(to: t, pointer: pointer.map(RustCat.Pointer.at) ?? polledPointer())
    }

    /// One display-link frame on the view's live clock, as `frameTick` steps it (tests).
    func tickLive() { step(to: now, pointer: polledPointer()) }

    /// The session's time at the last step (a preview's scene time); nil before the first.
    var sessionTime: TimeInterval? { frameNow }

    /// The layers the executor holds, the canvas not counted.
    var layerCount: Int { executor.layerCount }

    /// The canvas the executor fills.
    var canvasLayer: CALayer { canvas }
}

/// Maps characters to US key codes for demo typing (the core's table).
public enum DemoKeys {
    public static func code(for ch: Character) -> KeyCode? { CoreQuery.demoKeyCode(ch) }
}
