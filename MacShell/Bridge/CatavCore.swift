import CCatav
import CoreGraphics
import Foundation

// The Swift bridge over the Rust core's C ABI (`rust/catav-ffi/include/catav.h`; its comments are
// the contract) is this folder, one file per handle or area, each a thin
// wrapper; everything else in MacShell goes through it:
// - a live cat or a Settings preview is a `RustCat` (this file), which owns its `CatavCat*` and
//   frees it in `deinit`. It is used from the main thread only (its owners, `CatView` and
//   `PreviewPlayer`, are main-actor isolated, and `RustCat` isn't `Sendable`, so it can't leave);
// - a stats book is a `RustStats` (RustStats.swift), behind `StatsStore`'s lock;
// - the queries that need no cat (the catalog, the theme's options and colors, the settings
//   store, bedtime, the senses, demo typing's keys, the keyboard's tables, placement) are
//   `CoreQuery`'s (CoreQuery.swift), from any thread;
// - the C calls of `CoreQuery` and `RustStats`, in Debug builds and inside the test runner only,
//   are recorded by `CallLog` (CallLog.swift) when `CATAV_CALL_LOG` is set, for the answer
//   recorder;
// - cold-path values (setup, config, theme, labels, stimuli, stats, placement) cross as JSON
//   (`BridgeJSON`, this file), hot-path ones (keys, the pointer, the step, the layer ops) as C
//   values;
// - an owned string from the core is copied and freed with `catav_string_free`; the op bytes are
//   lent, valid until the next call on the same cat.
//
// Privacy: typed characters are passed only inside `RustCat.handle(_:now:)` and
// `RustStats.recordKey(_:on:at:)`; nothing here logs a key's characters or an op; the call log
// (Debug builds, inside the test runner only) records each C call, for a key event its code,
// modifiers and time, and its characters as their kind only.

/// A live cat or a Settings preview in the Rust core: its session, renderer and layer diff behind
/// one handle.
final class RustCat {
    /// What `catav_cat_new` takes: `{"layout","theme","config","widthPt"}`.
    struct Setup: Encodable {
        var layout: PhysicalLayout
        var theme: CatTheme
        var config: BrainConfig
        /// The view's width in points: positive.
        var widthPt: Double

        func encode(to encoder: any Encoder) throws {
            var c = encoder.container(keyedBy: CodingKeys.self)
            try c.encode(BridgeJSON.layoutName(layout), forKey: .layout)
            try c.encode(theme, forKey: .theme)
            try c.encode(BridgeJSON.Config(config), forKey: .config)
            try c.encode(widthPt, forKey: .widthPt)
        }

        private enum CodingKeys: String, CodingKey { case layout, theme, config, widthPt }
    }

    /// The pointer sent with a step: not tracked, away from the view, or at a point in canvas
    /// units (y down).
    enum Pointer: Equatable {
        case untracked
        case away
        case at(CGPoint)
    }

    private let cat: OpaquePointer

    /// A live cat at time 0 with `seed` for its random choices; nil if the core refuses the setup
    /// (a module or option its catalog doesn't have, a number out of range, a width that isn't
    /// positive).
    init?(setup: Setup, seed: UInt64) {
        guard let json = BridgeJSON.string(setup), let cat = catav_cat_new(json, seed) else { return nil }
        self.cat = cat
    }

    /// A preview of the scene `preview` of the feature `module`, at scene time 0, its cat seeded as
    /// every preview's is; `setup.config`'s settings are the person's options. nil for a module or
    /// scene the core doesn't have, or a setup it refuses. It takes every call a live cat takes, but
    /// senses only its scene: keys, stimuli, the pointer, bedtime and the grab are ignored, and a
    /// config is refused (the options are its config: `setPreviewOptions(_:)`). Its scene's clock
    /// is its own: each `step(now:pointer:)` moves it on by the time since the last, at most 0.1 s.
    init?(preview: String, of module: ModuleID, setup: Setup) {
        guard let json = BridgeJSON.string(setup), let cat = catav_preview_new(module.name, preview, json) else {
            return nil
        }
        self.cat = cat
    }

    deinit { catav_cat_free(cat) }

    // MARK: - The frame

    /// One displayed frame: the clock moves to `now`, the pointer is sent, the cat steps once and
    /// is drawn. Read `layerOps()` next.
    func step(now: TimeInterval, pointer: Pointer) -> CatavFrameInfo {
        switch pointer {
        case .untracked: catav_step(cat, now, 0, 0, 0)
        case .away: catav_step(cat, now, 1, 0, 0)
        case .at(let p): catav_step(cat, now, 2, Double(p.x), Double(p.y))
        }
    }

    /// The ops that bring the layer tree to the last step's drawing; empty when nothing changed.
    /// The bytes are the cat's, valid until the next call on it: apply them at once.
    func layerOps() -> UnsafeRawBufferPointer {
        let bytes = catav_layer_ops(cat)
        guard bytes.len > 0, let p = bytes.ptr else { return UnsafeRawBufferPointer(start: nil, count: 0) }
        return UnsafeRawBufferPointer(start: p, count: bytes.len)
    }

    /// The next ops create every layer again, for an executor that dropped its layers (`reset()`).
    func resync() { catav_layer_resync(cat) }

    // MARK: - Input

    /// A key at `now`; its characters go to the core only for this call (the key pop-up).
    func handle(_ e: KeyEvent, now: TimeInterval) {
        e.characters.withCString { catav_handle_key(cat, CatavKeyEvent(e), $0, now) }
    }

    /// A stimulus at `now`. False, and nothing sent, if it can't be encoded (a number that isn't
    /// finite) or the core refuses it (an unknown activity, a date that isn't one).
    @discardableResult
    func receive(_ stimulus: any Stimulus, now: TimeInterval) -> Bool {
        guard let json = BridgeJSON.stimulus(stimulus) else { return false }
        return receive(json: json, now: now)
    }

    /// A stimulus already encoded (`BridgeJSON.stimulus`) at `now`.
    @discardableResult
    func receive(json: String, now: TimeInterval) -> Bool {
        catav_receive(cat, json, now)
    }

    // MARK: - Configuration

    /// False, and nothing changed, if the core refuses it.
    func setConfig(_ config: BrainConfig) -> Bool {
        guard let json = BridgeJSON.config(config) else { return false }
        return catav_set_config(cat, json)
    }

    @discardableResult
    func setTheme(_ theme: CatTheme) -> Bool {
        guard let json = BridgeJSON.string(theme) else { return false }
        return catav_set_theme(cat, json)
    }

    @discardableResult
    func setLabels(_ labels: [KeyCode: String]) -> Bool {
        guard let json = BridgeJSON.labels(labels) else { return false }
        return catav_set_labels(cat, json)
    }

    /// The brain's keyboard and the renderer's both.
    func setPhysicalLayout(_ layout: PhysicalLayout) {
        let code: UInt8 = switch layout {
        case .ansi: 0
        case .iso: 1
        case .jis: 2
        }
        catav_set_physical_layout(cat, code)
    }

    /// The view's width in points (key labels fade on small cats).
    func setWidth(_ pt: CGFloat) { catav_set_width(cat, Double(pt)) }

    // MARK: - Switches

    /// Pausing also drops the pop-ups: read `layerOps()` right after to flush their layers.
    func setPaused(_ on: Bool) { catav_set_paused(cat, on) }
    func setShowPopups(_ on: Bool) { catav_set_show_popups(cat, on) }
    func setReduceMotion(_ on: Bool) { catav_set_reduce_motion(cat, on) }
    func setBedtime(_ on: Bool) { catav_set_bedtime(cat, on) }
    func setGrabbable(_ on: Bool) { catav_set_grabbable(cat, on) }

    // MARK: - Read-outs and helpers

    /// The current mode's name.
    var mode: String { BridgeJSON.take(catav_cat_mode(cat)) ?? "" }

    /// `seconds` of the cat's time at once, in steps of 1 / `fps`, each drawn (portraits); more than
    /// 10 000 steps are refused. Read `layerOps()` next.
    func advance(by seconds: TimeInterval, fps: Double) { catav_advance(cat, seconds, fps) }

    // MARK: - Previews

    /// Runs the scene's skip, unshown. Once, before the preview is shown.
    func previewStart() { catav_preview_start(cat) }

    /// The person's options for the preview's sandbox. False, and nothing changed, if the core
    /// refuses them or this is a live cat.
    @discardableResult
    func setPreviewOptions(_ options: ModuleSettings) -> Bool {
        guard let json = BridgeJSON.string(options) else { return false }
        return catav_preview_set_options(cat, json)
    }

    /// Whether the scene has shown everything it shows (false for a live cat).
    var previewIsDone: Bool { catav_preview_is_done(cat) }
}

extension CatavKeyEvent {
    /// `e` without its characters (they cross apart, for the one call that reads them).
    init(_ e: KeyEvent) {
        let (kind, flagsDown): (UInt8, Bool) = switch e.kind {
        case .down: (0, false)
        case .up: (1, false)
        case .flagsChanged(let isDown): (2, isDown)
        }
        self.init(kind: kind, flags_down: flagsDown, code: e.code, is_repeat: e.isRepeat, modifiers: e.modifiers.rawValue)
    }
}

/// The JSON the core takes, as the contract shapes it: compact, keys sorted.
enum BridgeJSON {
    /// `Config`: `{"settings":Settings,"mirroringPaused":bool}`. Sleep's delay is one of the
    /// settings (`BrainConfig.sleepDelay`), so `sleepDelay` is left out.
    struct Config: Encodable {
        let settings: ModuleSettings
        let mirroringPaused: Bool

        init(_ config: BrainConfig) {
            settings = config.modules
            mirroringPaused = config.mirroringPaused
        }
    }

    /// The contract's tag around a stimulus's fields.
    private struct Tagged: Encodable {
        let stimulus: any Stimulus

        private enum CodingKeys: String, CodingKey { case type }

        func encode(to encoder: any Encoder) throws {
            var c = encoder.container(keyedBy: CodingKeys.self)
            try c.encode(Swift.type(of: stimulus).type, forKey: .type)
            // The fields go in the same object (an encoder hands out one keyed container per value).
            try stimulus.encode(to: encoder)
        }
    }

    /// `value` as JSON text; nil if it can't be (a number that isn't finite).
    static func string(_ value: some Encodable) -> String? {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        guard let data = try? encoder.encode(value) else { return nil }
        return String(decoding: data, as: UTF8.self)
    }

    /// A stimulus as `{"type":"<name>", …its fields}`.
    static func stimulus(_ stimulus: any Stimulus) -> String? { string(Tagged(stimulus: stimulus)) }

    static func config(_ config: BrainConfig) -> String? { string(Config(config)) }

    /// Key labels as `{"<key code>":"label"}`, each code in decimal.
    static func labels(_ labels: [KeyCode: String]) -> String? {
        string(Dictionary(uniqueKeysWithValues: labels.map { (String($0.key), $0.value) }))
    }

    static func layoutName(_ layout: PhysicalLayout) -> String {
        switch layout {
        case .ansi: "ansi"
        case .iso: "iso"
        case .jis: "jis"
        }
    }

    /// An owned string from the core, copied and freed; nil for NULL.
    static func take(_ s: UnsafeMutablePointer<CChar>?) -> String? {
        guard let s else { return nil }
        defer { catav_string_free(s) }
        return String(cString: s)
    }

    /// An owned JSON string from the core, decoded and freed; nil for NULL or JSON that isn't a `T`.
    static func decode<T: Decodable>(_ s: UnsafeMutablePointer<CChar>?) -> T? {
        guard let text = take(s) else { return nil }
        return try? JSONDecoder().decode(T.self, from: Data(text.utf8))
    }
}
