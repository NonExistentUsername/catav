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
    /// The session's time at the last step (its frame info's `now`): where the ops' animations
    /// start on the media clock.
    private var frameNow: TimeInterval?
    /// The config the core took last.
    private var acceptedConfig: BrainConfig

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
                if isPaused { applyOps() }
            }
            link?.isPaused = isPaused
        }
    }
    /// When false the cat ignores the real mouse pointer (previews).
    public var tracksPointer = true
    public var onPurrChanged: ((Bool) -> Void)?
    public var mode: Mode { Mode(cat.mode) }

    /// A live cat with a random seed, its clock starting at 0.
    public convenience init(geometry: KeyboardGeometry, theme: CatTheme, config: BrainConfig) {
        self.init(geometry: geometry, theme: theme, config: config, seed: UInt64.random(in: 1...UInt64.max))
    }

    /// `seed` fixes the cat's random choices (tests). A config the core refuses is replaced by the
    /// default one.
    init(geometry: KeyboardGeometry, theme: CatTheme, config: BrainConfig, seed: UInt64) {
        let size = LayerExecutor.canvasBounds.size
        func make(_ config: BrainConfig) -> RustCat? {
            RustCat(setup: .init(layout: geometry.layout, theme: theme, config: config, widthPt: size.width), seed: seed)
        }
        if let cat = make(config) {
            self.cat = cat
            acceptedConfig = config
        } else if let cat = make(BrainConfig()) {
            self.cat = cat
            acceptedConfig = BrainConfig()
        } else {
            fatalError("The Rust core refused a default cat")
        }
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
        step(to: now, pointer: polledPointer())
    }

    // MARK: - Inputs

    /// Sends what the cat senses to its brain, at the view's current time. Unlike `handle(_:)`, it
    /// doesn't apply the paused-view rule, so keys go through `handle(_:)`.
    public func receive(_ stimulus: any Stimulus) { cat.receive(stimulus, now: now) }

    /// The keyboard entry point: the characters go to the core for the key pop-up only; the brain
    /// gets the key without them. While paused a key only counts as activity.
    public func handle(_ e: KeyEvent) {
        // Don't make the first key after a nap wait for a slow frame.
        if !isPaused, let link, link.preferredFrameRateRange.maximum < 60 {
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
        }
        cat.handle(e, now: now)
    }

    /// ⌥ held over the cat (it can be picked up): ears perk.
    public func setGrabbable(_ on: Bool) { cat.setGrabbable(on) }

    // MARK: - Frame

    /// One frame at `t`: the step, the purr's change, then the layer ops applied, and the display
    /// link set to the mode's frame rate.
    private func step(to t: TimeInterval, pointer: RustCat.Pointer) {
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

    // MARK: - Tests

    /// One frame at `t` on the view's own clock, stopped there (tests): with `pointer` the pointer
    /// is sent at that canvas point, else as a display-link frame would send it.
    func tick(at t: TimeInterval, pointer: CGPoint? = nil) {
        manualTime = t
        step(to: t, pointer: pointer.map(RustCat.Pointer.at) ?? polledPointer())
    }

    /// The layers the executor holds, the canvas not counted.
    var layerCount: Int { executor.layerCount }

    /// The canvas the executor fills.
    var canvasLayer: CALayer { canvas }
}
