import Foundation

/// Plays one `BehaviorPreview` on a cat of its own: a sandbox that runs only the previewed feature, with the
/// person's options for it and the scene's setup on top, and that senses nothing but the scene's
/// scripted steps. Settings shows its `view` live; `catsnap` and the contract test run it on a
/// manual clock.
@MainActor
public final class PreviewPlayer {
    /// Every preview's cat makes the same random choices, so what the test checked is what plays.
    public static let seed: UInt64 = 7

    public let preview: BehaviorPreview
    public let view: CatView
    /// How many of `preview.shows` have been met, in order.
    public private(set) var reached = 0
    public var isDone: Bool { reached == preview.shows.count }
    /// Seconds since the scene started (the skip included).
    public var sceneTime: TimeInterval { view.currentTime - origin }

    private let module: ModuleID
    private let catalog: BehaviorCatalog
    /// The view's time when the scene started.
    private let origin: TimeInterval
    private var next = 0
    private let steps: [PreviewStep]

    /// `reduceMotion` and the theme's `increaseContrast` follow the system, as for the desktop cat.
    public init(_ preview: BehaviorPreview, of module: ModuleID, options: ModuleSettings, theme: CatTheme,
                geometry: KeyboardGeometry, clock: CatClock, catalog: BehaviorCatalog = .standard,
                reduceMotion: Bool = false) {
        self.preview = preview
        self.module = module
        self.catalog = catalog
        steps = preview.steps.enumerated().sorted { ($0.element.at, $0.offset) < ($1.element.at, $1.offset) }.map(\.element)
        let config = Self.config(for: preview, of: module, options: options, catalog: catalog)
        view = CatView(geometry: geometry, theme: theme, config: config, clock: clock, catalog: catalog, seed: Self.seed)
        view.tracksPointer = false
        view.reduceMotion = reduceMotion
        view.demoText = nil
        origin = view.currentTime
        view.beforeStep = { [weak self] t in self?.fire(until: t) }
        view.onFrame = { [weak self] _, out in self?.check(out) }
    }

    /// Runs the skip. Call once, before the view is shown.
    public func start() { view.skip(preview.skip) }

    /// The person changed an option: the cat takes it at once, the scene carries on.
    public func setOptions(_ options: ModuleSettings) {
        view.config = Self.config(for: preview, of: module, options: options, catalog: catalog)
    }

    /// The sandbox config: the person's options, every other switchable feature off, this one on,
    /// then the scene's setup.
    public static func config(for preview: BehaviorPreview, of module: ModuleID, options: ModuleSettings,
                              catalog: BehaviorCatalog = .standard) -> BrainConfig {
        var c = BrainConfig()
        c.modules = options
        for m in catalog.modules where m.switchable { c.modules.set(m.id, on: m.id == module) }
        preview.setup(&c)
        return c
    }

    private func fire(until t: TimeInterval) {
        while next < steps.count, steps[next].at <= t - origin + 1e-9 {
            switch steps[next].event {
            case .stimulus(let s): view.receive(s)
            case .key(let e):
                view.handle(e)
                view.receive(ActivityReport(sinceAnyInput: 0, sinceKeyboard: 0))
            case .pointer(let p): view.pointer(canvas: p)
            }
            next += 1
        }
    }

    private func check(_ out: BrainOutput) {
        while reached < preview.shows.count, preview.shows[reached].isMet(out) { reached += 1 }
    }
}
