import AppKit
import QuartzCore

/// The Mac's Core Animation backend: applies the Rust core's layer op stream to a `CALayer`
/// tree. Each displayed frame the shell steps the cat (`catav_step`), reads the ops that bring
/// the tree to its drawing (`catav_layer_ops`) and applies them here.
///
/// The stream is the phase 3a plan's "Op stream" contract, written by `catav_draw::layer_ops`,
/// whose `OpTree` is the reference executor this one reproduces on real layers:
/// - a format-version byte (1), then ops, each `[code u8][handle u32][payload]`, little-endian,
///   the last one `EndFrame`. An unchanged frame is an empty stream;
/// - handle 0 is the caller's canvas, which takes only `Children`; the others are created by
///   `Create` and dropped by `Remove`;
/// - a group is a `CALayer`, a shape a `CAShapeLayer`, a gradient a `CAGradientLayer` and a
///   text run a `CATextLayer`. A group's mask is a container group whose sublayers are the
///   mask's layers. Each layer is as `LayerKit` makes a part: canvas-sized, anchored at the
///   canvas origin, without implicit animations, at the executor's `contentsScale`;
/// - `Animate` (13), sent with a group's `Create`, adds a `CAAnimationGroup` the render server
///   runs on its own (the Zzz): `began` f64 on the session's clock, duration f64, ease u8
///   (0 linear, 1 easeOut), n u32 × (key f32, `a b c d tx ty` f32) for `transform` and
///   m u32 × (key f32, opacity f32) for `opacity`. The layer's own transform and opacity stay
///   the model values, shown outside the animation.
///
/// A stream is applied whole or not at all: it is decoded and checked against the layers held
/// before any layer changes, so an unknown version or a malformed stream returns false and
/// leaves the tree as it was. The shell then resyncs: `reset()`, then `catav_layer_resync`,
/// whose next stream creates every layer again.
///
/// Pop-up text is typed characters: nothing here logs a stream, an op or a string.
@MainActor
public final class LayerExecutor {
    /// The display list's canvas in its own units: 200 × 172, y down (`CatLayout.standard`).
    public nonisolated static let canvasBounds = CGRect(x: 0, y: 0, width: 200, height: 172)

    /// A canvas for an executor: a group over `canvasBounds`, anchored at its origin, as
    /// `CatRenderer`'s is. `place(canvas:in:)` puts it in its host layer.
    public static func makeCanvas() -> CALayer {
        LayerKit.group(canvasBounds.size)
    }

    /// Places `canvas` in the layer that holds it, whose bounds are `bounds`, scaled to its width
    /// (k = width / 200), as `CatRenderer.layout(bounds:scale:)` does. The layers' scale is
    /// `setContentsScale(backing × k)`.
    public static func place(canvas: CALayer, in bounds: CGRect) {
        let k = bounds.width / canvasBounds.width
        // Canvas is y-down; flip it into the (y-up) layer space here so on-screen and
        // offscreen rendering agree. Text layers counter-flip themselves (LayerKit.upright).
        canvas.position = CGPoint(x: 0, y: bounds.height)
        canvas.transform = CATransform3DMakeScale(k, -k, 1)
    }

    private let canvas: CALayer
    /// Every layer by its handle, the canvas (0) included.
    private var layers: [UInt32: Held]
    /// Every layer's `contentsScale`.
    private var scale: CGFloat
    private var colors: [Color: CGColor] = [:]
    private var fonts: [FontKey: NSFont] = [:]

    /// The key an `Animate` op's animation is added under.
    public nonisolated static let animationKey = "animation"
    /// The canvas's handle in the stream.
    private static let canvasHandle: UInt32 = 0
    /// The caches are dropped when they reach these sizes (the cat uses far fewer, but colors
    /// that animate could add up over a long session).
    private static let colorCacheLimit = 512
    private static let fontCacheLimit = 64

    /// An executor over `canvas`, which it fills through handle 0: the canvas's sublayers are the
    /// stream's. Its layers start at the canvas's `contentsScale`.
    public init(canvas: CALayer) {
        self.canvas = canvas
        layers = [Self.canvasHandle: Held(layer: canvas, kind: .group)]
        scale = canvas.contentsScale
    }

    /// The layers held, the canvas not counted.
    public var layerCount: Int { layers.count - 1 }

    /// Applies one frame's stream, in one transaction with actions disabled. True when it did,
    /// as for an empty stream (an unchanged frame). False, with nothing changed, for an unknown
    /// format version or a malformed stream: one that ends early or runs on after `EndFrame`, an
    /// unknown op or value, a float that isn't finite, a negative size, an animation that doesn't
    /// last or whose key times don't ascend within 0 … 1, or an op `OpTree` refuses (an unknown
    /// or reused handle, an op the layer's kind doesn't take, the canvas anywhere but as the
    /// parent in `Children`), or a list holding a layer twice.
    ///
    /// `now` is the session's time of the frame the stream draws (its frame info's `now`): an
    /// animation that began at `began` on that clock starts `now − began` seconds before this
    /// call on the media clock, so one made again after a resync goes on where it was. Without it
    /// (a snapshot, which `render(in:)` draws from the model values) an animation starts now.
    public func apply(_ stream: UnsafeRawBufferPointer, now: TimeInterval? = nil) -> Bool {
        guard !stream.isEmpty else { return true }
        guard let ops = try? Reader.decode(stream), check(ops) else { return false }
        let clock = FrameClock(media: CACurrentMediaTime(), session: now)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for op in ops {
            perform(op, clock)
        }
        CATransaction.commit()
        return true
    }

    /// Sets the `contentsScale` of every layer held, masks and their layers included, the canvas
    /// too, and of every layer created from now on: the display's backing scale × k, so a move
    /// between 2× and 1× screens, or a change of size, keeps every layer sharp.
    public func setContentsScale(_ s: CGFloat) {
        guard s.isFinite, s > 0 else { return }
        scale = s
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for held in layers.values {
            held.layer.contentsScale = s
        }
        CATransaction.commit()
    }

    /// Drops every layer but the canvas, left empty: what the stream after a resync
    /// (`catav_layer_resync`) assumes.
    public func reset() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        canvas.sublayers = nil
        CATransaction.commit()
        layers = [Self.canvasHandle: Held(layer: canvas, kind: .group)]
    }

    /// The frame `stream` draws, applied to a fresh tree, as an image `scale` pixels a point:
    /// drawn with `render(in:)` exactly as CatKit's `CatView.snapshot(scale:)` does, into an sRGB
    /// premultiplied bitmap of ⌊W·scale⌋ × ⌊H·scale⌋ pixels. `canvasSize` is the view's size in
    /// points (W × H): the canvas is scaled to its width and placed as `place(canvas:in:)` does,
    /// so the frame is bottom-aligned and a fractional height cuts off the top. Nil for a
    /// malformed stream, or a bitmap under a pixel or 32 768 pixels or more across.
    public static func snapshot(canvasSize: CGSize, scale: CGFloat, stream: Data) -> CGImage? {
        let pw = canvasSize.width * scale, ph = canvasSize.height * scale
        guard pw.isFinite, ph.isFinite, pw < 32768, ph < 32768 else { return nil }
        let w = Int(pw), h = Int(ph)
        guard w > 0, h > 0, let space = CGColorSpace(name: CGColorSpace.sRGB),
              let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        let bounds = CGRect(origin: .zero, size: canvasSize)
        let root = CALayer()
        root.actions = LayerKit.noActions
        root.frame = bounds
        let canvas = makeCanvas()
        root.addSublayer(canvas)
        place(canvas: canvas, in: bounds)
        let executor = LayerExecutor(canvas: canvas)
        executor.setContentsScale(scale * bounds.width / canvasBounds.width)
        guard stream.withUnsafeBytes({ executor.apply($0) }) else { return nil }
        ctx.scaleBy(x: scale, y: scale)
        root.render(in: ctx)
        return ctx.makeImage()
    }

    // MARK: - Checking

    /// Whether every op applies, in order, over the layers held: `Create` takes a free handle,
    /// and every other op names a layer that exists then (held, or created earlier in the
    /// stream and not removed since) and is of the kind the op takes:
    /// - `Children`: a group, the canvas included; its children exist, aren't the canvas, and
    ///   none is listed twice;
    /// - `Mask`: a group; its container is a group, or 0 for none;
    /// - `Transform`, `Opacity`, `Shadow`, `Animate`: a group; `Path`, `Fill`, `Stroke`: a
    ///   shape; `Gradient`: a gradient; `Text`: a text layer;
    /// - the canvas takes nothing but `Children`, and is never a child or a container.
    private func check(_ ops: [Op]) -> Bool {
        /// This stream's creates and removes so far, over the layers held.
        var changed: [UInt32: Slot] = [:]
        func kind(_ h: UInt32) -> Kind? {
            switch changed[h] {
            case let .created(k)?: k
            case .removed?: nil
            case nil: layers[h]?.kind
            }
        }
        /// A layer of `want` that isn't the canvas.
        func part(_ h: UInt32, _ want: Kind) -> Bool {
            h != Self.canvasHandle && kind(h) == want
        }
        for op in ops {
            switch op {
            case .endFrame:
                continue
            case let .create(h, k):
                guard kind(h) == nil else { return false }
                changed[h] = .created(k)
            case let .remove(h):
                guard h != Self.canvasHandle, kind(h) != nil else { return false }
                changed[h] = .removed
            case let .children(h, children):
                guard kind(h) == .group else { return false }
                var seen = Set<UInt32>(minimumCapacity: children.count)
                for c in children {
                    guard c != Self.canvasHandle, kind(c) != nil, seen.insert(c).inserted else { return false }
                }
            case let .mask(h, container):
                guard part(h, .group), container == 0 || part(container, .group) else { return false }
            case .transform(let h, _), .opacity(let h, _), .shadow(let h, _), .animate(let h, _):
                guard part(h, .group) else { return false }
            case .path(let h, _), .fill(let h, _), .stroke(let h, _):
                guard part(h, .shape) else { return false }
            case .gradient(let h, _):
                guard part(h, .gradient) else { return false }
            case .text(let h, _):
                guard part(h, .text) else { return false }
            }
        }
        return true
    }

    // MARK: - Applying

    /// One checked op, applied at `clock`.
    private func perform(_ op: Op, _ clock: FrameClock) {
        switch op {
        case .endFrame:
            break
        case let .create(h, kind):
            layers[h] = Held(layer: make(kind), kind: kind)
        case let .remove(h):
            layers.removeValue(forKey: h)?.layer.removeFromSuperlayer()
        case let .children(h, children):
            layer(h)?.sublayers = children.isEmpty ? nil : children.compactMap { layer($0) }
        case let .mask(h, container):
            layer(h)?.mask = container == 0 ? nil : layer(container)
        case let .transform(h, t):
            layer(h)?.setAffineTransform(t)
        case let .opacity(h, o):
            layer(h)?.opacity = o
        case let .path(h, path):
            (layer(h) as? CAShapeLayer)?.path = path
        case let .fill(h, color):
            (layer(h) as? CAShapeLayer)?.fillColor = color.map(cgColor)
        case let .stroke(h, stroke):
            guard let shape = layer(h) as? CAShapeLayer else { return }
            shape.strokeColor = stroke.map { cgColor($0.color) }
            shape.lineWidth = CGFloat(stroke?.width ?? 0)
            let dash = stroke?.dash ?? []
            shape.lineDashPattern = dash.isEmpty ? nil : dash.map { NSNumber(value: $0) }
        case let .gradient(h, g):
            guard let gradient = layer(h) as? CAGradientLayer else { return }
            gradient.bounds = CGRect(origin: .zero, size: g.frame.size)
            gradient.position = g.frame.origin
            gradient.startPoint = g.start
            gradient.endPoint = g.end
            gradient.colors = g.stops.map { cgColor($0.color) }
            gradient.locations = g.stops.map { NSNumber(value: $0.location) }
        case let .shadow(h, shadow):
            guard let l = layer(h) else { return }
            if let shadow {
                l.shadowColor = cgColor(shadow.color)
                l.shadowOpacity = shadow.opacity
                l.shadowRadius = CGFloat(shadow.radius)
                l.shadowOffset = shadow.offset
                l.shadowPath = shadow.path
            } else {
                l.shadowOpacity = 0
                l.shadowPath = nil
            }
        case let .text(h, run):
            guard let text = layer(h) as? CATextLayer else { return }
            text.string = run.string
            text.font = font(rounded: run.rounded, size: run.size, weight: run.weight)
            text.fontSize = CGFloat(run.size)
            text.foregroundColor = cgColor(run.color)
            text.alignmentMode = run.align
            if run.upright {
                LayerKit.upright(text, frame: run.frame)
            } else {
                text.anchorPoint = .zero
                text.transform = CATransform3DIdentity
                text.bounds = CGRect(origin: .zero, size: run.frame.size)
                text.position = run.frame.origin
            }
        case let .animate(h, animation):
            layer(h)?.add(Self.caAnimation(animation, beginTime: clock.start(of: animation)), forKey: Self.animationKey)
        }
    }

    /// `a` as Core Animation runs it, from `beginTime` on the media clock, as `CatRenderer.spawnZ`
    /// builds the Zzz's: a group of keyframed `transform` and `opacity`, each over the whole
    /// group and linear between its keys, under easeOut when `a` eases. An empty key list
    /// animates nothing.
    ///
    /// Past its end it has no effect (`fillMode` `.removed`): the layer shows its model values,
    /// for a Z its spawn pose at opacity 0, invisible. It stays on the layer for the layer's life
    /// (`isRemovedOnCompletion` false), as `OpTree` keeps it: the core removes a Z's layer at the
    /// first frame after its animation ends, so the layer's lifetime is the stream's, as
    /// `spawnZ`'s completion block made it. Kept, it also survives a commit while the layer is in
    /// no window: Core Animation ends at once the removable animations of a layer it can't render.
    private static func caAnimation(_ a: Animation, beginTime: CFTimeInterval) -> CAAnimationGroup {
        var parts: [CAAnimation] = []
        if !a.transformKeys.isEmpty {
            let move = CAKeyframeAnimation(keyPath: "transform")
            move.values = a.transformKeys.map { NSValue(caTransform3D: CATransform3DMakeAffineTransform($0.transform)) }
            move.keyTimes = a.transformKeys.map { NSNumber(value: $0.key) }
            parts.append(move)
        }
        if !a.opacityKeys.isEmpty {
            let fade = CAKeyframeAnimation(keyPath: "opacity")
            fade.values = a.opacityKeys.map { NSNumber(value: $0.opacity) }
            fade.keyTimes = a.opacityKeys.map { NSNumber(value: $0.key) }
            parts.append(fade)
        }
        for part in parts {
            part.duration = a.duration
        }
        let group = CAAnimationGroup()
        group.animations = parts
        group.duration = a.duration
        group.timingFunction = a.easeOut ? CAMediaTimingFunction(name: .easeOut) : nil
        group.beginTime = beginTime
        group.fillMode = .removed
        group.isRemovedOnCompletion = false
        return group
    }

    private func layer(_ h: UInt32) -> CALayer? {
        layers[h]?.layer
    }

    /// A new layer of `kind`, as `LayerKit` makes a part.
    private func make(_ kind: Kind) -> CALayer {
        let l: CALayer
        switch kind {
        case .group:
            l = CALayer()
        case .shape:
            // As LayerKit.shape leaves it: nothing filled or stroked yet, round caps and joins.
            let s = CAShapeLayer()
            s.fillColor = nil
            s.strokeColor = nil
            s.lineWidth = 0
            s.lineCap = .round
            s.lineJoin = .round
            l = s
        case .gradient:
            l = CAGradientLayer()
        case .text:
            let t = CATextLayer()
            t.truncationMode = .none
            l = t
        }
        LayerKit.configure(l, canvas.bounds.size)
        l.contentsScale = scale
        return l
    }

    /// A straight-alpha sRGB color as a `CGColor`, cached.
    private func cgColor(_ c: Color) -> CGColor {
        if let cached = colors[c] { return cached }
        if colors.count >= Self.colorCacheLimit { colors.removeAll(keepingCapacity: true) }
        let made = CGColor(srgbRed: CGFloat(c.r), green: CGFloat(c.g), blue: CGFloat(c.b), alpha: CGFloat(c.a))
        colors[c] = made
        return made
    }

    /// The system font, or SF Rounded, at `size` points and `weight` (an `NSFont.Weight`), cached.
    private func font(rounded: Bool, size: Float, weight: Float) -> NSFont {
        let key = FontKey(rounded: rounded, size: size, weight: weight)
        if let cached = fonts[key] { return cached }
        if fonts.count >= Self.fontCacheLimit { fonts.removeAll(keepingCapacity: true) }
        let s = CGFloat(size), w = NSFont.Weight(CGFloat(weight))
        let made = rounded ? LayerKit.roundedFont(size: s, weight: w) : NSFont.systemFont(ofSize: s, weight: w)
        fonts[key] = made
        return made
    }
}

// MARK: - The stream

/// What a handle stands for (the stream's layer kinds, by their bytes).
private enum Kind: UInt8 {
    case group = 0, shape, gradient, text
}

/// One `apply`'s time: the media clock when it began, and the session's time of the frame it
/// draws (none for a snapshot).
private struct FrameClock {
    var media: CFTimeInterval
    var session: TimeInterval?

    /// Where an animation that began at `a.began` on the session's clock starts on the media
    /// clock: `now − began` seconds ago, or now without the session's time.
    func start(of a: Animation) -> CFTimeInterval {
        guard let session else { return media }
        let age = session - a.began
        return age.isFinite ? media - age : media
    }
}

/// A layer held, and its kind.
private struct Held {
    let layer: CALayer
    let kind: Kind
}

/// A handle created or removed earlier in the stream being checked.
private enum Slot {
    case created(Kind)
    case removed
}

/// Straight-alpha sRGB components, as the display list's `RGBA`.
private struct Color: Hashable {
    var r, g, b, a: Float
}

private struct FontKey: Hashable {
    var rounded: Bool
    var size: Float
    var weight: Float
}

private struct Stroke {
    var width: Float
    var color: Color
    /// `lineDashPattern`, empty for a solid line.
    var dash: [Float]
}

private struct Gradient {
    /// In the unit space of `frame`, the layer's frame.
    var start: CGPoint
    var end: CGPoint
    var stops: [(color: Color, location: Float)]
    var frame: CGRect
}

private struct Shadow {
    var color: Color
    var opacity: Float
    var radius: Float
    var offset: CGSize
    /// None: the shadow comes from the layer's content.
    var path: CGPath?
}

/// A text run. Its string is typed text for a pop-up: never logged.
private struct TextRun {
    var string: String
    var rounded: Bool
    var size: Float
    var weight: Float
    var color: Color
    var frame: CGRect
    var align: CATextLayerAlignmentMode
    var upright: Bool
}

/// A Core Animation animation (`Animate`): `began` on the session's clock, `duration` seconds, and
/// key times ascending within 0 … 1.
private struct Animation {
    var began: Double
    var duration: Double
    var easeOut: Bool
    var transformKeys: [(key: Float, transform: CGAffineTransform)]
    var opacityKeys: [(key: Float, opacity: Float)]
}

/// One decoded op (the contract's codes 0–13).
private enum Op {
    case endFrame
    case create(UInt32, Kind)
    case remove(UInt32)
    case children(UInt32, [UInt32])
    case mask(UInt32, UInt32)
    case transform(UInt32, CGAffineTransform)
    case opacity(UInt32, Float)
    case path(UInt32, CGPath)
    case fill(UInt32, Color?)
    case stroke(UInt32, Stroke?)
    case gradient(UInt32, Gradient)
    case shadow(UInt32, Shadow?)
    case text(UInt32, TextRun)
    case animate(UInt32, Animation)
}

/// The stream's decoder, as `catav_draw::layer_ops::decode` reads it, and stricter where a value
/// would reach Core Animation: every float is finite and every frame's size non-negative.
private struct Reader {
    struct Malformed: Error {}

    /// The first byte of every non-empty stream.
    static let formatVersion: UInt8 = 1

    let bytes: UnsafeRawBufferPointer
    var at = 0

    /// One frame's ops, `EndFrame` last, from a non-empty stream.
    static func decode(_ bytes: UnsafeRawBufferPointer) throws(Malformed) -> [Op] {
        var r = Reader(bytes: bytes)
        guard try r.u8() == formatVersion else { throw Malformed() }
        var ops: [Op] = []
        while true {
            let op = try r.op()
            ops.append(op)
            if case .endFrame = op { break }
        }
        guard r.at == bytes.count else { throw Malformed() }
        return ops
    }

    var left: Int { bytes.count - at }

    mutating func u8() throws(Malformed) -> UInt8 {
        guard left >= 1 else { throw Malformed() }
        defer { at += 1 }
        return bytes[at]
    }

    mutating func u32() throws(Malformed) -> UInt32 {
        guard left >= 4 else { throw Malformed() }
        defer { at += 4 }
        return UInt32(littleEndian: bytes.loadUnaligned(fromByteOffset: at, as: UInt32.self))
    }

    mutating func f32() throws(Malformed) -> Float {
        let v = Float(bitPattern: try u32())
        guard v.isFinite else { throw Malformed() }
        return v
    }

    mutating func cg() throws(Malformed) -> CGFloat {
        CGFloat(try f32())
    }

    mutating func f64() throws(Malformed) -> Double {
        guard left >= 8 else { throw Malformed() }
        defer { at += 8 }
        let v = Double(bitPattern: UInt64(littleEndian: bytes.loadUnaligned(fromByteOffset: at, as: UInt64.self)))
        guard v.isFinite else { throw Malformed() }
        return v
    }

    /// `a b c d tx ty`.
    mutating func affine() throws(Malformed) -> CGAffineTransform {
        let a = try cg(), b = try cg(), c = try cg(), d = try cg(), tx = try cg(), ty = try cg()
        return CGAffineTransform(a: a, b: b, c: c, d: d, tx: tx, ty: ty)
    }

    /// An animation's key time: within 0 … 1 and not before `last`, the one before it.
    mutating func key(after last: Float) throws(Malformed) -> Float {
        let k = try f32()
        guard k >= last, k <= 1 else { throw Malformed() }
        return k
    }

    /// A flag byte: 0 or 1.
    mutating func flag() throws(Malformed) -> Bool {
        switch try u8() {
        case 0: false
        case 1: true
        default: throw Malformed()
        }
    }

    /// A count of items at least `size` bytes each, checked against what's left.
    mutating func count(_ size: Int) throws(Malformed) -> Int {
        let n = Int(try u32())
        guard n <= left / size else { throw Malformed() }
        return n
    }

    mutating func point() throws(Malformed) -> CGPoint {
        let x = try cg()
        return CGPoint(x: x, y: try cg())
    }

    mutating func color() throws(Malformed) -> Color {
        let r = try f32(), g = try f32(), b = try f32()
        return Color(r: r, g: g, b: b, a: try f32())
    }

    /// A standardized rect: `x y width height`, the size non-negative.
    mutating func rect() throws(Malformed) -> CGRect {
        let x = try cg(), y = try cg(), w = try cg(), h = try cg()
        guard w >= 0, h >= 0 else { throw Malformed() }
        return CGRect(x: x, y: y, width: w, height: h)
    }

    /// Segments, each a tag (0 move, 1 line, 2 quad, 3 cubic, 4 close) and its points.
    mutating func path() throws(Malformed) -> CGPath {
        let n = try count(1)
        let path = CGMutablePath()
        for _ in 0..<n {
            switch try u8() {
            case 0:
                path.move(to: try point())
            case 1:
                path.addLine(to: try point())
            case 2:
                let control = try point()
                path.addQuadCurve(to: try point(), control: control)
            case 3:
                let c1 = try point(), c2 = try point()
                path.addCurve(to: try point(), control1: c1, control2: c2)
            case 4:
                path.closeSubpath()
            default:
                throw Malformed()
            }
        }
        return path
    }

    mutating func op() throws(Malformed) -> Op {
        let code = try u8()
        let h = try u32()
        switch code {
        case 0:
            return .endFrame
        case 1:
            guard let kind = Kind(rawValue: try u8()) else { throw Malformed() }
            return .create(h, kind)
        case 2:
            return .remove(h)
        case 3:
            let n = try count(4)
            var children: [UInt32] = []
            children.reserveCapacity(n)
            for _ in 0..<n {
                children.append(try u32())
            }
            return .children(h, children)
        case 4:
            return .mask(h, try u32())
        case 5:
            return .transform(h, try affine())
        case 6:
            return .opacity(h, try f32())
        case 7:
            return .path(h, try path())
        case 8:
            return .fill(h, try flag() ? try color() : nil)
        case 9:
            guard try flag() else { return .stroke(h, nil) }
            let width = try f32(), color = try color()
            let n = try count(4)
            var dash: [Float] = []
            dash.reserveCapacity(n)
            for _ in 0..<n {
                dash.append(try f32())
            }
            return .stroke(h, Stroke(width: width, color: color, dash: dash))
        case 10:
            let start = try point(), end = try point()
            let n = try count(20)
            var stops: [(color: Color, location: Float)] = []
            stops.reserveCapacity(n)
            for _ in 0..<n {
                let color = try color()
                stops.append((color, try f32()))
            }
            return .gradient(h, Gradient(start: start, end: end, stops: stops, frame: try rect()))
        case 11:
            guard try flag() else { return .shadow(h, nil) }
            let color = try color(), opacity = try f32(), radius = try f32()
            let offset = CGSize(width: try cg(), height: try cg())
            let path = try flag() ? try path() : nil
            return .shadow(h, Shadow(color: color, opacity: opacity, radius: radius, offset: offset, path: path))
        case 12:
            let n = try count(1)
            let utf8 = UnsafeRawBufferPointer(rebasing: bytes[at..<(at + n)])
            at += n
            guard let string = String(validating: utf8, as: UTF8.self) else { throw Malformed() }
            let rounded: Bool
            switch try u8() {
            case 0: rounded = false
            case 1: rounded = true
            default: throw Malformed()
            }
            let size = try f32(), weight = try f32(), color = try color(), frame = try rect()
            let align: CATextLayerAlignmentMode
            switch try u8() {
            case 0: align = .left
            case 1: align = .center
            case 2: align = .right
            default: throw Malformed()
            }
            let run = TextRun(string: string, rounded: rounded, size: size, weight: weight, color: color,
                              frame: frame, align: align, upright: try flag())
            return .text(h, run)
        case 13:
            let began = try f64(), duration = try f64()
            guard duration > 0 else { throw Malformed() }
            let easeOut = try flag()
            let n = try count(28)
            var transformKeys: [(key: Float, transform: CGAffineTransform)] = []
            transformKeys.reserveCapacity(n)
            var last: Float = 0
            for _ in 0..<n {
                last = try key(after: last)
                transformKeys.append((last, try affine()))
            }
            let m = try count(8)
            var opacityKeys: [(key: Float, opacity: Float)] = []
            opacityKeys.reserveCapacity(m)
            last = 0
            for _ in 0..<m {
                last = try key(after: last)
                opacityKeys.append((last, try f32()))
            }
            return .animate(h, Animation(began: began, duration: duration, easeOut: easeOut,
                                         transformKeys: transformKeys, opacityKeys: opacityKeys))
        default:
            throw Malformed()
        }
    }
}
