import Foundation

/// Plays one `BehaviorPreview` on a cat of its own: a sandbox that runs only the previewed feature,
/// with the person's options for it and the scene's setup on top, and that senses nothing but the
/// scene's scripted steps. Settings shows its `view` live. A mirror of CatKit's
/// `Behavior/PreviewPlayer.swift` on the Rust core, which holds the scene, its script and the
/// sandbox (`catav_preview_*`), played by module and preview id.
///
/// The view's frames drive the scene: each moves it on by the time since the last frame, at most
/// 0.1 s, so after `start()` it goes on from the skipped time. The view's `config` is the options
/// the player was made with; the sandbox's own config stays in the core, and a config set on the
/// view is refused (options go through `setOptions(_:)`).
@MainActor
public final class PreviewPlayer {
    public let preview: BehaviorPreview
    public let view: CatView
    /// Whether the scene has shown everything it shows, in order.
    public var isDone: Bool { cat.previewIsDone }

    /// The view's cat, the core's preview.
    private let cat: RustCat

    /// `reduceMotion` and the theme's `increaseContrast` follow the system, as for the desktop cat.
    /// Options the core refuses are dropped (the scene plays with the defaults); nil if the core
    /// doesn't have the scene.
    public init?(_ preview: BehaviorPreview, of module: ModuleID, options: ModuleSettings, theme: CatTheme,
                 geometry: KeyboardGeometry, reduceMotion: Bool = false) {
        func make(_ options: ModuleSettings) -> (RustCat, BrainConfig)? {
            var config = BrainConfig()
            config.modules = options
            let setup = RustCat.Setup(layout: geometry.layout, theme: theme, config: config,
                                      widthPt: LayerExecutor.canvasBounds.width)
            return RustCat(preview: preview.id, of: module, setup: setup).map { ($0, config) }
        }
        guard let (cat, config) = make(options) ?? make(ModuleSettings()) else { return nil }
        self.preview = preview
        self.cat = cat
        view = CatView(cat: cat, geometry: geometry, theme: theme, config: config)
        view.tracksPointer = false
        view.reduceMotion = reduceMotion
        view.demoText = nil
    }

    /// Runs the skip and puts its pose on the view's layers at once, drawn again when the view is
    /// laid out at its size until its first frame (a new view never shows a blank first frame, or
    /// one at another size). Call once, before the view is shown.
    public func start() {
        cat.previewStart()
        view.flush()
    }

    /// The person changed an option: the cat takes it at once, the scene carries on. Options the
    /// core refuses leave the ones before.
    public func setOptions(_ options: ModuleSettings) { cat.setPreviewOptions(options) }
}
