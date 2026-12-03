import AppKit
import CCatav
import MacShell
import QuartzCore
import Testing

@MainActor
@Suite struct LayerExecutorTests {
    let canvas: CALayer
    let executor: LayerExecutor

    init() {
        canvas = LayerExecutor.makeCanvas()
        executor = LayerExecutor(canvas: canvas)
    }

    func apply(_ bytes: [UInt8]) -> Bool {
        bytes.withUnsafeBytes { executor.apply($0) }
    }

    // MARK: - Each op

    @Test func createsEachKind() throws {
        #expect(apply(Stream().create(1, .group).create(2, .shape).create(3, .gradient).create(4, .text)
            .children(1, [2, 3, 4]).children(0, [1]).end()))
        #expect(executor.layerCount == 4)
        #expect(canvas.sublayers?.count == 1)
        let group = try #require(canvas.sublayers?.first)
        #expect(type(of: group) == CALayer.self)
        let parts = try #require(group.sublayers)
        #expect(parts.count == 3)
        let shape = try #require(parts[0] as? CAShapeLayer)
        #expect(parts[1] is CAGradientLayer)
        #expect(parts[2] is CATextLayer)
        // As LayerKit.configure and LayerKit.shape leave a part: canvas-sized, anchored at the
        // canvas origin, no implicit animations, round caps and joins, nothing filled yet.
        for l in [group] + parts {
            #expect(l.anchorPoint == .zero)
            #expect(l.frame == LayerExecutor.canvasBounds)
            #expect(l.actions?["transform"] is NSNull)
            #expect(l.actions?["sublayers"] is NSNull)
        }
        #expect(shape.fillColor == nil)
        #expect(shape.strokeColor == nil)
        #expect(shape.lineCap == .round)
        #expect(shape.lineJoin == .round)

        // A live cat's first frame has every kind, and every layer held is in the tree.
        let cat = try LiveCat()
        let liveCanvas = LayerExecutor.makeCanvas()
        let live = LayerExecutor(canvas: liveCanvas)
        #expect(cat.frame(at: 0).withUnsafeBytes { live.apply($0) })
        let layers = tree(liveCanvas)
        #expect(layers.contains { type(of: $0) == CALayer.self && $0 !== liveCanvas })
        #expect(layers.contains { $0 is CAShapeLayer })
        #expect(layers.contains { $0 is CAGradientLayer })
        #expect(layers.contains { $0 is CATextLayer })
        #expect(live.layerCount == layers.count - 1)
    }

    @Test func removeDropsTheLayerAndItsSubtree() throws {
        #expect(apply(Stream().create(1, .group).create(2, .group).create(3, .shape).create(4, .shape)
            .children(2, [3]).children(1, [2, 4]).children(0, [1]).end()))
        let outer = try #require(canvas.sublayers?.first)
        let inner = try #require(outer.sublayers?.first)
        let leaf = try #require(inner.sublayers?.first)
        // As the differ removes a subtree: every handle in it, then the parent's new list.
        #expect(apply(Stream().remove(3).remove(2).children(1, [4]).end()))
        #expect(executor.layerCount == 2)
        #expect(outer.sublayers?.count == 1)
        #expect(outer.sublayers?.first is CAShapeLayer)
        #expect(inner.superlayer == nil)
        #expect(leaf.superlayer == nil)
        // The handles are gone.
        #expect(!apply(Stream().opacity(2, 0.5).end()))
        #expect(!apply(Stream().fill(3, nil).end()))
        // A masked group goes with its mask: the container's layers, the container, the group.
        #expect(apply(Stream().create(7, .group).create(8, .group).create(9, .shape).children(8, [9]).mask(7, 8)
            .children(1, [4, 7]).end()))
        let masked = try #require(outer.sublayers?.last)
        let container = try #require(masked.mask)
        #expect(apply(Stream().remove(9).remove(8).remove(7).children(1, [4]).end()))
        #expect(executor.layerCount == 2)
        #expect(outer.sublayers?.count == 1)
        #expect(masked.superlayer == nil)
        #expect(container.sublayers?.isEmpty ?? true)

        // A live cat typing: its pop-up comes and goes, and every layer held is in the tree.
        let cat = try LiveCat()
        let liveCanvas = LayerExecutor.makeCanvas()
        let live = LayerExecutor(canvas: liveCanvas)
        var popup: CATextLayer?
        for i in 0...120 {
            let t = Double(i) / 30
            if i == 15 { cat.key(down: true, code: 0x26, "j", at: t) }
            if i == 18 { cat.key(down: false, code: 0x26, "", at: t) }
            #expect(cat.frame(at: t).withUnsafeBytes { live.apply($0) })
            #expect(live.layerCount == tree(liveCanvas).count - 1)
            popup = popup ?? tree(liveCanvas).compactMap { $0 as? CATextLayer }.first { $0.string as? String == "j" }
        }
        let shown = try #require(popup, "no pop-up for the key")
        #expect(shown.superlayer == nil, "the pop-up's text is still attached")
        #expect(!tree(liveCanvas).contains { ($0 as? CATextLayer)?.string as? String == "j" })
    }

    @Test func childrenReorders() throws {
        #expect(apply(Stream().create(1, .group).create(2, .shape).create(3, .shape).create(4, .shape)
            .children(1, [2, 3, 4]).children(0, [1]).end()))
        let group = try #require(canvas.sublayers?.first)
        let parts = try #require(group.sublayers)
        let (a, b, c) = (parts[0], parts[1], parts[2])
        #expect(apply(Stream().children(1, [4, 2, 3]).end()))
        #expect(group.sublayers?.map(ObjectIdentifier.init) == [c, a, b].map(ObjectIdentifier.init))
        // A list without a layer detaches it; only Remove drops its handle.
        #expect(apply(Stream().children(1, [3]).end()))
        #expect(group.sublayers?.map(ObjectIdentifier.init) == [ObjectIdentifier(b)])
        #expect(a.superlayer == nil)
        #expect(executor.layerCount == 4)
        // A layer moves to its new parent.
        #expect(apply(Stream().create(5, .group).children(5, [3]).children(1, [5]).end()))
        #expect(b.superlayer?.superlayer === group)
        #expect(apply(Stream().children(1, []).end()))
        #expect(group.sublayers?.isEmpty ?? true)
    }

    @Test func transformSetsAffineTransform() throws {
        let t = CGAffineTransform(a: 0.5, b: -0.25, c: 0.75, d: 2, tx: 12.5, ty: -3)
        #expect(apply(Stream().create(1, .group).transform(1, t).children(0, [1]).end()))
        let group = try #require(canvas.sublayers?.first)
        #expect(group.affineTransform() == t)
        #expect(apply(Stream().transform(1, .identity).end()))
        #expect(CATransform3DIsIdentity(group.transform))
        // A group's: not a shape's, nor the canvas's (the caller places it).
        #expect(!apply(Stream().create(2, .shape).transform(2, t).end()))
        #expect(!apply(Stream().transform(0, t).end()))
    }

    @Test func opacitySetsOpacity() throws {
        #expect(apply(Stream().create(1, .group).opacity(1, 0.375).children(0, [1]).end()))
        let group = try #require(canvas.sublayers?.first)
        #expect(group.opacity == 0.375)
        #expect(!apply(Stream().opacity(0, 0.5).end()))
    }

    @Test func pathSetsShapePath() throws {
        let segments: [Segment] = [.move(10, 20), .line(30, 40), .quad(50, 60, 70, 80), .cubic(1, 2, 3, 4, 5, 6), .close]
        #expect(apply(Stream().create(1, .shape).path(1, segments).children(0, [1]).end()))
        let shape = try #require(canvas.sublayers?.first as? CAShapeLayer)
        let expected = CGMutablePath()
        expected.move(to: CGPoint(x: 10, y: 20))
        expected.addLine(to: CGPoint(x: 30, y: 40))
        expected.addQuadCurve(to: CGPoint(x: 70, y: 80), control: CGPoint(x: 50, y: 60))
        expected.addCurve(to: CGPoint(x: 5, y: 6), control1: CGPoint(x: 1, y: 2), control2: CGPoint(x: 3, y: 4))
        expected.closeSubpath()
        #expect(shape.path == expected)
        #expect(apply(Stream().path(1, []).end()))
        #expect(shape.path?.isEmpty ?? true)
        #expect(!apply(Stream().create(2, .group).path(2, segments).end()))
    }

    @Test func fillNoneClearsFill() throws {
        #expect(apply(Stream().create(1, .shape).fill(1, [1, 0.5, 0, 0.25]).children(0, [1]).end()))
        let shape = try #require(canvas.sublayers?.first as? CAShapeLayer)
        #expect(shape.fillColor == CGColor(srgbRed: 1, green: 0.5, blue: 0, alpha: 0.25))
        #expect(apply(Stream().fill(1, nil).end()))
        #expect(shape.fillColor == nil)
    }

    @Test func strokeSetsWidthColorDash() throws {
        #expect(apply(Stream().create(1, .shape).stroke(1, width: 0.75, [0, 0, 0, 0.5], dash: [1.5, 0.5])
            .children(0, [1]).end()))
        let shape = try #require(canvas.sublayers?.first as? CAShapeLayer)
        #expect(shape.lineWidth == 0.75)
        #expect(shape.strokeColor == CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 0.5))
        #expect(shape.lineDashPattern?.map(\.doubleValue) == [1.5, 0.5])
        #expect(apply(Stream().stroke(1, width: 1, [1, 1, 1, 1]).end()))
        #expect(shape.lineDashPattern == nil)
        #expect(apply(Stream().noStroke(1).end()))
        #expect(shape.strokeColor == nil)
    }

    @Test func gradientSetsPointsLocationsColorsFrame() throws {
        let frame = CGRect(x: 10, y: 20, width: 30, height: 40)
        #expect(apply(Stream().create(1, .gradient)
            .gradient(1, start: (0.5, 0), end: (0.5, 1), stops: [([1, 0, 0, 1], 0), ([0, 0, 1, 0.5], 0.75)], frame: frame)
            .children(0, [1]).end()))
        let g = try #require(canvas.sublayers?.first as? CAGradientLayer)
        #expect(g.startPoint == CGPoint(x: 0.5, y: 0))
        #expect(g.endPoint == CGPoint(x: 0.5, y: 1))
        #expect(g.locations?.map(\.doubleValue) == [0, 0.75])
        #expect(colors(g.colors) == [CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1),
                                     CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 0.5)])
        #expect(g.frame == frame)
        #expect(!apply(Stream().create(2, .shape)
            .gradient(2, start: (0, 0), end: (1, 1), stops: [], frame: frame).end()))
    }

    @Test func shadowSetsShadowPath() throws {
        let rect: [Segment] = [.move(0, 0), .line(10, 0), .line(10, 5), .line(0, 5), .close]
        #expect(apply(Stream().create(1, .group)
            .shadow(1, color: [0, 0, 0, 1], opacity: 0.25, radius: 2, offset: (0, 1), path: rect)
            .children(0, [1]).end()))
        let g = try #require(canvas.sublayers?.first)
        #expect(g.shadowColor == CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1))
        #expect(g.shadowOpacity == 0.25)
        #expect(g.shadowRadius == 2)
        #expect(g.shadowOffset == CGSize(width: 0, height: 1))
        let expected = CGMutablePath()
        expected.move(to: .zero)
        expected.addLine(to: CGPoint(x: 10, y: 0))
        expected.addLine(to: CGPoint(x: 10, y: 5))
        expected.addLine(to: CGPoint(x: 0, y: 5))
        expected.closeSubpath()
        #expect(g.shadowPath == expected)
        // Without a path the shadow comes from the content.
        #expect(apply(Stream().shadow(1, color: [0, 0, 0, 1], opacity: 0.5, radius: 3, offset: (0, 0), path: nil).end()))
        #expect(g.shadowPath == nil)
        #expect(g.shadowOpacity == 0.5)
        // None.
        #expect(apply(Stream().noShadow(1).end()))
        #expect(g.shadowOpacity == 0)
        #expect(g.shadowPath == nil)
    }

    @Test func textSetsStringFontAlignment() throws {
        let frame = CGRect(x: 10, y: 20, width: 30, height: 12)
        #expect(apply(Stream().create(1, .text)
            .text(1, "Ab", font: 1, size: 9.5, weight: 0.4, color: [0.25, 0.5, 0.75, 1], frame: frame, align: 1, upright: true)
            .children(0, [1]).end()))
        let t = try #require(canvas.sublayers?.first as? CATextLayer)
        #expect(t.string as? String == "Ab")
        let design = try #require(NSFont.systemFont(ofSize: 9.5, weight: .bold).fontDescriptor.withDesign(.rounded))
        let rounded = try #require(NSFont(descriptor: design, size: 9.5))
        #expect((t.font as? NSFont)?.fontName == rounded.fontName)
        #expect((t.font as? NSFont)?.pointSize == 9.5)
        #expect(t.fontSize == 9.5)
        #expect(t.alignmentMode == .center)
        #expect(t.foregroundColor == CGColor(srgbRed: 0.25, green: 0.5, blue: 0.75, alpha: 1))
        // Upright: flipped about the frame's center, as LayerKit.upright does.
        #expect(t.anchorPoint == CGPoint(x: 0.5, y: 0.5))
        #expect(t.bounds == CGRect(x: 0, y: 0, width: 30, height: 12))
        #expect(t.position == CGPoint(x: 25, y: 26))
        #expect(CATransform3DEqualToTransform(t.transform, CATransform3DMakeScale(1, -1, 1)))

        // Not upright, right-aligned, in the system font: the frame as it is.
        #expect(apply(Stream()
            .text(1, "Ab", font: 0, size: 4.5, weight: 0.3, color: [0, 0, 0, 1], frame: frame, align: 2, upright: false)
            .end()))
        let system = NSFont.systemFont(ofSize: 4.5, weight: .semibold)
        #expect((t.font as? NSFont)?.fontName == system.fontName)
        #expect(t.fontSize == 4.5)
        #expect(t.alignmentMode == .right)
        #expect(t.anchorPoint == .zero)
        #expect(CATransform3DIsIdentity(t.transform))
        #expect(t.frame == frame)
        #expect(apply(Stream()
            .text(1, "Ab", font: 0, size: 4.5, weight: 0.3, color: [0, 0, 0, 1], frame: frame, align: 0, upright: false)
            .end()))
        #expect(t.alignmentMode == .left)
    }

    @Test func maskAttachesContainer() throws {
        let rect: [Segment] = [.move(0, 0), .line(10, 0), .line(10, 5), .close]
        #expect(apply(Stream().create(1, .group).create(2, .group).create(3, .shape).path(3, rect).fill(3, [0, 0, 0, 1])
            .children(2, [3]).mask(1, 2).children(0, [1]).end()))
        let g = try #require(canvas.sublayers?.first)
        let container = try #require(g.mask)
        #expect(type(of: container) == CALayer.self)
        #expect(container.sublayers?.first is CAShapeLayer)
        #expect(g.sublayers?.isEmpty ?? true)
        #expect(container.anchorPoint == .zero)
        #expect(container.frame == LayerExecutor.canvasBounds)
        // Cleared, then the container goes, as the differ sends it.
        #expect(apply(Stream().mask(1, 0).remove(3).remove(2).end()))
        #expect(g.mask == nil)
        #expect(executor.layerCount == 1)
        // A container is a group.
        #expect(!apply(Stream().create(4, .shape).mask(1, 4).end()))
    }

    // MARK: - The display

    /// Review Focus 4: a move between 2× and 1× screens, or Small ↔ Large. Every layer and every
    /// mask gets `contentsScale = backing × k`, when it is created and on `setContentsScale`.
    @Test func contentsScaleFollowsTheDisplay() throws {
        let cat = try LiveCat(width: 240)
        let large2x: CGFloat = 2 * 240 / 200
        executor.setContentsScale(large2x)
        #expect(apply(cat.frame(at: 0)))
        let layers = tree(canvas)
        let masks = layers.compactMap(\.mask)
        #expect(!masks.isEmpty, "the cat has masks")
        #expect(layers.contains { $0 is CATextLayer })
        #expect(layers.allSatisfy { $0.contentsScale == large2x })
        #expect(masks.allSatisfy { $0.contentsScale == large2x })

        // Moved to a 1× screen and made Small.
        let small1x: CGFloat = 1 * 140 / 200
        executor.setContentsScale(small1x)
        #expect(tree(canvas).allSatisfy { $0.contentsScale == small1x })
        #expect(tree(canvas).compactMap(\.mask).allSatisfy { $0.contentsScale == small1x })

        // Layers created afterwards, a pop-up's, too.
        cat.key(down: true, code: 0x26, "j", at: 0.5)
        var t = 0.5
        var popped = false
        for _ in 0..<30 {
            t += 1.0 / 30
            #expect(apply(cat.frame(at: t)))
            popped = popped || tree(canvas).contains { ($0 as? CATextLayer)?.string as? String == "j" }
            #expect(tree(canvas).allSatisfy { $0.contentsScale == small1x })
        }
        #expect(popped)
    }

    @Test func resetDropsEveryLayerButTheCanvas() throws {
        let cat = try LiveCat()
        #expect(apply(cat.frame(at: 0)))
        let n = executor.layerCount
        #expect(n > 0)
        executor.reset()
        #expect(executor.layerCount == 0)
        #expect(canvas.sublayers?.isEmpty ?? true)
        // After a resync the stream assumes an empty executor: it creates the tree again.
        cat.resync()
        #expect(apply(cat.ops()))
        #expect(executor.layerCount == n)
        #expect(executor.layerCount == tree(canvas).count - 1)
    }

    // MARK: - Animations

    /// The Zzz as today's app runs it (`CatRenderer.spawnZ`): one `CAAnimationGroup` of 2.6 s,
    /// easeOut, a transform keyframed from the spawn pose to the end pose and the opacity 0 / 1 / 0
    /// at 0 / .25 / 1, started on the media clock where the session's `began` falls.
    @Test func animateAddsTheZzzAnimation() throws {
        func f(_ v: Double) -> CGFloat { CGFloat(Float(v)) }
        let spawn = CGAffineTransform(a: f(0.7), b: 0, c: 0, d: f(0.7), tx: f(39.6), ty: f(13.3))
        let end = CGAffineTransform(a: f(1.15), b: 0, c: 0, d: f(1.15), tx: f(28.5), ty: f(-27.3))
        let z = Stream().create(1, .group).transform(1, spawn).opacity(1, 0)
            .animate(1, began: 10, duration: 2.6, transforms: [(0, spawn), (1, end)], opacities: [(0, 0), (0.25, 1), (1, 0)])
            .create(2, .text).text(2, "z", font: 1, size: 6, weight: 0.3, color: [1, 1, 1, 0.75],
                                   frame: CGRect(x: 123, y: 41, width: 12, height: 7.8), align: 1, upright: true)
            .children(1, [2]).children(0, [1]).end()
        // Applied on a frame half a second after the Z began, on the session's clock.
        let before = CACurrentMediaTime()
        let applied = z.withUnsafeBytes { executor.apply($0, now: 10.5) }
        let after = CACurrentMediaTime()
        #expect(applied)
        let layer = try #require(canvas.sublayers?.first)
        #expect(layer.animationKeys() == [LayerExecutor.animationKey])
        let group = try #require(layer.animation(forKey: LayerExecutor.animationKey) as? CAAnimationGroup)
        #expect(group.duration == 2.6)
        #expect(controlPoints(group.timingFunction) == controlPoints(CAMediaTimingFunction(name: .easeOut)))
        #expect(group.beginTime >= before - 0.5 && group.beginTime <= after - 0.5)
        // Past its end it has no effect and the layer shows its model values, the spawn pose at
        // opacity 0, invisible; it stays on the layer until the core removes the layer.
        #expect(!group.isRemovedOnCompletion)
        #expect(group.fillMode == .removed)
        #expect(layer.opacity == 0)
        #expect(layer.affineTransform() == spawn)

        let parts = try #require(group.animations as? [CAKeyframeAnimation])
        #expect(parts.map(\.keyPath) == ["transform", "opacity"])
        let (move, fade) = (parts[0], parts[1])
        #expect(move.duration == 2.6 && fade.duration == 2.6)
        #expect(move.keyTimes?.map(\.doubleValue) == [0, 1])
        let moves = (move.values ?? []).compactMap { ($0 as? NSValue)?.caTransform3DValue }
        #expect(moves.map(CATransform3DGetAffineTransform) == [spawn, end])
        #expect(moves.allSatisfy(CATransform3DIsAffine))
        #expect(fade.keyTimes?.map(\.doubleValue) == [0, 0.25, 1])
        #expect(fade.values?.compactMap { ($0 as? NSNumber)?.floatValue } == [0, 1, 0])
        // Linear between the keys, as `spawnZ`'s are: the group's easeOut shapes all of it.
        #expect(move.timingFunctions == nil && fade.timingFunctions == nil)
        #expect(move.calculationMode == .linear && fade.calculationMode == .linear)

        // Without the frame's time (a snapshot, which renders model values) it starts as it is
        // applied; not eased, it runs linearly; an empty key list animates nothing.
        let plain = Stream().create(3, .group)
            .animate(3, began: 99, duration: 1, ease: 0, transforms: [], opacities: [(0, 1), (1, 0)])
            .children(0, [1, 3]).end()
        let start = CACurrentMediaTime()
        #expect(apply(plain))
        let other = try #require(canvas.sublayers?.last?.animation(forKey: LayerExecutor.animationKey) as? CAAnimationGroup)
        #expect(other.beginTime >= start && other.beginTime <= CACurrentMediaTime())
        #expect(other.timingFunction == nil)
        #expect((other.animations as? [CAKeyframeAnimation])?.map(\.keyPath) == ["opacity"])

        // A sleeping live cat: each Z's layer comes with the animation, once, started on its frame.
        let cat = try LiveCat()
        let liveCanvas = LayerExecutor.makeCanvas()
        let live = LayerExecutor(canvas: liveCanvas)
        #expect(cat.frame(at: 0).withUnsafeBytes { live.apply($0, now: 0) })
        #expect(cat.receive(#"{"type":"napRequested"}"#, at: 0.05))
        var zs: [ObjectIdentifier: CAAnimation] = [:]
        for i in 1...40 {
            let t = Double(i) / 10
            let start = CACurrentMediaTime()
            #expect(cat.frame(at: t).withUnsafeBytes { live.apply($0, now: t) })
            for l in tree(liveCanvas) {
                guard let a = l.animation(forKey: LayerExecutor.animationKey) else { continue }
                if let seen = zs[ObjectIdentifier(l)] {
                    #expect(seen.beginTime == a.beginTime, "added again")
                } else {
                    zs[ObjectIdentifier(l)] = a
                    #expect(a.beginTime >= start && a.beginTime <= CACurrentMediaTime())
                    #expect(a.duration == 2.6)
                    #expect(l.opacity == 0)
                    #expect(l.sublayers?.first is CATextLayer)
                }
            }
        }
        #expect(zs.count >= 2, "a Z every 1.35 s once asleep")
    }

    // MARK: - Bad streams

    @Test func badStreamChangesNothing() throws {
        let rect: [Segment] = [.move(0, 0), .line(10, 0), .line(10, 5), .close]
        let frame = CGRect(x: 1, y: 2, width: 3, height: 4)
        #expect(apply(Stream().create(1, .group).create(2, .shape).create(3, .text).create(4, .gradient)
            .create(5, .group).create(6, .shape)
            .transform(1, CGAffineTransform(translationX: 3, y: 4)).path(2, rect).fill(2, [1, 0, 0, 1])
            .text(3, "a", font: 1, size: 9.5, weight: 0.4, color: [0, 0, 0, 1], frame: frame, align: 1, upright: true)
            .gradient(4, start: (0, 0), end: (0, 1), stops: [([1, 1, 1, 1], 0)], frame: frame)
            .path(6, rect).children(5, [6]).mask(1, 5).children(1, [2, 3, 4]).children(0, [1]).end()))
        let before = state()

        // Each bad op comes after good ones that would change the tree.
        let good = Stream().create(50, .group).children(1, [4, 3, 2, 50]).opacity(1, 0.25)
            .transform(1, CGAffineTransform(scaleX: 2, y: 2)).fill(2, nil)
            .animate(50, began: 0, duration: 1, transforms: [(0, .identity)], opacities: [(0, 0), (1, 1)])
        let fade: [(Float, Float)] = [(0, 0), (1, 1)]
        let cases: [(String, [UInt8])] = [
            ("version 2", [2] + good.end().dropFirst()),
            ("version 0", [0] + good.end().dropFirst()),
            ("only the version byte", [1]),
            ("no EndFrame", good.bytes),
            ("truncated", Array(good.end().dropLast())),
            ("cut inside a path", Array(good.path(2, rect).bytes.dropLast(3))),
            ("bytes after EndFrame", good.end() + [0]),
            ("unknown op 14", good.raw([14, 1, 0, 0, 0]).end()),
            ("unknown op 200", good.raw([200, 1, 0, 0, 0]).end()),
            ("a layer kind past text", good.raw([1, 60, 0, 0, 0, 4]).end()),
            ("a path tag past close", good.raw([7, 2, 0, 0, 0, 1, 0, 0, 0, 5]).end()),
            ("a fill flag of 2", good.raw([8, 2, 0, 0, 0, 2]).end()),
            ("a stroke flag of 2", good.raw([9, 2, 0, 0, 0, 2]).end()),
            ("a shadow flag of 2", good.raw([11, 1, 0, 0, 0, 2]).end()),
            ("a font past rounded", good.text(3, "a", font: 2, size: 9, weight: 0, color: [0, 0, 0, 1], frame: frame, align: 1, upright: true).end()),
            ("an alignment past right", good.text(3, "a", font: 0, size: 9, weight: 0, color: [0, 0, 0, 1], frame: frame, align: 3, upright: true).end()),
            ("an upright flag of 2", Array(good.text(3, "a", font: 0, size: 9, weight: 0, color: [0, 0, 0, 1], frame: frame, align: 1, upright: true).bytes.dropLast()) + [2] + Stream.endFrame),
            ("text that isn't UTF-8", good.text(3, [0xFF, 0xFE], font: 0, size: 9, weight: 0, color: [0, 0, 0, 1], frame: frame, align: 1, upright: true).end()),
            ("a huge child count", good.raw([3, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]).end()),
            ("a huge path count", good.raw([7, 2, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]).end()),
            ("a NaN transform", good.transform(1, CGAffineTransform(a: .nan, b: 0, c: 0, d: 1, tx: 0, ty: 0)).end()),
            ("an infinite opacity", good.opacity(1, .infinity).end()),
            ("a NaN path point", good.path(2, [.move(.nan, 0)]).end()),
            ("a negative frame", good.gradient(4, start: (0, 0), end: (0, 1), stops: [], frame: CGRect(x: 0, y: 0, width: -1, height: 4)).end()),
            ("an unknown handle", good.opacity(99, 0.5).end()),
            ("a handle in use", good.create(1, .group).end()),
            ("the canvas created", good.create(0, .group).end()),
            ("the canvas removed", good.remove(0).end()),
            ("the canvas transformed", good.transform(0, .identity).end()),
            ("the canvas masked", good.mask(0, 5).end()),
            ("the canvas as a child", good.children(1, [2, 0]).end()),
            ("a child twice", good.children(1, [2, 2]).end()),
            ("a shape as a mask", good.mask(1, 2).end()),
            ("a mask on a shape", good.mask(2, 5).end()),
            ("children of a shape", good.children(2, []).end()),
            ("a removed handle", good.remove(50).opacity(50, 1).end()),
            ("a path on a group", good.path(1, rect).end()),
            ("a fill on a gradient", good.fill(4, nil).end()),
            ("a gradient on a shape", good.gradient(2, start: (0, 0), end: (0, 1), stops: [], frame: frame).end()),
            ("text on a shape", good.text(2, "a", font: 0, size: 9, weight: 0, color: [0, 0, 0, 1], frame: frame, align: 1, upright: true).end()),
            ("a shadow on a text layer", good.noShadow(3).end()),
            ("an animation on a shape", good.animate(2, began: 0, duration: 1, transforms: [], opacities: fade).end()),
            ("an animation on the canvas", good.animate(0, began: 0, duration: 1, transforms: [], opacities: fade).end()),
            ("an animation on a removed handle", good.remove(50).animate(50, began: 0, duration: 1, transforms: [], opacities: fade).end()),
            ("an ease of 2", good.animate(1, began: 0, duration: 1, ease: 2, transforms: [], opacities: fade).end()),
            ("a NaN start", good.animate(1, began: .nan, duration: 1, transforms: [], opacities: fade).end()),
            ("an infinite start", good.animate(1, began: -.infinity, duration: 1, transforms: [], opacities: fade).end()),
            ("no duration", good.animate(1, began: 0, duration: 0, transforms: [], opacities: fade).end()),
            ("a negative duration", good.animate(1, began: 0, duration: -1, transforms: [], opacities: fade).end()),
            ("an endless animation", good.animate(1, began: 0, duration: .infinity, transforms: [], opacities: fade).end()),
            ("a key past 1", good.animate(1, began: 0, duration: 1, transforms: [(0, .identity), (1.5, .identity)], opacities: []).end()),
            ("a key before 0", good.animate(1, began: 0, duration: 1, transforms: [], opacities: [(-0.5, 0), (1, 1)]).end()),
            ("keys going back", good.animate(1, began: 0, duration: 1, transforms: [], opacities: [(0.5, 1), (0.25, 0)]).end()),
            ("a NaN key", good.animate(1, began: 0, duration: 1, transforms: [], opacities: [(.nan, 1)]).end()),
            ("a NaN opacity", good.animate(1, began: 0, duration: 1, transforms: [], opacities: [(0, .nan)]).end()),
            ("an infinite keyframe transform", good.animate(1, began: 0, duration: 1, transforms: [(0, CGAffineTransform(translationX: .infinity, y: 0))], opacities: []).end()),
            ("an animation cut short", Array(good.animate(1, began: 0, duration: 1, transforms: [], opacities: fade).bytes.dropLast(3)) + Stream.endFrame),
            ("a huge key count", good.raw([13, 1, 0, 0, 0] + Array(repeating: 0, count: 8) + [0, 0, 0, 0, 0, 0, 0xF0, 0x3F, 1, 0xFF, 0xFF, 0xFF, 0xFF]).end()),
        ]
        for (name, bytes) in cases {
            #expect(!apply(bytes), "\(name): applied")
            #expect(state() == before, "\(name): changed the tree")
        }
        // An empty stream is an unchanged frame.
        #expect(apply([]))
        #expect(state() == before)
        // The good ops alone still apply.
        #expect(apply(good.end()))
        #expect(state() != before)
    }

    // MARK: - Snapshot

    @Test func snapshotDrawsAFrame() throws {
        // Large, as catsnap sizes it: 240 × 206.4 pt, 2 px a point.
        let size = CGSize(width: 240, height: 240 * 172.0 / 200)
        let cat = try LiveCat(width: 240)
        let image = try #require(LayerExecutor.snapshot(canvasSize: size, scale: 2, stream: Data(cat.frame(at: 0))))
        // floor(W·2) × floor(H·2) px, as CatView.snapshot(scale:) makes it.
        #expect(image.width == 480)
        #expect(image.height == 412)
        let drawn = Pixels(image)
        #expect(drawn.opaqueFraction > 0.05, "the cat and its keyboard are drawn")

        // The canvas is y-down, its top at the image's top: a shape over the canvas's top half.
        let top = Stream().create(1, .group).create(2, .shape)
            .path(2, [.move(0, 0), .line(200, 0), .line(200, 86), .line(0, 86), .close]).fill(2, [1, 0, 0, 1])
            .children(1, [2]).children(0, [1]).end()
        let half = Pixels(try #require(LayerExecutor.snapshot(canvasSize: size, scale: 2, stream: Data(top))))
        #expect(half.rgba(x: 240, y: 10) == [255, 0, 0, 255])
        #expect(half.rgba(x: 240, y: 400) == [0, 0, 0, 0])

        // A bad stream draws nothing.
        #expect(LayerExecutor.snapshot(canvasSize: size, scale: 2, stream: Data([2, 0, 0, 0, 0, 0])) == nil)
        #expect(LayerExecutor.snapshot(canvasSize: .zero, scale: 2, stream: Data(top)) == nil)
    }

    // MARK: - Helpers

    /// What a bad stream must leave alone: every layer under the canvas, its kind, its place and
    /// the properties the ops set.
    func state() -> [String] {
        [String(executor.layerCount)] + tree(canvas).map { l in
            var s = "\(ObjectIdentifier(l)) \(type(of: l)) \(l.affineTransform()) \(l.opacity) "
                + "\(l.sublayers?.map(ObjectIdentifier.init) ?? []) \(l.mask.map(ObjectIdentifier.init).map(String.init(describing:)) ?? "-") "
                + "\(l.animationKeys() ?? [])"
            if let shape = l as? CAShapeLayer {
                s += " \(shape.path.map(String.init(describing:)) ?? "-") \(shape.fillColor.map(String.init(describing:)) ?? "-")"
            }
            if let text = l as? CATextLayer {
                s += " \(text.string.map(String.init(describing:)) ?? "-") \(text.position) \(text.bounds)"
            }
            if let g = l as? CAGradientLayer {
                s += " \(g.frame) \(g.colors?.count ?? 0)"
            }
            return s
        }
    }
}

// MARK: - Fixtures

/// Every layer under `root`, `root` included: sublayers and masks alike.
@MainActor
func tree(_ root: CALayer) -> [CALayer] {
    [root] + (root.sublayers ?? []).flatMap(tree) + (root.mask.map(tree) ?? [])
}

/// A timing function's two inner control points, `[x1, y1, x2, y2]`; empty for none.
func controlPoints(_ f: CAMediaTimingFunction?) -> [Float] {
    guard let f else { return [] }
    return (1...2).flatMap { i -> [Float] in
        var p: [Float] = [0, 0]
        f.getControlPoint(at: i, values: &p)
        return p
    }
}

func colors(_ any: [Any]?) -> [CGColor] {
    (any ?? []).map { $0 as! CGColor }
}

/// An image's pixels as sRGB RGBA, premultiplied, row 0 at the top.
struct Pixels {
    let width: Int, height: Int
    let data: [UInt8]

    init(_ image: CGImage) {
        let (w, h) = (image.width, image.height)
        var data = [UInt8](repeating: 0, count: w * h * 4)
        data.withUnsafeMutableBytes { buffer in
            let ctx = CGContext(data: buffer.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
            ctx.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        }
        (width, height, self.data) = (w, h, data)
    }

    func rgba(x: Int, y: Int) -> [UInt8] {
        let i = (y * width + x) * 4
        return Array(data[i..<(i + 4)])
    }

    var opaqueFraction: Double {
        Double(stride(from: 3, to: data.count, by: 4).filter { data[$0] > 250 }.count) / Double(width * height)
    }
}

/// A live cat through the C ABI, as the Mac shell drives it: a Large ink cat on ANSI.
final class LiveCat {
    let cat: OpaquePointer

    init(width: Double = 240) throws {
        let ink = #"{"fur":"ink","eyes":"gold","accessory":"none","keyboard":"spaceGray","increaseContrast":false}"#
        let setup = #"{"layout":"ansi","theme":\#(ink),"config":{"settings":{},"mirroringPaused":false,"sleepDelay":300},"widthPt":\#(width)}"#
        cat = try #require(catav_cat_new(setup, 7))
    }

    deinit { catav_cat_free(cat) }

    /// One displayed frame: a step at `now`, then its ops.
    func frame(at now: Double) -> [UInt8] {
        _ = catav_step(cat, now, 0, 0, 0)
        return ops()
    }

    /// The ops since the last call, copied out of the handle.
    func ops() -> [UInt8] {
        let bytes = catav_layer_ops(cat)
        guard bytes.len > 0, let p = bytes.ptr else { return [] }
        return Array(UnsafeBufferPointer(start: p, count: bytes.len))
    }

    func key(down: Bool, code: UInt16, _ characters: String, at now: Double) {
        let event = CatavKeyEvent(kind: down ? 0 : 1, flags_down: false, code: code, is_repeat: false, modifiers: 0)
        catav_handle_key(cat, event, characters, now)
    }

    func resync() { catav_layer_resync(cat) }

    func receive(_ stimulus: String, at now: Double) -> Bool { catav_receive(cat, stimulus, now) }
}

enum Segment {
    case move(Float, Float), line(Float, Float), quad(Float, Float, Float, Float)
    case cubic(Float, Float, Float, Float, Float, Float), close
}

/// An op stream built by hand, in the contract's layout ("Op stream"): the version byte, then
/// `[code u8][handle u32][payload]`, little-endian; `end()` adds `EndFrame`.
struct Stream {
    enum Kind: UInt8 { case group = 0, shape, gradient, text }

    static let endFrame: [UInt8] = [0, 0, 0, 0, 0]

    private(set) var bytes: [UInt8] = [1]

    func end() -> [UInt8] { bytes + Self.endFrame }

    func raw(_ more: [UInt8]) -> Stream {
        var s = self
        s.bytes += more
        return s
    }

    func create(_ h: UInt32, _ kind: Kind) -> Stream { op(1, h) { $0.u8(kind.rawValue) } }
    func remove(_ h: UInt32) -> Stream { op(2, h) }

    func children(_ h: UInt32, _ children: [UInt32]) -> Stream {
        op(3, h) {
            $0.u32(UInt32(children.count))
            for c in children { $0.u32(c) }
        }
    }

    func mask(_ h: UInt32, _ container: UInt32) -> Stream { op(4, h) { $0.u32(container) } }

    func transform(_ h: UInt32, _ t: CGAffineTransform) -> Stream {
        op(5, h) { $0.f32([t.a, t.b, t.c, t.d, t.tx, t.ty].map { Float($0) }) }
    }

    func opacity(_ h: UInt32, _ o: Float) -> Stream { op(6, h) { $0.f32([o]) } }
    func path(_ h: UInt32, _ segments: [Segment]) -> Stream { op(7, h) { $0.path(segments) } }

    func fill(_ h: UInt32, _ color: [Float]?) -> Stream {
        op(8, h) {
            $0.u8(color == nil ? 0 : 1)
            $0.f32(color ?? [])
        }
    }

    func stroke(_ h: UInt32, width: Float, _ color: [Float], dash: [Float] = []) -> Stream {
        op(9, h) {
            $0.u8(1)
            $0.f32([width] + color)
            $0.u32(UInt32(dash.count))
            $0.f32(dash)
        }
    }

    func noStroke(_ h: UInt32) -> Stream { op(9, h) { $0.u8(0) } }

    func gradient(_ h: UInt32, start: (Float, Float), end: (Float, Float), stops: [([Float], Float)], frame: CGRect) -> Stream {
        op(10, h) {
            $0.f32([start.0, start.1, end.0, end.1])
            $0.u32(UInt32(stops.count))
            for (color, at) in stops { $0.f32(color + [at]) }
            $0.rect(frame)
        }
    }

    func shadow(_ h: UInt32, color: [Float], opacity: Float, radius: Float, offset: (Float, Float), path: [Segment]?) -> Stream {
        op(11, h) {
            $0.u8(1)
            $0.f32(color + [opacity, radius, offset.0, offset.1])
            if let path {
                $0.u8(1)
                $0.path(path)
            } else {
                $0.u8(0)
            }
        }
    }

    func noShadow(_ h: UInt32) -> Stream { op(11, h) { $0.u8(0) } }

    func text(_ h: UInt32, _ string: String, font: UInt8, size: Float, weight: Float, color: [Float], frame: CGRect,
              align: UInt8, upright: Bool) -> Stream {
        text(h, Array(string.utf8), font: font, size: size, weight: weight, color: color, frame: frame, align: align, upright: upright)
    }

    func text(_ h: UInt32, _ utf8: [UInt8], font: UInt8, size: Float, weight: Float, color: [Float], frame: CGRect,
              align: UInt8, upright: Bool) -> Stream {
        op(12, h) {
            $0.u32(UInt32(utf8.count))
            $0.bytes += utf8
            $0.u8(font)
            $0.f32([size, weight] + color)
            $0.rect(frame)
            $0.u8(align)
            $0.u8(upright ? 1 : 0)
        }
    }

    /// `began` f64, duration f64, ease u8 (1 easeOut), n u32 × (key f32, a b c d tx ty f32),
    /// m u32 × (key f32, opacity f32).
    func animate(_ h: UInt32, began: Double, duration: Double, ease: UInt8 = 1,
                 transforms: [(Float, CGAffineTransform)], opacities: [(Float, Float)]) -> Stream {
        op(13, h) {
            $0.f64(began)
            $0.f64(duration)
            $0.u8(ease)
            $0.u32(UInt32(transforms.count))
            for (at, t) in transforms { $0.f32([at] + [t.a, t.b, t.c, t.d, t.tx, t.ty].map { Float($0) }) }
            $0.u32(UInt32(opacities.count))
            for (at, o) in opacities { $0.f32([at, o]) }
        }
    }

    private func op(_ code: UInt8, _ handle: UInt32, _ payload: (inout Stream) -> Void = { _ in }) -> Stream {
        var s = self
        s.u8(code)
        s.u32(handle)
        payload(&s)
        return s
    }

    private mutating func u8(_ v: UInt8) { bytes.append(v) }
    private mutating func u32(_ v: UInt32) { withUnsafeBytes(of: v.littleEndian) { bytes += $0 } }
    private mutating func f32(_ vs: [Float]) { for v in vs { u32(v.bitPattern) } }
    private mutating func f64(_ v: Double) { withUnsafeBytes(of: v.bitPattern.littleEndian) { bytes += $0 } }

    private mutating func rect(_ r: CGRect) {
        f32([r.origin.x, r.origin.y, r.size.width, r.size.height].map { Float($0) })
    }

    private mutating func path(_ segments: [Segment]) {
        u32(UInt32(segments.count))
        for s in segments {
            switch s {
            case let .move(x, y): u8(0); f32([x, y])
            case let .line(x, y): u8(1); f32([x, y])
            case let .quad(a, b, c, d): u8(2); f32([a, b, c, d])
            case let .cubic(a, b, c, d, e, f): u8(3); f32([a, b, c, d, e, f])
            case .close: u8(4)
            }
        }
    }
}
