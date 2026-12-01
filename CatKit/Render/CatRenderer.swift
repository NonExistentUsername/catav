import AppKit
import QuartzCore

/// Draws the cat with Core Animation. The tree mirrors the rig; `apply(_:)` only updates
/// transforms and a few small paths (arms, tail, eyelids, mouth) each frame.
@MainActor
public final class CatRenderer {
    public let rootLayer = CALayer()
    public var keyLayerCount: Int { keyboard.keyCount }
    /// Keys currently drawn pressed.
    public var downKeys: Set<KeyCode> { keyboard.down }
    /// Key pop-up bubbles currently on screen.
    public var activePopupCount: Int { fx.sublayers?.filter { $0.name == "pop" }.count ?? 0 }

    let layout: CatLayout
    private(set) var geometry: KeyboardGeometry
    private(set) var theme: CatTheme
    private var palette: CatPalette
    private let size: CGSize

    private let canvas: CALayer
    private let shadow = CAGradientLayer()
    private let tailRim: CAShapeLayer, tailFur: CAShapeLayer
    private let bodyGroup: CALayer, bodyShape: CAShapeLayer, bodyPatches: CAShapeLayer, chest: CAShapeLayer
    private let headGroup: CALayer, headShape: CAShapeLayer, headPatches: CAShapeLayer, stripes: CAShapeLayer, muzzle: CAShapeLayer
    private let earL: CALayer, earR: CALayer, earLShape: CAShapeLayer, earRShape: CAShapeLayer, earLInner: CAShapeLayer, earRInner: CAShapeLayer
    private var eyes: [EyeParts] = []
    private let closedEyes: CAShapeLayer
    private let nose: CAShapeLayer, mouthClosed: CAShapeLayer, mouthOpen: CAShapeLayer, tongue: CAShapeLayer
    private let whiskersL: CAShapeLayer, whiskersR: CAShapeLayer
    private let keyboard: KeyboardLayers
    private let accessories: AccessoryLayers
    private var arms: [Paw: ArmParts] = [:]
    private let fx: CALayer
    private var lastZ: CFTimeInterval = 0
    private var contentsScale: CGFloat = 2

    private struct EyeParts {
        let center: CGPoint
        let group: CALayer
        let iris: CAShapeLayer
        let pupil: CAShapeLayer
        let glint: CAShapeLayer
        let lid: CAShapeLayer
    }

    private struct ArmParts {
        let rim: CAShapeLayer
        let fur: CAShapeLayer
        let paw: CAShapeLayer
        let toes: CAShapeLayer
    }

    static let headPath: CGPath = {
        let head = LayerKit.ellipse(CGPoint(x: 100, y: 62), 32, 27)
        let tufts = CGMutablePath()
        for s in [CGFloat(-1), 1] {
            tufts.move(to: CGPoint(x: 100 + s * 29.5, y: 66))
            tufts.addLine(to: CGPoint(x: 100 + s * 35.5, y: 72.5))
            tufts.addLine(to: CGPoint(x: 100 + s * 30.5, y: 73))
            tufts.addLine(to: CGPoint(x: 100 + s * 33, y: 78))
            tufts.addLine(to: CGPoint(x: 100 + s * 26, y: 79))
            tufts.closeSubpath()
        }
        return head.union(tufts)
    }()

    static let bodyPath: CGPath = {
        let p = CGMutablePath()
        p.move(to: CGPoint(x: 62, y: 142))
        p.addCurve(to: CGPoint(x: 100, y: 82), control1: CGPoint(x: 58, y: 104), control2: CGPoint(x: 72, y: 82))
        p.addCurve(to: CGPoint(x: 138, y: 142), control1: CGPoint(x: 128, y: 82), control2: CGPoint(x: 142, y: 104))
        p.closeSubpath()
        return p
    }()

    public init(geometry: KeyboardGeometry, theme: CatTheme, layout: CatLayout = .standard) {
        self.layout = layout
        self.geometry = geometry
        self.theme = theme
        palette = theme.palette
        size = layout.canvas
        let c = layout.canvas

        rootLayer.actions = LayerKit.noActions
        canvas = LayerKit.group(c)
        rootLayer.addSublayer(canvas)

        // Shadow under the keyboard.
        shadow.type = .radial
        shadow.anchorPoint = .zero
        shadow.actions = LayerKit.noActions
        let base = layout.keyboardBase(geometry)
        shadow.frame = CGRect(x: base.minX - 6, y: base.maxY - 3, width: base.width + 12, height: 11)
        shadow.startPoint = CGPoint(x: 0.5, y: 0.5)
        shadow.endPoint = CGPoint(x: 1, y: 1)
        canvas.addSublayer(shadow)

        tailRim = LayerKit.shape(c)
        tailFur = LayerKit.shape(c)
        canvas.addSublayer(tailRim)
        canvas.addSublayer(tailFur)

        bodyGroup = LayerKit.group(c)
        bodyShape = LayerKit.shape(c)
        bodyShape.path = Self.bodyPath
        bodyPatches = LayerKit.shape(c)
        let bodyMask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
        bodyMask.path = Self.bodyPath
        bodyPatches.mask = bodyMask
        chest = LayerKit.shape(c)
        let chestPath = CGMutablePath()
        chestPath.move(to: CGPoint(x: 87, y: 90))
        chestPath.addCurve(to: CGPoint(x: 100, y: 121), control1: CGPoint(x: 89, y: 102), control2: CGPoint(x: 92, y: 118))
        chestPath.addCurve(to: CGPoint(x: 113, y: 90), control1: CGPoint(x: 108, y: 118), control2: CGPoint(x: 111, y: 102))
        chestPath.addCurve(to: CGPoint(x: 87, y: 90), control1: CGPoint(x: 106, y: 95), control2: CGPoint(x: 94, y: 95))
        chest.path = chestPath
        bodyGroup.addSublayer(bodyShape)
        bodyGroup.addSublayer(bodyPatches)
        bodyGroup.addSublayer(chest)
        canvas.addSublayer(bodyGroup)

        accessories = AccessoryLayers(layout: layout)
        bodyGroup.addSublayer(accessories.neck)

        keyboard = KeyboardLayers(geometry: geometry, layout: layout, palette: palette)
        canvas.addSublayer(keyboard.container)

        // Head.
        headGroup = LayerKit.group(c)
        earL = LayerKit.group(c)
        earR = LayerKit.group(c)
        earLShape = LayerKit.shape(c)
        earRShape = LayerKit.shape(c)
        earLInner = LayerKit.shape(c)
        earRInner = LayerKit.shape(c)
        earLShape.path = Self.earPath(left: true, inner: false)
        earRShape.path = Self.earPath(left: false, inner: false)
        earLInner.path = Self.earPath(left: true, inner: true)
        earRInner.path = Self.earPath(left: false, inner: true)
        earL.addSublayer(earLShape)
        earL.addSublayer(earLInner)
        earR.addSublayer(earRShape)
        earR.addSublayer(earRInner)
        headGroup.addSublayer(earL)
        headGroup.addSublayer(earR)

        headShape = LayerKit.shape(c)
        headShape.path = Self.headPath
        headGroup.addSublayer(headShape)
        headPatches = LayerKit.shape(c)
        let headMask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
        headMask.path = Self.headPath
        headPatches.mask = headMask
        headGroup.addSublayer(headPatches)
        stripes = LayerKit.shape(c)
        let sp = CGMutablePath()
        for (a, b) in [((95.0, 39.0), (96.0, 45.0)), ((100.0, 37.5), (100.0, 44.5)), ((105.0, 39.0), (104.0, 45.0)),
                       ((70.0, 58.0), (76.0, 59.5)), ((70.5, 63.0), (76.0, 63.5)), ((130.0, 58.0), (124.0, 59.5)), ((129.5, 63.0), (124.0, 63.5))] {
            sp.move(to: CGPoint(x: a.0, y: a.1))
            sp.addLine(to: CGPoint(x: b.0, y: b.1))
        }
        stripes.path = sp
        headGroup.addSublayer(stripes)
        muzzle = LayerKit.shape(c)
        muzzle.path = LayerKit.ellipse(CGPoint(x: 100, y: 73.5), 11.5, 7.4)
        headGroup.addSublayer(muzzle)

        closedEyes = LayerKit.shape(c)
        let ce = CGMutablePath()
        for e in [layout.eyeL, layout.eyeR] {
            ce.move(to: CGPoint(x: e.x - 4.2, y: e.y + 0.6))
            ce.addQuadCurve(to: CGPoint(x: e.x + 4.2, y: e.y + 0.6), control: CGPoint(x: e.x, y: e.y + 4))
        }
        closedEyes.path = ce
        closedEyes.fillColor = nil
        closedEyes.lineWidth = 1.4

        nose = LayerKit.shape(c)
        let np = CGMutablePath()
        np.move(to: CGPoint(x: 97.2, y: 69))
        np.addQuadCurve(to: CGPoint(x: 102.8, y: 69), control: CGPoint(x: 100, y: 68.2))
        np.addQuadCurve(to: CGPoint(x: 100, y: 72.4), control: CGPoint(x: 101.2, y: 71.8))
        np.addQuadCurve(to: CGPoint(x: 97.2, y: 69), control: CGPoint(x: 98.8, y: 71.8))
        nose.path = np
        mouthClosed = LayerKit.shape(c)
        let mp = CGMutablePath()
        mp.move(to: CGPoint(x: 100, y: 72.4))
        mp.addQuadCurve(to: CGPoint(x: 95.5, y: 75), control: CGPoint(x: 99, y: 75.6))
        mp.move(to: CGPoint(x: 100, y: 72.4))
        mp.addQuadCurve(to: CGPoint(x: 104.5, y: 75), control: CGPoint(x: 101, y: 75.6))
        mouthClosed.path = mp
        mouthClosed.fillColor = nil
        mouthClosed.lineWidth = 1.1
        mouthOpen = LayerKit.shape(c)
        tongue = LayerKit.shape(c)
        whiskersL = LayerKit.shape(c)
        whiskersR = LayerKit.shape(c)
        let wl = CGMutablePath(), wr = CGMutablePath()
        wl.move(to: CGPoint(x: 80, y: 70)); wl.addLine(to: CGPoint(x: 61, y: 67.2))
        wl.move(to: CGPoint(x: 80, y: 73.5)); wl.addLine(to: CGPoint(x: 62, y: 75.8))
        wr.move(to: CGPoint(x: 120, y: 70)); wr.addLine(to: CGPoint(x: 139, y: 67.2))
        wr.move(to: CGPoint(x: 120, y: 73.5)); wr.addLine(to: CGPoint(x: 138, y: 75.8))
        whiskersL.path = wl
        whiskersR.path = wr
        for w in [whiskersL, whiskersR] { w.fillColor = nil; w.lineWidth = 0.7 }

        headGroup.addSublayer(mouthOpen)
        headGroup.addSublayer(tongue)
        for center in [layout.eyeL, layout.eyeR] {
            let g = LayerKit.group(c)
            let content = LayerKit.group(c)
            let mask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
            mask.path = LayerKit.ellipse(center, 5.4, 5.6)
            content.mask = mask
            let iris = LayerKit.shape(c)
            iris.path = LayerKit.ellipse(center, 5.4, 5.6)
            let pupil = LayerKit.shape(c)
            let glint = LayerKit.shape(c)
            let lid = LayerKit.shape(c)
            content.addSublayer(iris)
            content.addSublayer(pupil)
            content.addSublayer(glint)
            content.addSublayer(lid)
            g.addSublayer(content)
            headGroup.addSublayer(g)
            eyes.append(EyeParts(center: center, group: g, iris: iris, pupil: pupil, glint: glint, lid: lid))
        }
        headGroup.addSublayer(closedEyes)
        headGroup.addSublayer(nose)
        headGroup.addSublayer(mouthClosed)
        headGroup.addSublayer(whiskersL)
        headGroup.addSublayer(whiskersR)
        headGroup.addSublayer(accessories.head)
        canvas.addSublayer(headGroup)

        for paw in Paw.allCases {
            let parts = ArmParts(rim: LayerKit.shape(c), fur: LayerKit.shape(c), paw: LayerKit.shape(c), toes: LayerKit.shape(c))
            parts.rim.isHidden = true
            parts.fur.lineWidth = 0.9
            parts.toes.fillColor = nil
            parts.toes.lineWidth = 0.8
            parts.paw.lineWidth = 0.9
            [parts.rim, parts.fur, parts.paw, parts.toes].forEach(canvas.addSublayer)
            arms[paw] = parts
        }

        fx = LayerKit.group(c)
        canvas.addSublayer(fx)

        applyPalette()
        apply(Pose(layout: layout))
    }

    // MARK: - Public API

    public func layout(bounds: CGRect, scale: CGFloat) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        rootLayer.frame = bounds
        let k = bounds.width / size.width
        // Canvas is y-down; flip it into the (y-up) layer space here so on-screen and
        // offscreen rendering agree. Text layers counter-flip themselves (LayerKit.upright).
        canvas.position = CGPoint(x: 0, y: bounds.height)
        canvas.transform = CATransform3DMakeScale(k, -k, 1)
        contentsScale = scale * k
        LayerKit.setContentsScale(canvas, contentsScale)
        CATransaction.commit()
    }

    public func setTheme(_ t: CatTheme) {
        theme = t
        palette = t.palette
        applyPalette()
    }

    public func setGeometry(_ g: KeyboardGeometry) {
        geometry = g
        keyboard.setGeometry(g)
        LayerKit.setContentsScale(keyboard.container, contentsScale)
    }

    public func setLabels(_ labels: [KeyCode: String]) { keyboard.setLabels(labels) }

    public func setKey(_ code: KeyCode, down: Bool) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        keyboard.setDown(code, down)
        CATransaction.commit()
    }

    /// Floats a small bubble with the typed character above the key.
    public func pop(_ text: String, over code: KeyCode) {
        guard !text.isEmpty, let rect = keyboard.frame(of: code) else { return }
        let font = NSFont.systemFont(ofSize: 6.4, weight: .bold)
        let width = max(9.5, (text as NSString).size(withAttributes: [.font: font]).width + 4.5)
        let bubble = CALayer()
        bubble.name = "pop"
        bubble.actions = LayerKit.noActions
        bubble.frame = CGRect(x: rect.midX - width / 2, y: rect.minY - 12.5, width: width, height: 9.6)
        bubble.backgroundColor = palette.popupFill.cgColor
        bubble.cornerRadius = 3.2
        bubble.shadowColor = CGColor(gray: 0, alpha: 1)
        bubble.shadowOpacity = 0.25
        bubble.shadowRadius = 1.2
        bubble.shadowOffset = CGSize(width: 0, height: 0.6)
        let label = CATextLayer()
        label.actions = LayerKit.noActions
        label.string = text
        label.font = font
        label.fontSize = 6.4
        label.alignmentMode = .center
        label.foregroundColor = palette.popupText.cgColor
        LayerKit.upright(label, frame: CGRect(x: 0, y: 1.1, width: width, height: 8.6))
        bubble.addSublayer(label)
        LayerKit.setContentsScale(bubble, contentsScale)
        fx.addSublayer(bubble)

        let anim = CAKeyframeAnimation(keyPath: "transform")
        anim.values = [CATransform3DMakeTranslation(0, 3, 0), CATransform3DIdentity, CATransform3DIdentity,
                       CATransform3DMakeTranslation(0, -4, 0)].map { NSValue(caTransform3D: $0) }
        anim.keyTimes = [0, 0.15, 0.65, 1]
        let fade = CAKeyframeAnimation(keyPath: "opacity")
        fade.values = [0, 1, 1, 0]
        fade.keyTimes = [0, 0.12, 0.65, 1]
        let group = CAAnimationGroup()
        group.animations = [anim, fade]
        group.duration = 0.6
        group.timingFunction = CAMediaTimingFunction(name: .easeOut)
        bubble.opacity = 0
        CATransaction.begin()
        CATransaction.setCompletionBlock { [weak bubble] in bubble?.removeFromSuperlayer() }
        bubble.add(group, forKey: "pop")
        CATransaction.commit()
    }

    public func apply(_ pose: Pose) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }

        // Body: lean, lift, breathing, curl, purr.
        let bodyBase = layout.bodyBase
        var bt = LayerKit.scale(1 + 0.012 * pose.breath + pose.bodySquash * 0.06,
                                1 + 0.022 * pose.breath - pose.bodySquash * 0.18, about: bodyBase)
        bt = CATransform3DConcat(bt, LayerKit.translation(pose.bodyLean * 0.6 + pose.purr, pose.bodyLift))
        bodyGroup.transform = bt

        // Tail follows the body.
        let tailStart = layout.tailBase + CGPoint(x: pose.bodyLean * 0.6, y: pose.bodyLift + pose.bodySquash * 6)
        var pts = [tailStart]
        var p = tailStart
        for a in pose.tailAngles {
            p = p + CGPoint(x: cos(a), y: sin(a)) * layout.tailSegmentLength
            pts.append(p)
        }
        let tailPath = LayerKit.smoothPath(through: pts)
        tailRim.path = tailPath
        tailFur.path = tailPath

        // Head.
        var ht = LayerKit.rotation(pose.headTilt, about: layout.headPivot)
        ht = CATransform3DConcat(ht, LayerKit.translation(pose.headOffset.dx + pose.purr * 0.5, pose.headOffset.dy))
        headGroup.transform = ht
        earL.transform = LayerKit.rotation(-pose.earL, about: layout.earPivotL)
        earR.transform = LayerKit.rotation(pose.earR, about: layout.earPivotR)
        whiskersL.transform = LayerKit.rotation(-pose.whiskers * 0.35, about: CGPoint(x: 80, y: 72))
        whiskersR.transform = LayerKit.rotation(pose.whiskers * 0.35, about: CGPoint(x: 120, y: 72))

        // Eyes.
        let open = clamp(pose.eyeOpen, 0, 1.3)
        let wide = 1 + max(0, open - 1) * 0.45
        for e in eyes {
            e.group.transform = LayerKit.scale(wide, wide, about: e.center)
            let pc = e.center + CGPoint(x: pose.gaze.dx * 1.9, y: pose.gaze.dy * 1.3)
            e.pupil.path = LayerKit.ellipse(pc, lerp(1.0, 4.3, pose.pupil), lerp(4.7, 4.5, pose.pupil))
            let gc = e.center + CGPoint(x: 1.9 + pose.gaze.dx * 0.5, y: -2.4 + pose.gaze.dy * 0.4)
            e.glint.path = LayerKit.ellipse(gc, 1.1, 1.1)
            // Upper lid comes down from the top; its edge curves gently.
            let top = e.center.y - 5.8, h: CGFloat = 11.6
            let lidY = top + (1 - min(open, 1)) * h
            let lid = CGMutablePath()
            lid.move(to: CGPoint(x: e.center.x - 7, y: top - 3))
            lid.addLine(to: CGPoint(x: e.center.x + 7, y: top - 3))
            lid.addLine(to: CGPoint(x: e.center.x + 7, y: lidY - 0.6))
            lid.addQuadCurve(to: CGPoint(x: e.center.x - 7, y: lidY - 0.6), control: CGPoint(x: e.center.x, y: lidY + 1.6))
            lid.closeSubpath()
            e.lid.path = lid
            e.group.isHidden = open < 0.12
        }
        closedEyes.isHidden = open >= 0.12

        // Mouth and tongue.
        let mo = clamp(pose.mouthOpen, 0, 1)
        mouthClosed.isHidden = mo > 0.06
        mouthOpen.isHidden = mo <= 0.06
        if mo > 0.06 {
            let center = CGPoint(x: 100, y: 74.2 + 2.6 * mo)
            let rx = 2.4 + 2.6 * mo, ry = 0.7 + 4.4 * mo
            mouthOpen.path = LayerKit.ellipse(center, rx, ry)
            tongue.path = LayerKit.ellipse(CGPoint(x: 100, y: center.y + ry * 0.5), rx * 0.62, ry * 0.42)
            tongue.isHidden = false
        } else if pose.tongue > 0.05 {
            tongue.path = LayerKit.ellipse(CGPoint(x: 100, y: 76.2 + pose.tongue * 0.8), 2.1, 1.1 + pose.tongue * 1.0)
            tongue.isHidden = false
        } else {
            tongue.isHidden = true
        }

        // Arms and paws.
        for paw in Paw.allCases {
            guard let parts = arms[paw] else { continue }
            let pp = pose.paw(paw)
            parts.fur.path = LayerKit.taperedLimb(from: pp.shoulder, through: pp.elbow, to: pp.target,
                                                  startWidth: 11, endWidth: 8.4)
            let squash = clamp(pp.press, 0, 1)
            parts.paw.path = LayerKit.ellipse(pp.target, 5.5 * (1 + 0.1 * squash), 4.1 * (1 - 0.16 * squash))
            let toes = CGMutablePath()
            for dx in [CGFloat(-2.1), 2.1] {
                toes.move(to: CGPoint(x: pp.target.x + dx * 0.9, y: pp.target.y + 3.3))
                toes.addLine(to: CGPoint(x: pp.target.x + dx * 0.9, y: pp.target.y + 1.7))
            }
            parts.toes.path = toes
        }

        // Sleepy z's.
        if pose.zzz {
            let now = CACurrentMediaTime()
            if now - lastZ > 1.35 {
                lastZ = now
                spawnZ(at: CGPoint(x: 126 + pose.headOffset.dx, y: 42 + pose.headOffset.dy * 0.6))
            }
        }
    }

    // MARK: - Internals

    private static func earPath(left: Bool, inner: Bool) -> CGPath {
        let s: CGFloat = left ? 1 : -1
        let x = { (v: CGFloat) in 100 - s * (100 - v) }
        let p = CGMutablePath()
        if inner {
            p.move(to: CGPoint(x: x(75.5), y: 40))
            p.addLine(to: CGPoint(x: x(73.5), y: 25.5))
            p.addQuadCurve(to: CGPoint(x: x(76), y: 24.6), control: CGPoint(x: x(73.6), y: 23))
            p.addLine(to: CGPoint(x: x(88), y: 36))
        } else {
            p.move(to: CGPoint(x: x(72), y: 47))
            p.addLine(to: CGPoint(x: x(69), y: 22))
            p.addQuadCurve(to: CGPoint(x: x(74.5), y: 18.8), control: CGPoint(x: x(69), y: 16))
            p.addLine(to: CGPoint(x: x(94), y: 37))
        }
        p.closeSubpath()
        return p
    }

    private func spawnZ(at point: CGPoint) {
        let z = CATextLayer()
        z.actions = LayerKit.noActions
        z.string = "z"
        z.font = NSFont.systemFont(ofSize: 8, weight: .bold)
        z.fontSize = 8
        z.alignmentMode = .center
        z.foregroundColor = palette.zzz.cgColor
        LayerKit.upright(z, frame: CGRect(x: point.x - 5, y: point.y - 6, width: 10, height: 11))
        z.contentsScale = contentsScale
        z.opacity = 0
        fx.addSublayer(z)
        let move = CABasicAnimation(keyPath: "transform")
        let flip = LayerKit.flipY
        move.fromValue = NSValue(caTransform3D: CATransform3DConcat(CATransform3DConcat(flip, CATransform3DMakeScale(0.6, 0.6, 1)), CATransform3DIdentity))
        move.toValue = NSValue(caTransform3D: CATransform3DConcat(CATransform3DConcat(flip, CATransform3DMakeScale(1.25, 1.25, 1)), CATransform3DMakeTranslation(10, -22, 0)))
        let fade = CAKeyframeAnimation(keyPath: "opacity")
        fade.values = [0, 0.85, 0]
        fade.keyTimes = [0, 0.25, 1]
        let group = CAAnimationGroup()
        group.animations = [move, fade]
        group.duration = 2.6
        group.timingFunction = CAMediaTimingFunction(name: .easeOut)
        CATransaction.begin()
        CATransaction.setCompletionBlock { [weak z] in z?.removeFromSuperlayer() }
        z.add(group, forKey: "zzz")
        CATransaction.commit()
    }

    private func applyPalette() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        let p = palette
        shadow.colors = [p.shadow.cgColor, CGColor(gray: 0, alpha: 0)]
        for l in [bodyShape, headShape, earLShape, earRShape] {
            l.fillColor = p.fur.cgColor
            l.strokeColor = p.rim.cgColor
            l.lineWidth = 0.9
        }
        if p.hasPatches {
            earLShape.fillColor = p.patchA.cgColor
            earRShape.fillColor = p.patchB.cgColor
        }
        tailRim.strokeColor = p.rim.cgColor
        tailRim.lineWidth = 9.4
        tailRim.fillColor = nil
        tailFur.strokeColor = (p.hasPatches ? p.patchA : p.fur).cgColor
        tailFur.lineWidth = 7.6
        tailFur.fillColor = nil
        earLInner.fillColor = p.earInner.cgColor
        earRInner.fillColor = p.earInner.cgColor
        chest.fillColor = p.muzzle.cgColor
        chest.isHidden = !p.hasMuzzle
        muzzle.fillColor = p.muzzle.cgColor
        muzzle.isHidden = !p.hasMuzzle
        stripes.strokeColor = p.stripe.cgColor
        stripes.lineWidth = 1.8
        stripes.fillColor = nil
        stripes.isHidden = !p.hasStripes

        let hp = CGMutablePath()
        hp.addPath(LayerKit.ellipse(CGPoint(x: 80, y: 44), 19, 15))
        hp.addPath(LayerKit.ellipse(CGPoint(x: 124, y: 74), 11, 9))
        headPatches.path = hp
        headPatches.fillColor = p.patchA.cgColor
        headPatches.isHidden = !p.hasPatches
        let bp = CGMutablePath()
        bp.addPath(LayerKit.ellipse(CGPoint(x: 120, y: 112), 16, 13))
        bp.addPath(LayerKit.ellipse(CGPoint(x: 74, y: 128), 10, 9))
        bodyPatches.path = bp
        bodyPatches.fillColor = p.patchB.cgColor
        bodyPatches.isHidden = !p.hasPatches

        for e in eyes {
            e.iris.fillColor = p.iris.cgColor
            e.pupil.fillColor = p.pupil.cgColor
            e.glint.fillColor = p.glint.cgColor
            e.lid.fillColor = p.fur.cgColor
        }
        closedEyes.strokeColor = p.lidLine.cgColor
        nose.fillColor = p.nose.cgColor
        mouthClosed.strokeColor = p.mouth.cgColor
        mouthOpen.fillColor = p.mouthInside.cgColor
        tongue.fillColor = p.tongue.cgColor
        whiskersL.strokeColor = p.whisker.cgColor
        whiskersR.strokeColor = p.whisker.cgColor

        for parts in arms.values {
            parts.fur.fillColor = p.fur.cgColor
            parts.fur.strokeColor = p.rim.cgColor
            parts.paw.fillColor = p.fur.cgColor
            parts.paw.strokeColor = p.rim.cgColor
            parts.toes.strokeColor = p.toe.cgColor
        }
        keyboard.setPalette(p)
        accessories.apply(theme.accessory, palette: p)
        LayerKit.setContentsScale(accessories.head, contentsScale)
        LayerKit.setContentsScale(accessories.neck, contentsScale)
    }
}
