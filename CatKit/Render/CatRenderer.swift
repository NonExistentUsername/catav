import AppKit
import QuartzCore

/// Draws the cat with Core Animation. The tree mirrors the rig; `apply(_:)` only updates
/// transforms and a few small paths (forelegs, tail, eyelids, mouth) each frame.
///
/// Visual language: planes are separated by value, not outlines. The body is a shade darker
/// than the head and forelegs, one directional rim light traces only the outer silhouette, and
/// soft gradients give volume.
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
    /// Night's dimming now (0 … 1, in 1/32 steps).
    private var night: CGFloat = 0
    private let size: CGSize

    private let canvas: CALayer
    private let shadowGroup: CALayer
    private let contactShadow: CAShapeLayer, ambientShadow: CAShapeLayer

    // Rim light: one gradient masked by strokes of every silhouette part. The fills are drawn on
    // top, so only the outer half of each stroke — the true outer silhouette — stays visible.
    private let rimGradient = CAGradientLayer()
    private let rimMask: CALayer
    private let rimTail: CAShapeLayer, rimBody: CAShapeLayer, rimHeadGroup: CALayer
    private let rimEarL: CAShapeLayer, rimEarR: CAShapeLayer, rimHead: CAShapeLayer

    private let tailFill: CAShapeLayer
    private let bodyGroup: CALayer, bodyShape: CAShapeLayer, bodyVolume: CAGradientLayer
    private let bodyPatches: CAShapeLayer, chest: CAShapeLayer
    private let headGroup: CALayer, headShape: CAShapeLayer, headVolume: CAGradientLayer
    private let headPatches: CALayer, headPatchA: CAShapeLayer, headPatchB: CAShapeLayer
    private let stripes: CAShapeLayer, muzzle: CAShapeLayer
    private let earL: CALayer, earR: CALayer, earLShape: CAShapeLayer, earRShape: CAShapeLayer
    private let earLInner: CAShapeLayer, earRInner: CAShapeLayer
    private var eyes: [EyeParts] = []
    private let closedEyes: CAShapeLayer
    private let happyEyes: CAShapeLayer
    private let nose: CAShapeLayer, mouthClosed: CAShapeLayer, mouthOpen: CAShapeLayer
    private let tongue: CAShapeLayer, fangs: CAShapeLayer
    private let whiskersL: CAShapeLayer, whiskersR: CAShapeLayer
    private let keyboard: KeyboardLayers
    private let accessories: AccessoryLayers
    private let armsGroup: CALayer
    /// The head, arms and what the paws hold: everything drawn over the keyboard. Cut off at the
    /// keyboard's top edge while the cat ducks behind it.
    private let upper: CALayer
    private let upperCut: CAShapeLayer
    /// The shadow, outline, tail and body: drawn behind the keyboard, cut off at its top edge while
    /// the cat ducks so nothing shows below it (the tail can still peek up over it).
    private let lower: CALayer
    private let lowerCut: CAShapeLayer
    /// How far the cat drops when fully ducked: enough to take the ear tips, and a Santa hat's tip,
    /// below the keyboard's top edge.
    static let duckDistance: CGFloat = 104
    /// While the cat starts to duck, the cut-off starts this far below the keyboard's top edge (under
    /// the resting paws) and rises to it, so the paws slip behind the edge instead of being sliced.
    static let cutStartsBelow: CGFloat = 8
    private var arms: [Paw: ArmParts] = [:]
    private let fx: CALayer
    /// Where props come from, and the ones drawn so far (created on first sight).
    private let catalog: BehaviorCatalog
    /// A container per anchor: scene parts between the body and the keyboard, head parts on top of
    /// the head, paw parts above the paws (moved with each paw from its rest position).
    private let propsScene: CALayer, propsHead: CALayer, propsPawL: CALayer, propsPawR: CALayer
    private let propsBackdrop: CALayer, propsForeground: CALayer, propsOnKeyboard: CALayer
    private let propsEarL: CALayer, propsEarR: CALayer, propsNeck: CALayer
    private var propDrawings: [PropID: any PropDrawing] = [:]
    private var lastZ: CFTimeInterval = 0
    private var zIndex = 0
    private var contentsScale: CGFloat = 2
    private var displayScale: CGFloat = 0.9
    private weak var lastBubble: CALayer?

    private struct EyeParts {
        let center: CGPoint
        let side: CGFloat // −1 left, +1 right
        let group: CALayer
        let iris: CAShapeLayer, pupil: CAShapeLayer, glint: CAShapeLayer, glint2: CAShapeLayer
        let lid: CAShapeLayer, lidEdge: CAShapeLayer, lowerLid: CAShapeLayer
        /// A soft glow around the eye at night (behind the eye, unmasked).
        let glow: CAShapeLayer
    }

    private struct ArmParts {
        let container: CALayer
        let fill: CAGradientLayer
        let limbMask: CAShapeLayer, pawMask: CAShapeLayer
        let edge: CAShapeLayer, edgeMask: CAShapeLayer, toes: CAShapeLayer
    }

    static let irisRX: CGFloat = 6.2, irisRY: CGFloat = 6.4

    static let headPath: CGPath = {
        let head = LayerKit.ellipse(CGPoint(x: 100, y: 62), 32, 27)
        let tufts = CGMutablePath()
        for s in [CGFloat(-1), 1] {
            tufts.move(to: CGPoint(x: 100 + s * 29.5, y: 66))
            tufts.addLine(to: CGPoint(x: 100 + s * 35.0, y: 72.5))
            tufts.addLine(to: CGPoint(x: 100 + s * 30.6, y: 73.2))
            tufts.addLine(to: CGPoint(x: 100 + s * 32.6, y: 77.6))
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

    public init(geometry: KeyboardGeometry, theme: CatTheme, layout: CatLayout = .standard,
                catalog: BehaviorCatalog = .standard) {
        self.layout = layout
        self.catalog = catalog
        self.geometry = geometry
        self.theme = theme
        palette = theme.palette
        size = layout.canvas
        let c = layout.canvas

        rootLayer.actions = LayerKit.noActions
        canvas = LayerKit.group(c)
        rootLayer.addSublayer(canvas)

        // Grounding shadows under the keyboard (static → rasterized once).
        shadowGroup = LayerKit.group(c)
        contactShadow = LayerKit.shape(c)
        ambientShadow = LayerKit.shape(c)
        for s in [ambientShadow, contactShadow] {
            s.fillColor = nil
            s.shadowColor = CGColor(gray: 0, alpha: 1)
            s.shadowOffset = .zero
            shadowGroup.addSublayer(s)
        }
        shadowGroup.shouldRasterize = true
        propsBackdrop = LayerKit.group(c)
        canvas.addSublayer(propsBackdrop)
        canvas.addSublayer(shadowGroup)   // the keyboard's ground shadow: never cut while ducking
        lower = LayerKit.group(c)
        canvas.addSublayer(lower)
        upperCut = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
        lowerCut = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))

        // Rim light.
        rimMask = LayerKit.group(c)
        rimTail = LayerKit.shape(c)
        rimBody = LayerKit.shape(c)
        rimHeadGroup = LayerKit.group(c)
        rimEarL = LayerKit.shape(c)
        rimEarR = LayerKit.shape(c)
        rimHead = LayerKit.shape(c)
        for s in [rimTail, rimBody, rimEarL, rimEarR, rimHead] {
            s.fillColor = nil
            s.strokeColor = CGColor(gray: 0, alpha: 1)
        }
        rimBody.path = Self.bodyPath
        rimHead.path = Self.headPath
        rimEarL.path = Self.earPath(left: true, inner: false)
        rimEarR.path = Self.earPath(left: false, inner: false)
        rimMask.addSublayer(rimTail)
        rimMask.addSublayer(rimBody)
        rimHeadGroup.addSublayer(rimEarL)
        rimHeadGroup.addSublayer(rimEarR)
        rimHeadGroup.addSublayer(rimHead)
        rimMask.addSublayer(rimHeadGroup)
        rimGradient.anchorPoint = .zero
        rimGradient.frame = CGRect(origin: .zero, size: c)
        rimGradient.actions = LayerKit.noActions
        rimGradient.startPoint = CGPoint(x: 0.15, y: 0)
        rimGradient.endPoint = CGPoint(x: 0.85, y: 1)
        rimGradient.mask = rimMask
        lower.addSublayer(rimGradient)

        tailFill = LayerKit.shape(c)
        lower.addSublayer(tailFill)

        // Body (behind the keyboard).
        bodyGroup = LayerKit.group(c)
        bodyShape = LayerKit.shape(c)
        bodyShape.path = Self.bodyPath
        bodyVolume = Self.volumeLayer(for: Self.bodyPath, in: CGRect(x: 56, y: 80, width: 88, height: 64))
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
        bodyGroup.addSublayer(bodyVolume)
        lower.addSublayer(bodyGroup)
        propsScene = LayerKit.group(c)
        canvas.addSublayer(propsScene)

        accessories = AccessoryLayers(layout: layout)
        bodyGroup.addSublayer(accessories.neck)
        propsNeck = LayerKit.group(c)
        bodyGroup.addSublayer(propsNeck)

        keyboard = KeyboardLayers(geometry: geometry, layout: layout, palette: palette)
        canvas.addSublayer(keyboard.container)
        propsOnKeyboard = LayerKit.group(c)
        canvas.addSublayer(propsOnKeyboard)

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
        propsEarL = LayerKit.group(c)
        propsEarR = LayerKit.group(c)
        earL.addSublayer(propsEarL)
        earR.addSublayer(propsEarR)
        headGroup.addSublayer(earL)
        headGroup.addSublayer(earR)

        headShape = LayerKit.shape(c)
        headShape.path = Self.headPath
        headGroup.addSublayer(headShape)
        headPatches = LayerKit.group(c)
        let headMask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
        headMask.path = Self.headPath
        headPatches.mask = headMask
        headPatchA = LayerKit.shape(c)
        headPatchB = LayerKit.shape(c)
        let pa = CGMutablePath()
        pa.addPath(LayerKit.ellipse(.zero, 21, 17),
                   transform: CGAffineTransform(rotationAngle: -0.35).concatenating(CGAffineTransform(translationX: 78, y: 43)))
        headPatchA.path = pa
        headPatchB.path = LayerKit.ellipse(CGPoint(x: 121, y: 45), 13, 10)
        headPatches.addSublayer(headPatchA)
        headPatches.addSublayer(headPatchB)
        headGroup.addSublayer(headPatches)
        headVolume = Self.volumeLayer(for: Self.headPath, in: CGRect(x: 62, y: 34, width: 76, height: 56))
        headGroup.addSublayer(headVolume)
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
        muzzle.path = LayerKit.ellipse(CGPoint(x: 100, y: 75), 11.5, 7.4)
        headGroup.addSublayer(muzzle)

        closedEyes = LayerKit.shape(c)
        let ce = CGMutablePath()
        for e in [layout.eyeL, layout.eyeR] {
            ce.move(to: CGPoint(x: e.x - 4.6, y: e.y + 0.6))
            ce.addQuadCurve(to: CGPoint(x: e.x + 4.6, y: e.y + 0.6), control: CGPoint(x: e.x, y: e.y + 4.4))
        }
        closedEyes.path = ce
        closedEyes.fillColor = nil
        closedEyes.lineWidth = 1.4
        happyEyes = LayerKit.shape(c)
        let he = CGMutablePath()
        for e in [layout.eyeL, layout.eyeR] {
            he.move(to: CGPoint(x: e.x - 4.6, y: e.y + 1.4))
            he.addQuadCurve(to: CGPoint(x: e.x + 4.6, y: e.y + 1.4), control: CGPoint(x: e.x, y: e.y - 3.0))
        }
        happyEyes.path = he
        happyEyes.fillColor = nil
        happyEyes.lineWidth = 1.5
        happyEyes.opacity = 0

        nose = LayerKit.shape(c)
        let np = CGMutablePath()
        np.move(to: CGPoint(x: 97.2, y: 70.5))
        np.addQuadCurve(to: CGPoint(x: 102.8, y: 70.5), control: CGPoint(x: 100, y: 69.7))
        np.addQuadCurve(to: CGPoint(x: 100, y: 73.9), control: CGPoint(x: 101.2, y: 73.3))
        np.addQuadCurve(to: CGPoint(x: 97.2, y: 70.5), control: CGPoint(x: 98.8, y: 73.3))
        nose.path = np
        mouthClosed = LayerKit.shape(c)
        let mp = CGMutablePath()
        mp.move(to: CGPoint(x: 100, y: 73.9))
        mp.addQuadCurve(to: CGPoint(x: 95.5, y: 76.5), control: CGPoint(x: 99, y: 77.1))
        mp.move(to: CGPoint(x: 100, y: 73.9))
        mp.addQuadCurve(to: CGPoint(x: 104.5, y: 76.5), control: CGPoint(x: 101, y: 77.1))
        mouthClosed.path = mp
        mouthClosed.fillColor = nil
        mouthClosed.lineWidth = 1.1
        mouthOpen = LayerKit.shape(c)
        tongue = LayerKit.shape(c)
        fangs = LayerKit.shape(c)
        whiskersL = LayerKit.shape(c)
        whiskersR = LayerKit.shape(c)
        whiskersL.path = Self.whiskerPath(side: -1)
        whiskersR.path = Self.whiskerPath(side: 1)
        for w in [whiskersL, whiskersR] { w.fillColor = nil; w.lineWidth = 0.9 }

        headGroup.addSublayer(mouthOpen)
        headGroup.addSublayer(tongue)
        headGroup.addSublayer(fangs)
        for (center, side) in [(layout.eyeL, CGFloat(-1)), (layout.eyeR, CGFloat(1))] {
            let g = LayerKit.group(c)
            let content = LayerKit.group(c)
            let mask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
            mask.path = LayerKit.ellipse(center, Self.irisRX, Self.irisRY)
            content.mask = mask
            let iris = LayerKit.shape(c)
            iris.path = LayerKit.ellipse(center, Self.irisRX, Self.irisRY)
            let parts = EyeParts(center: center, side: side, group: g, iris: iris, pupil: LayerKit.shape(c),
                                 glint: LayerKit.shape(c), glint2: LayerKit.shape(c), lid: LayerKit.shape(c),
                                 lidEdge: LayerKit.shape(c), lowerLid: LayerKit.shape(c), glow: LayerKit.shape(c))
            parts.glow.path = LayerKit.ellipse(center, Self.irisRX + 0.6, Self.irisRY + 0.6)
            parts.glow.shadowRadius = 3.2
            parts.glow.shadowOpacity = 0.95
            parts.glow.shadowOffset = .zero
            parts.glow.opacity = 0
            g.addSublayer(parts.glow)
            parts.lidEdge.fillColor = nil
            parts.lidEdge.lineWidth = 0.9
            parts.glint2.opacity = 0.6
            for l in [parts.iris, parts.pupil, parts.glint, parts.glint2, parts.lowerLid, parts.lid, parts.lidEdge] {
                content.addSublayer(l)
            }
            g.addSublayer(content)
            headGroup.addSublayer(g)
            eyes.append(parts)
        }
        headGroup.addSublayer(closedEyes)
        headGroup.addSublayer(happyEyes)
        headGroup.addSublayer(nose)
        headGroup.addSublayer(mouthClosed)
        headGroup.addSublayer(whiskersL)
        headGroup.addSublayer(whiskersR)
        headGroup.addSublayer(accessories.head)
        propsHead = LayerKit.group(c)
        headGroup.addSublayer(propsHead)
        upper = LayerKit.group(c)
        canvas.addSublayer(upper)
        upper.addSublayer(headGroup)

        // Forelegs: each a gradient (shoulder shade → fur) masked by leg + paw, plus a dark
        // edge only along the lower side. Ordered by depth so a nearer paw draws on top.
        armsGroup = LayerKit.group(c)
        for paw in Paw.allCases {
            let container = LayerKit.group(c)
            let fill = CAGradientLayer()
            fill.anchorPoint = .zero
            fill.frame = CGRect(origin: .zero, size: c)
            fill.actions = LayerKit.noActions
            let maskGroup = LayerKit.group(c)
            let limbMask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
            let pawMask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
            maskGroup.addSublayer(limbMask)
            maskGroup.addSublayer(pawMask)
            fill.mask = maskGroup
            let edge = LayerKit.shape(c)
            edge.fillColor = nil
            edge.lineWidth = 1.1
            let edgeMask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
            edgeMask.path = CGPath(rect: CGRect(origin: .zero, size: c), transform: nil)
            edge.mask = edgeMask
            let toes = LayerKit.shape(c)
            toes.fillColor = nil
            toes.lineWidth = 0.8
            container.addSublayer(fill)
            container.addSublayer(edge)
            container.addSublayer(toes)
            armsGroup.addSublayer(container)
            arms[paw] = ArmParts(container: container, fill: fill, limbMask: limbMask, pawMask: pawMask, edge: edge,
                                 edgeMask: edgeMask, toes: toes)
        }
        upper.addSublayer(armsGroup)

        propsPawL = LayerKit.group(c)
        propsPawR = LayerKit.group(c)
        upper.addSublayer(propsPawL)
        upper.addSublayer(propsPawR)
        fx = LayerKit.group(c)
        canvas.addSublayer(fx)
        propsForeground = LayerKit.group(c)
        canvas.addSublayer(propsForeground)

        layoutShadows()
        applyPalette()
        apply(Pose(layout: layout))
    }

    // MARK: - Public API

    public func layout(bounds: CGRect, scale: CGFloat) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        rootLayer.frame = bounds
        let k = bounds.width / size.width
        displayScale = k
        // Canvas is y-down; flip it into the (y-up) layer space here so on-screen and
        // offscreen rendering agree. Text layers counter-flip themselves (LayerKit.upright).
        canvas.position = CGPoint(x: 0, y: bounds.height)
        canvas.transform = CATransform3DMakeScale(k, -k, 1)
        contentsScale = scale * k
        LayerKit.setContentsScale(canvas, contentsScale)
        upperCut.contentsScale = contentsScale   // masks aren't reached while detached
        lowerCut.contentsScale = contentsScale
        shadowGroup.rasterizationScale = contentsScale
        // Key labels are specks at Small; keep them quiet at Medium so the pop-up carries the letter.
        keyboard.setLabelOpacity(bounds.width < 160 ? 0 : (bounds.width < 220 ? 0.55 : 1))
        CATransaction.commit()
    }

    public func setTheme(_ t: CatTheme) {
        theme = t
        palette = t.palette.dimmed(by: night)
        applyPalette()
        for d in propDrawings.values {
            d.retheme(t)
            for part in d.parts { LayerKit.setContentsScale(part.layer, contentsScale) }   // redrawn sublayers stay sharp
        }
    }

    public func setGeometry(_ g: KeyboardGeometry) {
        geometry = g
        keyboard.setGeometry(g)
        // Prop drawings were made for the old keyboard: drop them, they're made again next frame.
        for d in propDrawings.values { for part in d.parts { part.layer.removeFromSuperlayer() } }
        propDrawings.removeAll()
        layoutShadows()
        LayerKit.setContentsScale(keyboard.container, contentsScale)
    }

    public func setLabels(_ labels: [KeyCode: String]) { keyboard.setLabels(labels) }

    public func setKey(_ code: KeyCode, down: Bool) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        keyboard.setDown(code, down)
        CATransaction.commit()
    }

    /// Floats a bubble with the typed character above the key — at least 9 pt on screen.
    public func pop(_ text: String, over code: KeyCode) {
        guard !text.isEmpty, let rect = keyboard.frame(of: code) else { return }
        // The previous bubble yields quickly so bubbles never stack.
        if let old = lastBubble {
            let fade = CABasicAnimation(keyPath: "opacity")
            fade.fromValue = old.presentation()?.opacity ?? 1
            fade.toValue = 0
            fade.duration = 0.12
            old.removeAnimation(forKey: "pop")
            old.opacity = 0
            old.add(fade, forKey: "yield")
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.13) { [weak old] in old?.removeFromSuperlayer() }
        }
        let fontSize = max(9.5, 9 / max(displayScale, 0.1))
        let font = Self.roundedFont(size: fontSize, weight: .bold)
        let textWidth = (text as NSString).size(withAttributes: [.font: font]).width
        let h = fontSize * 1.45, w = max(h, textWidth + 10)
        let tail: CGFloat = 2.4
        let tip = CGPoint(x: rect.midX, y: rect.minY - 4)

        let bubble = CAShapeLayer()
        bubble.name = "pop"
        bubble.actions = LayerKit.noActions
        bubble.anchorPoint = CGPoint(x: 0.5, y: 1)
        bubble.bounds = CGRect(x: 0, y: 0, width: w, height: h + tail)
        bubble.position = tip
        let path = CGMutablePath()
        path.addRoundedRect(in: CGRect(x: 0, y: 0, width: w, height: h), cornerWidth: h / 2, cornerHeight: h / 2)
        path.move(to: CGPoint(x: w / 2 - 2.6, y: h - 0.5))
        path.addLine(to: CGPoint(x: w / 2, y: h + tail))
        path.addLine(to: CGPoint(x: w / 2 + 2.6, y: h - 0.5))
        path.closeSubpath()
        bubble.path = path
        bubble.fillColor = palette.popupFill.cgColor
        bubble.shadowPath = path
        bubble.shadowColor = CGColor(gray: 0, alpha: 1)
        bubble.shadowOpacity = 0.3
        bubble.shadowRadius = 2
        bubble.shadowOffset = CGSize(width: 0, height: 1)
        let label = CATextLayer()
        label.actions = LayerKit.noActions
        label.string = text
        label.font = font
        label.fontSize = fontSize
        label.alignmentMode = .center
        label.foregroundColor = palette.popupText.cgColor
        LayerKit.upright(label, frame: CGRect(x: 0, y: (h - fontSize * 1.22) / 2 + 0.2, width: w, height: fontSize * 1.25))
        bubble.addSublayer(label)
        LayerKit.setContentsScale(bubble, contentsScale)
        fx.addSublayer(bubble)
        lastBubble = bubble

        let t = { (s: CGFloat, dy: CGFloat) in
            NSValue(caTransform3D: CATransform3DConcat(CATransform3DMakeScale(s, s, 1), CATransform3DMakeTranslation(0, dy, 0)))
        }
        let move = CAKeyframeAnimation(keyPath: "transform")
        move.values = [t(0.6, 6), t(1.07, -0.5), t(1, 0), t(1, 0), t(0.98, -2)]
        move.keyTimes = [0, 0.2, 0.32, 0.74, 1]
        let fade = CAKeyframeAnimation(keyPath: "opacity")
        fade.values = [0, 1, 1, 1, 0]
        fade.keyTimes = [0, 0.12, 0.32, 0.74, 1]
        let group = CAAnimationGroup()
        group.animations = [move, fade]
        group.duration = 0.77
        bubble.opacity = 0
        CATransaction.begin()
        CATransaction.setCompletionBlock { [weak bubble] in bubble?.removeFromSuperlayer() }
        bubble.add(group, forKey: "pop")
        CATransaction.commit()
    }

    public func apply(_ unducked: Pose) {
        let pose = ducked(unducked)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        applyProps(pose)

        // Body: lean, lift, breathing, curl.
        var bt = LayerKit.scale(1 + 0.012 * pose.breath + pose.bodySquash * 0.06,
                                1 + 0.022 * pose.breath - pose.bodySquash * 0.18, about: layout.bodyBase)
        bt = CATransform3DConcat(bt, LayerKit.rotation(layout.leanAngle(pose.bodyLean), about: layout.bodyBase))
        bt = CATransform3DConcat(bt, LayerKit.translation(pose.bodyLean * 0.25, pose.bodyLift))
        bodyGroup.transform = bt
        rimBody.transform = bt

        // Tail: tapered, and never dropping out of sight behind the keyboard.
        let tuck = clamp(pose.tailTuck, 0, 1)
        let tailRoot = CGPoint.lerp(layout.tailBase, CGPoint(x: 128, y: 104), tuck)
        let tailStart = layout.leaned(tailRoot, lean: pose.bodyLean) + CGPoint(x: 0, y: pose.bodyLift + pose.bodySquash * 6)
        var pts = [tailStart]
        var p = tailStart
        for (i, a) in pose.tailAngles.enumerated() {
            p = p + CGPoint(x: cos(a), y: sin(a)) * layout.tailSegmentLength
            if i >= 2 { p.y = min(p.y, 107.5) }
            pts.append(p)
        }
        let tailPath = LayerKit.taperedStroke(through: pts, startWidth: 8, endWidth: 4.6)
        tailFill.path = tailPath
        rimTail.path = tailPath

        // Head.
        var ht = LayerKit.rotation(pose.headTilt, about: layout.headPivot)
        ht = CATransform3DConcat(ht, LayerKit.translation(pose.headOffset.dx, pose.headOffset.dy))
        headGroup.transform = ht
        rimHeadGroup.transform = ht
        // Ears rotate within a natural range; flattened ears drop and spread ("airplane ears").
        let eL = clamp(pose.earL, -0.35, 0.6), eR = clamp(pose.earR, -0.35, 0.6)
        let earLT = CATransform3DConcat(LayerKit.rotation(-eL, about: layout.earPivotL),
                                        LayerKit.translation(-1.2 * max(eL, 0), 2.0 * max(eL, 0)))
        let earRT = CATransform3DConcat(LayerKit.rotation(eR, about: layout.earPivotR),
                                        LayerKit.translation(1.2 * max(eR, 0), 2.0 * max(eR, 0)))
        earL.transform = earLT
        earR.transform = earRT
        rimEarL.transform = earLT
        rimEarR.transform = earRT
        whiskersL.transform = LayerKit.rotation(-pose.whiskers * 0.35, about: CGPoint(x: 86, y: 74))
        whiskersR.transform = LayerKit.rotation(pose.whiskers * 0.35, about: CGPoint(x: 114, y: 74))

        // Eyes: iris + slit pupil, an upper lid that can tilt, a lower lid for content squints.
        let open = clamp(pose.eyeOpen, 0, 1.3)
        let wide = 1 + max(0, open - 1) * 0.45
        let smile = clamp(pose.eyeSmile, 0, 1)
        let visibleOpen = min(open, 1)
        for e in eyes {
            e.group.transform = LayerKit.scale(wide, wide, about: e.center)
            let pc = e.center + CGPoint(x: pose.gaze.dx * 1.9, y: pose.gaze.dy * 1.3)
            e.pupil.path = LayerKit.ellipse(pc, lerp(1.2, 4.9, pose.pupil) * lerp(0.5, 1, visibleOpen), 5.4)
            let g = CGPoint(x: pose.gaze.dx * 0.4, y: pose.gaze.dy * 0.3)
            e.glint.path = LayerKit.ellipse(e.center + CGPoint(x: 2.2, y: -2.8) + g, 1.3, 1.3)
            e.glint2.path = LayerKit.ellipse(e.center + CGPoint(x: -1.6, y: 2.4) + g, 0.55, 0.55)

            let top = e.center.y - Self.irisRY, h = Self.irisRY * 2
            let lidY = top + (1 - visibleOpen) * h
            let lid = CGMutablePath()
            lid.move(to: CGPoint(x: e.center.x - 8, y: top - 4))
            lid.addLine(to: CGPoint(x: e.center.x + 8, y: top - 4))
            lid.addLine(to: CGPoint(x: e.center.x + 8, y: lidY - 0.6))
            lid.addQuadCurve(to: CGPoint(x: e.center.x - 8, y: lidY - 0.6), control: CGPoint(x: e.center.x, y: lidY + 1.8))
            lid.closeSubpath()
            let edge = CGMutablePath()
            edge.move(to: CGPoint(x: e.center.x + 8, y: lidY - 0.6))
            edge.addQuadCurve(to: CGPoint(x: e.center.x - 8, y: lidY - 0.6), control: CGPoint(x: e.center.x, y: lidY + 1.8))
            // Positive tilt drops the outer corners (sleepy); negative lifts them (focused).
            let tilt = LayerKit.rotation(e.side * pose.lidTilt, about: e.center)
            e.lid.path = lid
            e.lidEdge.path = edge
            e.lid.transform = tilt
            e.lidEdge.transform = tilt
            e.lidEdge.opacity = visibleOpen > 0.95 ? 0.45 : 1

            let bottom = e.center.y + Self.irisRY
            let lowY = bottom - smile * 0.5 * h
            let low = CGMutablePath()
            low.move(to: CGPoint(x: e.center.x - 8, y: bottom + 4))
            low.addLine(to: CGPoint(x: e.center.x + 8, y: bottom + 4))
            low.addLine(to: CGPoint(x: e.center.x + 8, y: lowY + 1.5 * smile))
            low.addQuadCurve(to: CGPoint(x: e.center.x - 8, y: lowY + 1.5 * smile), control: CGPoint(x: e.center.x, y: lowY - 3.4 * smile))
            low.closeSubpath()
            e.lowerLid.path = low
            e.lowerLid.isHidden = smile < 0.02
            e.group.isHidden = open < 0.1
        }
        // A content squint reads as "^ ^", never as a glowering slit.
        let content = clamp((smile - 0.2) / 0.2, 0, 1) * clamp((0.8 - open) / 0.3, 0, 1)
        happyEyes.opacity = Float(content)
        for e in eyes { e.group.opacity = Float(1 - content) }
        closedEyes.isHidden = open >= 0.1 || content > 0.5

        // Mouth: a soft trapezoid when yawning, with tongue and two small fangs.
        let mo = clamp(pose.mouthOpen, 0, 1)
        mouthClosed.isHidden = mo > 0.06
        mouthOpen.isHidden = mo <= 0.06
        fangs.isHidden = mo <= 0.5
        if mo > 0.06 {
            let top: CGFloat = 74.3
            let a = 3 + 4 * mo, b = 2 + 2.4 * mo, hgt = 1.5 + 8.5 * mo
            let r = min(2.5, hgt / 2.5)
            let tl = CGPoint(x: 100 - a, y: top), tr = CGPoint(x: 100 + a, y: top)
            let br = CGPoint(x: 100 + b, y: top + hgt), bl = CGPoint(x: 100 - b, y: top + hgt)
            let m = CGMutablePath()
            m.move(to: CGPoint(x: 100, y: top))
            m.addArc(tangent1End: tr, tangent2End: br, radius: r)
            m.addArc(tangent1End: br, tangent2End: bl, radius: r)
            m.addArc(tangent1End: bl, tangent2End: tl, radius: r)
            m.addArc(tangent1End: tl, tangent2End: tr, radius: r)
            m.closeSubpath()
            mouthOpen.path = m
            tongue.path = LayerKit.ellipse(CGPoint(x: 100, y: top + hgt - 2.2 * mo * 0.7), 0.65 * b, 2.2 * mo)
            tongue.isHidden = false
            let f = CGMutablePath()
            for x in [tl.x + 1.8, tr.x - 1.8] {
                f.move(to: CGPoint(x: x - 0.65, y: top + 0.4))
                f.addLine(to: CGPoint(x: x + 0.65, y: top + 0.4))
                f.addLine(to: CGPoint(x: x, y: top + 2.4))
                f.closeSubpath()
            }
            fangs.path = f
        } else if pose.tongue > 0.05 {
            tongue.path = LayerKit.ellipse(CGPoint(x: 100, y: 77.6 + pose.tongue * 0.8), 2.1, 1.1 + pose.tongue * 1.0)
            tongue.isHidden = false
        } else {
            tongue.isHidden = true
        }

        // Forelegs and paws.
        for paw in Paw.allCases {
            guard let parts = arms[paw] else { continue }
            let pp = pose.paw(paw)
            let d = layout.depth(atY: pp.target.y)
            let scale = pose.pawScale
            let squash = clamp(pp.press, 0, 1)
            let raised = pp.target.y < pp.shoulder.y - 4
            let endWidth = layout.pawEndWidth * d * min(scale, 1.15)
            parts.container.zPosition = pp.target.y
            let control = Self.bowControl(shoulder: pp.shoulder, paw: pp.target, side: paw)
            let limb = LayerKit.taperedLimb(from: pp.shoulder, through: control, to: pp.target,
                                            startWidth: layout.upperArmWidth, endWidth: endWidth)
            parts.limbMask.path = limb
            var u = (pp.target - pp.shoulder).normalized
            if u == .zero { u = CGPoint(x: 0, y: 1) }
            let v = CGPoint(x: -u.y, y: u.x)
            let rx: CGFloat, ry: CGFloat
            if raised {
                // A "mitten": rounded paw with three toe bumps, pointing away from the shoulder,
                // flat fur with a light outline so it reads against the face.
                rx = 7.0 * scale; ry = 6.0 * scale
                let mitten = LayerKit.mitten(center: pp.target, along: u, rx: rx, ry: ry)
                parts.pawMask.path = mitten
                parts.fill.colors = [palette.fur.cgColor, palette.fur.cgColor]
                parts.edge.path = limb.union(mitten)
                parts.edge.strokeColor = palette.raisedEdge.cgColor
                parts.edge.lineWidth = 1.0
                parts.edgeMask.path = CGPath(rect: CGRect(x: 0, y: 0, width: size.width, height: max(pp.shoulder.y - 3, 0)), transform: nil)
                parts.toes.strokeColor = palette.raisedEdge.cgColor
            } else {
                rx = 6.4 * d * scale * (1 + 0.1 * squash); ry = 4.8 * d * scale * (1 - 0.16 * squash)
                parts.pawMask.path = LayerKit.ellipse(pp.target, rx, ry)
                parts.fill.colors = [palette.furShade.cgColor, palette.fur.cgColor]
                parts.edge.path = LayerKit.limbEdge(from: pp.shoulder, through: control, to: pp.target,
                                                    startWidth: layout.upperArmWidth, endWidth: endWidth, rx: rx, ry: ry)
                parts.edge.strokeColor = palette.armEdge.cgColor
                parts.edge.lineWidth = 1.1
                parts.edgeMask.path = CGPath(rect: CGRect(origin: .zero, size: size), transform: nil)
                parts.toes.strokeColor = palette.toe.cgColor
            }
            parts.fill.startPoint = CGPoint(x: pp.shoulder.x / size.width, y: pp.shoulder.y / size.height)
            let blend = CGPoint.lerp(pp.shoulder, pp.target, 0.3)
            parts.fill.endPoint = CGPoint(x: blend.x / size.width, y: blend.y / size.height)
            // Toe notches run along the leg: down on the keyboard, up when raised.
            let toes = CGMutablePath()
            for side in [CGFloat(-1.8), 1.8] {
                toes.move(to: pp.target + u * (0.35 * ry) + v * (side * d * scale))
                toes.addLine(to: pp.target + u * (0.9 * ry) + v * (side * d * scale))
            }
            parts.toes.path = toes
        }

        updateZzz(pose)
    }

    /// Sleepy z's drift up from beside the head.
    private func updateZzz(_ pose: Pose) {
        guard pose.zzz else { return }
        let now = CACurrentMediaTime()
        if now - lastZ > 1.35 {
            lastZ = now
            spawnZ(at: CGPoint(x: 126 + pose.headOffset.dx, y: 42 + pose.headOffset.dy * 0.6))
        }
    }

    // MARK: - Internals

    /// The foreleg recedes into depth: drawn from shoulder to paw with a gentle outward bow,
    /// never folded at a visible elbow.
    private static func bowControl(shoulder s: CGPoint, paw: CGPoint, side: Paw) -> CGPoint {
        let d = paw - s
        let l = d.length
        var n = CGPoint(x: -d.y, y: d.x).normalized
        if (side == .left && n.x > 0) || (side == .right && n.x < 0) { n = n * -1 }
        let bow = clamp(0.1 * l, 1, 3.5)
        return CGPoint.lerp(s, paw, 0.5) + n * bow
    }

    private static func earPath(left: Bool, inner: Bool) -> CGPath {
        let s: CGFloat = left ? 1 : -1
        let x = { (v: CGFloat) in 100 - s * (100 - v) }
        let p = CGMutablePath()
        // Bases run deep under the head so a rotated (flattened) ear never shows a flat cut.
        if inner {
            p.move(to: CGPoint(x: x(75), y: 46))
            p.addLine(to: CGPoint(x: x(73.3), y: 28.5))
            p.addQuadCurve(to: CGPoint(x: x(75.8), y: 27.3), control: CGPoint(x: x(73.3), y: 25.8))
            p.addLine(to: CGPoint(x: x(89.5), y: 39.5))
            p.addLine(to: CGPoint(x: x(90), y: 46))
        } else {
            p.move(to: CGPoint(x: x(71.5), y: 55))
            p.addLine(to: CGPoint(x: x(69.6), y: 26))
            p.addQuadCurve(to: CGPoint(x: x(73.5), y: 22.5), control: CGPoint(x: x(69.6), y: 20.3))
            p.addLine(to: CGPoint(x: x(95), y: 38))
            p.addLine(to: CGPoint(x: x(95.5), y: 50))
        }
        p.closeSubpath()
        return p
    }

    private static func whiskerPath(side s: CGFloat) -> CGPath {
        let p = CGMutablePath()
        let x = { (v: CGFloat) in 100 + s * (100 - v) }
        for (root, tip) in [(CGPoint(x: x(86), y: 72.5), CGPoint(x: x(61), y: 70)),
                            (CGPoint(x: x(86), y: 75.5), CGPoint(x: x(62), y: 79.5))] {
            p.move(to: root)
            p.addQuadCurve(to: tip, control: CGPoint(x: (root.x + tip.x) / 2, y: (root.y + tip.y) / 2 + 3))
        }
        return p
    }

    /// A soft top-light / bottom-shade overlay clipped to `path`.
    private static func volumeLayer(for path: CGPath, in frame: CGRect) -> CAGradientLayer {
        let g = CAGradientLayer()
        g.anchorPoint = .zero
        g.frame = frame
        g.actions = LayerKit.noActions
        g.startPoint = CGPoint(x: 0.5, y: 0)
        g.endPoint = CGPoint(x: 0.5, y: 1)
        g.locations = [0, 0.55, 0.65, 1]
        let mask = CAShapeLayer()
        mask.anchorPoint = .zero
        mask.frame = CGRect(origin: .zero, size: frame.size)
        var t = CGAffineTransform(translationX: -frame.minX, y: -frame.minY)
        mask.path = path.copy(using: &t)
        mask.fillColor = CGColor(gray: 0, alpha: 1)
        mask.actions = LayerKit.noActions
        g.mask = mask
        return g
    }

    private func layoutShadows() {
        let base = layout.keyboardBase(geometry)
        let contact = CGRect(x: base.minX + 3, y: base.maxY + 0.5, width: base.width - 6, height: 3)
        contactShadow.shadowPath = CGPath(roundedRect: contact, cornerWidth: 1.5, cornerHeight: 1.5, transform: nil)
        contactShadow.shadowOpacity = 0.35
        contactShadow.shadowRadius = 1.5
        let ambient = CGRect(x: base.minX - 2, y: base.maxY - 6, width: base.width + 4, height: 14)
        ambientShadow.shadowPath = CGPath(roundedRect: ambient, cornerWidth: 7, cornerHeight: 7, transform: nil)
        ambientShadow.shadowOpacity = 0.18
        ambientShadow.shadowRadius = 6
    }

    static func roundedFont(size: CGFloat, weight: NSFont.Weight) -> NSFont {
        let base = NSFont.systemFont(ofSize: size, weight: weight)
        guard let d = base.fontDescriptor.withDesign(.rounded) else { return base }
        return NSFont(descriptor: d, size: size) ?? base
    }

    private func spawnZ(at point: CGPoint) {
        let sizes: [CGFloat] = [6, 8, 10]
        let fontSize = sizes[zIndex % sizes.count]
        zIndex += 1
        let z = CATextLayer()
        z.actions = LayerKit.noActions
        z.string = "z"
        z.font = Self.roundedFont(size: fontSize, weight: .semibold)
        z.fontSize = fontSize
        z.alignmentMode = .center
        z.foregroundColor = palette.zzz.cgColor
        LayerKit.upright(z, frame: CGRect(x: point.x - 6, y: point.y - 7, width: 12, height: fontSize * 1.3))
        z.contentsScale = contentsScale
        z.opacity = 0
        fx.addSublayer(z)
        let move = CABasicAnimation(keyPath: "transform")
        let flip = LayerKit.flipY
        move.fromValue = NSValue(caTransform3D: CATransform3DConcat(flip, CATransform3DMakeScale(0.7, 0.7, 1)))
        move.toValue = NSValue(caTransform3D: CATransform3DConcat(CATransform3DConcat(flip, CATransform3DMakeScale(1.15, 1.15, 1)),
                                                                   CATransform3DMakeTranslation(9, -20, 0)))
        let fade = CAKeyframeAnimation(keyPath: "opacity")
        fade.values = [0, 1, 0]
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

    /// Night (0 … 1): the fur and keyboard dim, the eyes glow. Applied only when it changes, in
    /// 1/32 steps (a dusk takes about forty minutes).
    public func setNight(_ n: CGFloat) {
        let q = (min(1, max(0, n)) * 32).rounded() / 32
        guard q != night else { return }
        night = q
        palette = theme.palette.dimmed(by: q)
        applyPalette()
    }

    private func applyPalette() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        let p = palette

        rimGradient.colors = [p.rimTop.cgColor, p.rimBottom.cgColor]
        let rimWidth: CGFloat = theme.increaseContrast ? 4.0 : 2.6
        for s in [rimTail, rimBody, rimEarL, rimEarR, rimHead] { s.lineWidth = rimWidth }

        bodyShape.fillColor = p.furShade.cgColor
        tailFill.fillColor = (p.hasPatches ? p.patchA : p.furShade).cgColor
        headShape.fillColor = p.fur.cgColor
        headShape.strokeColor = p.chinLine.cgColor
        headShape.lineWidth = 0.9
        earLShape.fillColor = (p.hasPatches ? p.patchA : p.fur).cgColor
        earRShape.fillColor = (p.hasPatches ? p.patchB : p.fur).cgColor
        earLInner.fillColor = p.earInner.cgColor
        earRInner.fillColor = p.earInner.cgColor
        for v in [headVolume, bodyVolume] {
            v.colors = [p.volumeLight.cgColor, CGColor(gray: 0, alpha: 0), CGColor(gray: 0, alpha: 0), p.volumeShade.cgColor]
        }
        chest.fillColor = p.muzzle.cgColor
        chest.isHidden = !p.hasMuzzle
        muzzle.fillColor = p.muzzle.cgColor
        muzzle.isHidden = !p.hasMuzzle
        stripes.strokeColor = p.stripe.cgColor
        stripes.lineWidth = 1.8
        stripes.fillColor = nil
        stripes.isHidden = !p.hasStripes

        headPatches.isHidden = !p.hasPatches
        headPatchA.fillColor = p.patchA.cgColor
        headPatchB.fillColor = p.patchB.cgColor
        bodyPatches.path = LayerKit.ellipse(CGPoint(x: 118, y: 98), 15, 10)
        bodyPatches.fillColor = p.patchA.cgColor
        bodyPatches.isHidden = !p.hasPatches

        for e in eyes {
            e.glow.fillColor = { var c = p.iris; c.a = 0.35; return c }().cgColor
            e.glow.shadowColor = p.iris.cgColor
            e.glow.opacity = Float(min(1, night / NightEyesModule.dim))
            e.iris.fillColor = p.iris.cgColor
            e.pupil.fillColor = p.pupil.cgColor
            e.glint.fillColor = p.glint.cgColor
            e.glint2.fillColor = p.glint.cgColor
            e.lid.fillColor = p.fur.cgColor
            e.lowerLid.fillColor = p.fur.cgColor
            e.lidEdge.strokeColor = p.lidEdge.cgColor
        }
        closedEyes.strokeColor = p.lidLine.cgColor
        happyEyes.strokeColor = p.lidLine.cgColor
        nose.fillColor = p.nose.cgColor
        mouthClosed.strokeColor = p.mouth.cgColor
        mouthOpen.fillColor = p.mouthInside.cgColor
        tongue.fillColor = p.tongue.cgColor
        fangs.fillColor = CGColor(gray: 0.95, alpha: 1)
        whiskersL.strokeColor = p.whisker.cgColor
        whiskersR.strokeColor = p.whisker.cgColor

        for parts in arms.values {
            parts.fill.colors = [p.furShade.cgColor, p.fur.cgColor]
            parts.edge.strokeColor = p.armEdge.cgColor
            parts.toes.strokeColor = p.toe.cgColor
        }
        keyboard.setPalette(p)
        accessories.apply(theme.accessory, palette: p)
        LayerKit.setContentsScale(accessories.head, contentsScale)
        LayerKit.setContentsScale(accessories.neck, contentsScale)
    }

    // MARK: - Props

    /// The keyboard's lighting from props (tests).
    var keyboardBacklight: CGFloat { keyboard.backlight }
    var litKeys: [KeyCode: RGBA] { keyboard.lit }
    /// Night's dimming now (tests).
    var nightAmount: CGFloat { night }
    /// The eyes' night glow (tests).
    var eyeGlowOpacity: CGFloat { CGFloat(eyes.first?.glow.opacity ?? 0) }
    func keyFill(_ code: KeyCode) -> CGColor? { keyboard.keys[code]?.shape.fillColor }
    var underglowOpacity: Float { keyboard.underglow.isHidden ? 0 : keyboard.underglow.opacity }
    var underglowHasShadowPath: Bool { keyboard.underglow.shadowPath != nil }
    func legendColor(_ code: KeyCode) -> CGColor? { keyboard.keys[code]?.label.foregroundColor }
    var legendRepaints: Int { keyboard.legendRepaints }
    func setLighting(backlight: CGFloat, keys: [KeyCode: RGBA]) { keyboard.setLighting(backlight: backlight, keys: keys) }
    func labelShadowOpacity(_ code: KeyCode) -> Float { keyboard.keys[code]?.label.shadowOpacity ?? 0 }

    /// The cat lowered by `duck` (body, head, arms, paws), with what's drawn over the keyboard cut off
    /// at its top edge while it ducks. Unducked, the pose is untouched and nothing is masked.
    private func ducked(_ pose: Pose) -> Pose {
        guard pose.duck > 0.001 else {
            if upper.mask != nil { upper.mask = nil; lower.mask = nil }
            return pose
        }
        let drop = pose.duck * Self.duckDistance
        var p = pose
        p.bodyLift += drop
        p.headOffset.dy += drop
        for paw in [\Pose.pawL, \Pose.pawR] {
            p[keyPath: paw].target.y += drop
            p[keyPath: paw].shoulder.y += drop
            p[keyPath: paw].elbow.y += drop
        }
        let rise = min(1, pose.duck / 0.15)
        let top = layout.keyboardBase(geometry).minY + 1.5 + Self.cutStartsBelow * (1 - rise * rise * (3 - 2 * rise))
        let clip = CGRect(x: -100, y: -200, width: layout.canvas.width + 200, height: top + 200)
        if upperCut.path?.boundingBox != clip {
            upperCut.path = CGPath(rect: clip, transform: nil)
            lowerCut.path = upperCut.path
        }
        if upper.mask == nil {
            upperCut.contentsScale = contentsScale
            lowerCut.contentsScale = contentsScale
            upper.mask = upperCut
            lower.mask = lowerCut
        }
        return p
    }

    /// Where the head's pivot is drawn, in canvas units; and the cut-off while ducking (tests).
    var headPosition: CGPoint { canvas.convert(layout.headPivot, from: headGroup) }
    var upperMask: CGRect? { upper.mask == nil ? nil : upperCut.path?.boundingBox }
    var cutScale: CGFloat { upperCut.contentsScale }
    func canvasPoint(_ p: CGPoint, from layer: CALayer) -> CGPoint { canvas.convert(p, from: layer) }
    /// Whether anything above the keyboard's ground shadow masks it (tests).
    var keyboardShadowMasked: Bool {
        var l: CALayer? = shadowGroup
        while let layer = l, layer !== canvas { if layer.mask != nil { return true }; l = layer.superlayer }
        return false
    }

    /// Whether the theme's own neck accessory (scarf, bow tie) is drawn (tests).
    var themeNeckShown: Bool { !accessories.neck.isHidden }

    /// A prop's drawing, if it has been drawn (tests).
    func propDrawing(_ id: PropID) -> (any PropDrawing)? { propDrawings[id] }

    private func applyProps(_ pose: Pose) {
        let props = pose.props
        guard !props.isEmpty || !propDrawings.isEmpty else { return }
        let dl = pose.pawL.target - layout.restPawL, dr = pose.pawR.target - layout.restPawR
        propsPawL.transform = LayerKit.translation(dl.x, dl.y)
        propsPawR.transform = LayerKit.translation(dr.x, dr.y)
        for p in props {
            let drawing: any PropDrawing
            if let d = propDrawings[p.id] {
                drawing = d
            } else if let order = catalog.props.firstIndex(where: { $0.id == p.id }) {
                drawing = catalog.props[order].makeDrawing(PropScene(layout: layout, geometry: geometry))
                drawing.retheme(theme)
                for part in drawing.parts {
                    LayerKit.setContentsScale(part.layer, contentsScale)
                    insert(part.layer, into: container(part.anchor), order: order)
                }
                propDrawings[p.id] = drawing
            } else {
                continue
            }
            for part in drawing.parts { part.layer.isHidden = false }
            drawing.apply(p)
        }
        for (id, d) in propDrawings where !props.contains(where: { $0.id == id }) {
            for part in d.parts { part.layer.isHidden = true }
        }
        // Props that light the keyboard: the brightest backlight, every lit key.
        var backlight: CGFloat = 0
        var litKeys: [KeyCode: RGBA] = [:]
        for p in props {
            guard let l = propDrawings[p.id]?.lighting else { continue }
            backlight = max(backlight, l.backlight)
            if !l.keys.isEmpty { litKeys.merge(l.keys) { _, later in later } }
        }
        keyboard.setLighting(backlight: backlight, keys: litKeys)
        // Props that light the scene (night): the darkest wins.
        setNight(props.reduce(0) { n, p in max(n, propDrawings[p.id]?.sceneLight?.night ?? 0) })
        // Something worn at the neck stands in for the theme's scarf or bow tie.
        let neckWorn = props.contains { p in propDrawings[p.id]?.parts.contains { $0.anchor == .neck } ?? false }
        if accessories.neck.isHidden != neckWorn { accessories.neck.isHidden = neckWorn }
    }

    private static let propOrderKey = "catavPropOrder"

    /// Adds a prop's part so the parts in a container stack in catalog order (a later prop on top),
    /// whichever appeared first: the Santa hat stays over headphones put on after it.
    private func insert(_ layer: CALayer, into box: CALayer, order: Int) {
        layer.setValue(order, forKey: Self.propOrderKey)
        if let above = box.sublayers?.firstIndex(where: { ($0.value(forKey: Self.propOrderKey) as? Int ?? -1) > order }) {
            box.insertSublayer(layer, at: UInt32(above))
        } else {
            box.addSublayer(layer)
        }
    }

    private func container(_ anchor: PropAnchor) -> CALayer {
        switch anchor {
        case .scene: propsScene
        case .head: propsHead
        case .leftPaw: propsPawL
        case .rightPaw: propsPawR
        case .backdrop: propsBackdrop
        case .foreground: propsForeground
        case .onKeyboard: propsOnKeyboard
        case .leftEar: propsEarL
        case .rightEar: propsEarR
        case .neck: propsNeck
        }
    }

}
