import CCatav
import CoreGraphics
import Foundation

// The one Swift file over the Rust core's C ABI (`rust/catav-ffi/include/catav.h`; the contract is
// the phase 3a plan's "Bridge contracts"). Everything else in MacShell goes through here:
// - a live cat is a `RustCat`, which owns its `CatavCat*` and frees it in `deinit`. It is used
//   from the main thread only (its owner, `CatView`, is main-actor isolated, and `RustCat` isn't
//   `Sendable`, so it can't leave);
// - cold-path values (setup, config, theme, labels, stimuli) cross as JSON (`BridgeJSON`),
//   hot-path ones (keys, the pointer, the step, the layer ops) as C values;
// - an owned string from the core is copied and freed with `catav_string_free`; the op bytes are
//   lent, valid until the next call on the same cat.
//
// Privacy: typed characters are passed only inside `handle(_:now:)`; nothing here logs a key,
// a label or an op.

/// A live cat in the Rust core: its session, renderer and layer diff behind one handle.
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
        let event: CatavKeyEvent
        switch e.kind {
        case .down:
            event = CatavKeyEvent(kind: 0, flags_down: false, code: e.code, is_repeat: e.isRepeat, modifiers: e.modifiers.rawValue)
        case .up:
            event = CatavKeyEvent(kind: 1, flags_down: false, code: e.code, is_repeat: e.isRepeat, modifiers: e.modifiers.rawValue)
        case .flagsChanged(let isDown):
            event = CatavKeyEvent(kind: 2, flags_down: isDown, code: e.code, is_repeat: e.isRepeat, modifiers: e.modifiers.rawValue)
        }
        e.characters.withCString { catav_handle_key(cat, event, $0, now) }
    }

    /// A stimulus at `now`. False, and nothing sent, if it can't be encoded (a number that isn't
    /// finite) or the core refuses it (an unknown activity, a date that isn't one).
    @discardableResult
    func receive(_ stimulus: any Stimulus, now: TimeInterval) -> Bool {
        guard let json = BridgeJSON.stimulus(stimulus) else { return false }
        return catav_receive(cat, json, now)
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

    // MARK: - Read-outs

    /// The current mode's name.
    var mode: String { BridgeJSON.take(catav_cat_mode(cat)) ?? "" }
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
}
