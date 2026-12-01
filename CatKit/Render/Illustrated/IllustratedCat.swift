import QuartzCore

/// The illustrator's cat, animated by `Pose`. Every part is an image layer inside a canvas-sized
/// group (so transforms use canvas coordinates, like the code-drawn renderer). Per frame only
/// transforms and opacities change; images are re-rendered only on theme or size changes.
///
/// `container` sits behind the keyboard (tail, body, upper arms, chest). `pawContainer` sits in
/// front of it and holds the forearms, paws and the head, so the chin covers the tops of the legs
/// while raised paws (waving, covering the eyes, washing) come in front of the face.
@MainActor
public final class IllustratedCat {
    public let container: CALayer
    public let pawContainer: CALayer

    private let library: ArtLibrary
    private let layout: CatLayout
    private var theme: CatTheme = .ink
    private var pixelsPerUnit: CGFloat = 2

    private var images: [String: CALayer] = [:]
    private var groups: [String: CALayer] = [:]
    private let bodyGroup: CALayer, chestGroup: CALayer, headGroup: CALayer
    /// Whole-head alternates (sleeping, yawning) are drawn where they end up, ears included, so
    /// they don't take the awake head's offset and tilt.
    private let altHeadGroup: CALayer
    private var eyeContent: [String: CALayer] = [:]
    private var lastPawState: [Paw: PawState] = [:]
    private var raisedSide: [String: Bool] = [:]

    private var manifest: ArtManifest { library.manifest }
    private func pivot(_ id: String) -> CGPoint? { manifest.pivots[id] }

    public init(library: ArtLibrary, layout: CatLayout) {
        self.library = library
        self.layout = layout
        let c = layout.canvas
        container = LayerKit.group(c)
        pawContainer = LayerKit.group(c)
        bodyGroup = LayerKit.group(c)
        chestGroup = LayerKit.group(c)
        headGroup = LayerKit.group(c)
        altHeadGroup = LayerKit.group(c)

        func add(_ id: String, to parent: CALayer, ownGroup: Bool = false) {
            guard let part = manifest.part(id) else { return }
            let img = CALayer()
            img.actions = LayerKit.noActions
            img.frame = part.frame
            img.contentsGravity = .resize
            images[id] = img
            if ownGroup {
                let g = LayerKit.group(c)
                g.addSublayer(img)
                groups[id] = g
                parent.addSublayer(g)
            } else {
                parent.addSublayer(img)
            }
        }

        // Behind the keyboard.
        for i in 1...6 { add("tail-\(i)", to: container, ownGroup: true) }
        add("body", to: bodyGroup)
        add("body-sleep", to: bodyGroup)
        container.addSublayer(bodyGroup)
        add("upperarm-L", to: container, ownGroup: true)
        add("upperarm-R", to: container, ownGroup: true)
        add("chest", to: chestGroup)
        container.addSublayer(chestGroup)

        // In front of the keyboard.
        for side in ["L", "R"] {
            add("forearm-\(side)", to: pawContainer, ownGroup: true)
            for s in PawState.allCases { add("paw-\(s.rawValue)-\(side)", to: pawContainer, ownGroup: true) }
        }
        add("ear-L", to: headGroup, ownGroup: true)
        add("ear-R", to: headGroup, ownGroup: true)
        for id in ["head-sleep", "head-yawn"] { add(id, to: altHeadGroup) }
        for id in ["head", "muzzle"] { add(id, to: headGroup) }
        for side in ["L", "R"] {
            add("eye-\(side)-socket", to: headGroup)
            let content = LayerKit.group(c)
            for e in ["iris", "pupil", "glint", "lid-upper", "lid-lower"] { add("eye-\(side)-\(e)", to: content) }
            if let socket = manifest.part("eye-\(side)-socket") {
                let mask = CALayer()
                mask.frame = socket.frame
                mask.contentsGravity = .resize
                content.mask = mask
            }
            eyeContent[side] = content
            headGroup.addSublayer(content)
            add("eye-\(side)-closed", to: headGroup)
            add("eye-\(side)-happy", to: headGroup)
        }
        for id in ["nose", "mouth-closed", "mouth-open", "mouth-yawn", "tongue-lick"] { add(id, to: headGroup) }
        add("whiskers-L", to: headGroup, ownGroup: true)
        add("whiskers-R", to: headGroup, ownGroup: true)
        // Optional art: coat markings / variants ride on the part they're named after; accessories on the head.
        for part in manifest.parts where part.id.hasPrefix("marks-") || part.id.hasPrefix("coat-") || part.id.hasPrefix("acc-") {
            add(part.id, to: host(forOptional: part.id))
        }
        pawContainer.addSublayer(altHeadGroup)
        pawContainer.addSublayer(headGroup)
        refreshImages()
    }

    // MARK: - Public

    public func setTheme(_ t: CatTheme) {
        guard t != theme else { return }
        theme = t
        refreshImages()
    }

    public func setPixelsPerUnit(_ k: CGFloat) {
        guard abs(k - pixelsPerUnit) > 0.01 else { return }
        pixelsPerUnit = k
        refreshImages()
    }

    /// For tests and tools.
    public func layer(_ part: String) -> CALayer? { images[part] }

    /// Where a bone part's drawn proximal and distal pivots are now, in canvas units.
    public func mappedPivots(_ part: String) -> (CGPoint, CGPoint) {
        guard let (p0, p1) = bonePivots(part), let g = groups[part] else { return (.zero, .zero) }
        let m = CATransform3DGetAffineTransform(g.transform)
        return (p0.applying(m), p1.applying(m))
    }

    public func apply(_ pose: Pose) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }

        // Body: breathing, curl, lean (same model as the code-drawn cat).
        var bt = LayerKit.scale(1 + 0.012 * pose.breath + pose.bodySquash * 0.06,
                                1 + 0.022 * pose.breath - pose.bodySquash * 0.18, about: layout.bodyBase)
        bt = CATransform3DConcat(bt, LayerKit.rotation(layout.leanAngle(pose.bodyLean), about: layout.bodyBase))
        bt = CATransform3DConcat(bt, LayerKit.translation(pose.bodyLean * 0.25 + pose.purr, pose.bodyLift))
        bodyGroup.transform = bt
        chestGroup.transform = bt
        let sleep = manifest.has("body-sleep") ? clamp(pose.sleepBlend, 0, 1) : 0
        images["body"]?.opacity = Float(1 - sleep)
        images["body-sleep"]?.opacity = Float(sleep)

        applyTail(pose)

        // Legs: each bone part maps its drawn pivots onto the solved joints.
        for (paw, side) in [(Paw.left, "L"), (Paw.right, "R")] {
            let pp = pose.paw(paw)
            mapBone("upperarm-\(side)", from: pp.shoulder, to: pp.elbow)
            let raised = pp.state == .pads || pp.state == .groom || pp.target.y < pp.shoulder.y - 4
            setRaised(raised, side: side)
            // The paw drawing is centred on the key (or wherever the paw is aimed); the forearm then
            // runs from the elbow to where that drawing's wrist landed, so leg and paw always meet.
            var forearmTurn: CGFloat = 0
            if let e = pivot("pivot-elbow-\(side)"), let w = pivot("pivot-wrist-\(side)") {
                forearmTurn = angleDiff(atan2(pp.wrist.y - pp.elbow.y, pp.wrist.x - pp.elbow.x), atan2(w.y - e.y, w.x - e.x))
            }
            // Down on the keys the paw stays mostly upright; raised, it turns with the forearm.
            let pawTurn = raised ? forearmTurn : 0.35 * forearmTurn
            let s = pose.pawScale * layout.depth(atY: pp.target.y)
            let press = clamp(pp.press, 0, 1)
            var wristNow = pp.wrist
            for state in PawState.allCases {
                let id = "paw-\(state.rawValue)-\(side)"
                guard let g = groups[id], let f = manifest.part(id)?.frame else { continue }
                var t = LayerKit.translation(-f.midX, -f.midY)
                t = CATransform3DConcat(t, CATransform3DMakeScale(s * (1 + 0.04 * press), s * (1 - 0.06 * press), 1))
                t = CATransform3DConcat(t, CATransform3DMakeRotation(pawTurn, 0, 0, 1))
                t = CATransform3DConcat(t, LayerKit.translation(pp.target.x, pp.target.y))
                g.transform = t
                if state == pp.state, let w = pivot("pivot-wrist-\(side)") {
                    wristNow = w.applying(CATransform3DGetAffineTransform(t))
                }
            }
            mapBone("forearm-\(side)", from: pp.elbow, to: wristNow)
            showPaw(pp.state, side: side, paw: paw)
        }

        // Head.
        var ht = LayerKit.rotation(pose.headTilt, about: layout.headPivot)
        ht = CATransform3DConcat(ht, LayerKit.translation(pose.headOffset.dx + pose.purr * 0.5, pose.headOffset.dy))
        headGroup.transform = ht
        let eL = clamp(pose.earL, -0.35, 0.6), eR = clamp(pose.earR, -0.35, 0.6)
        groups["ear-L"]?.transform = CATransform3DConcat(LayerKit.rotation(-eL, about: layout.earPivotL),
                                                         LayerKit.translation(-1.2 * max(eL, 0), 2.0 * max(eL, 0)))
        groups["ear-R"]?.transform = CATransform3DConcat(LayerKit.rotation(eR, about: layout.earPivotR),
                                                         LayerKit.translation(1.2 * max(eR, 0), 2.0 * max(eR, 0)))
        if let f = manifest.part("whiskers-L")?.frame {
            groups["whiskers-L"]?.transform = LayerKit.rotation(-pose.whiskers * 0.25, about: CGPoint(x: f.maxX, y: f.midY))
        }
        if let f = manifest.part("whiskers-R")?.frame {
            groups["whiskers-R"]?.transform = LayerKit.rotation(pose.whiskers * 0.25, about: CGPoint(x: f.minX, y: f.midY))
        }

        // Whole-head alternates replace the head and its face; without them the face parts carry it.
        let altSleep = manifest.has("head-sleep") ? clamp(pose.sleepBlend, 0, 1) : 0
        let altYawn = manifest.has("head-yawn") ? clamp(pose.yawn, 0, 1) : 0
        let alt = max(altSleep, altYawn)
        images["head"]?.opacity = Float(1 - alt)
        images["head-sleep"]?.opacity = Float(altSleep * (1 - altYawn))
        images["head-yawn"]?.opacity = Float(altYawn)
        let face = Float(1 - alt)
        for id in ["muzzle", "nose", "whiskers-L", "whiskers-R", "ear-L", "ear-R"] { images[id]?.opacity = face }
        altHeadGroup.transform = LayerKit.translation(pose.purr * 0.5, 0)

        applyEyes(pose, face: face)

        // Mouth.
        let open = smoothstep(0.1, 0.25, pose.mouthOpen)
        let yawnMouth = clamp(pose.yawn, 0, 1)
        images["mouth-yawn"]?.opacity = Float(yawnMouth) * face
        images["mouth-open"]?.opacity = Float(open * (1 - yawnMouth)) * face
        images["mouth-closed"]?.opacity = Float(1 - max(open, yawnMouth)) * face
        images["tongue-lick"]?.opacity = Float(clamp(pose.tongue, 0, 1)) * face

        // Optional parts follow the theme.
        for (id, l) in images {
            if id.hasPrefix("acc-") { l.isHidden = !id.hasPrefix("acc-\(theme.accessory.rawValue)") || theme.accessory == .none }
            if id.hasPrefix("marks-") || id.hasPrefix("coat-") {
                let coat = id.split(separator: "-").dropFirst().first.map(String.init) ?? ""
                l.isHidden = coat != theme.fur.rawValue
            }
        }
    }

    // MARK: - Parts

    private func applyEyes(_ pose: Pose, face: Float) {
        let open = clamp(pose.eyeOpen, 0, 1.3)
        let closed = 1 - smoothstep(0.05, 0.25, open)
        let happy = smoothstep(0.5, 0.8, pose.eyeSmile) * (1 - closed)
        for side in ["L", "R"] {
            let socket = manifest.part("eye-\(side)-socket")?.frame
            let h = socket?.height ?? 14
            let gaze = CGPoint(x: pose.gaze.dx * 2.2, y: pose.gaze.dy * 1.6)
            for e in ["iris", "glint"] {
                images["eye-\(side)-\(e)"]?.transform = CATransform3DMakeTranslation(gaze.x, gaze.y, 0)
            }
            if let pupil = images["eye-\(side)-pupil"] {
                var t = CATransform3DMakeScale(0.25 + 0.75 * clamp(pose.pupil, 0, 1), 1, 1)
                t = CATransform3DConcat(t, CATransform3DMakeTranslation(gaze.x, gaze.y, 0))
                pupil.transform = t
            }
            let tilt = clamp(pose.lidTilt, -0.4, 0.4) * (side == "L" ? -0.6 : 0.6)
            var lid = CATransform3DMakeRotation(tilt, 0, 0, 1)
            lid = CATransform3DConcat(lid, CATransform3DMakeTranslation(0, (1 - min(open, 1)) * h, 0))
            images["eye-\(side)-lid-upper"]?.transform = lid
            images["eye-\(side)-lid-lower"]?.transform = CATransform3DMakeTranslation(0, -clamp(pose.eyeSmile, 0, 1) * h * 0.45, 0)

            let openEye = Float((1 - closed) * (1 - happy)) * face
            let hideOpen = openEye < 0.01
            images["eye-\(side)-socket"]?.opacity = openEye
            images["eye-\(side)-socket"]?.isHidden = hideOpen
            eyeContent[side]?.opacity = openEye
            for e in ["iris", "pupil", "glint", "lid-upper", "lid-lower"] { images["eye-\(side)-\(e)"]?.isHidden = hideOpen }
            images["eye-\(side)-closed"]?.opacity = Float(closed) * face
            images["eye-\(side)-happy"]?.opacity = Float(happy) * face
        }
    }

    private func applyTail(_ pose: Pose) {
        let drawn = ((1...6).map { "pivot-tail-\($0)" } + ["pivot-tail-tip"]).compactMap { pivot($0) }
        guard drawn.count == 7 else { return }
        let tuck = clamp(pose.tailTuck, 0, 1)
        let root = CGPoint.lerp(layout.tailBase, layout.tailBase + CGPoint(x: -5, y: -18), tuck)
        var p = layout.leaned(root, lean: pose.bodyLean) + CGPoint(x: 0, y: pose.bodyLift + pose.bodySquash * 6)
        for i in 0..<6 {
            let len = drawn[i].distance(to: drawn[i + 1])
            let a = i < pose.tailAngles.count ? pose.tailAngles[i] : (pose.tailAngles.last ?? -1.2)
            let next = p + CGPoint(x: cos(a), y: sin(a)) * len
            mapBone("tail-\(i + 1)", from: p, to: next, drawnFrom: drawn[i], drawnTo: drawn[i + 1])
            p = next
        }
    }

    /// Maps a bone part so its drawn pivots land on `a` → `b` (rotation plus stretch along the
    /// bone). Returns how far the bone turned from its drawn angle.
    @discardableResult
    private func mapBone(_ id: String, from a: CGPoint, to b: CGPoint, drawnFrom p0: CGPoint? = nil, drawnTo p1: CGPoint? = nil) -> CGFloat {
        let given: (CGPoint, CGPoint)? = if let p0, let p1 { (p0, p1) } else { nil }
        guard let g = groups[id], let (q0, q1) = given ?? bonePivots(id) else { return 0 }
        let thetaDrawn = atan2(q1.y - q0.y, q1.x - q0.x), thetaNow = atan2(b.y - a.y, b.x - a.x)
        let s = q0.distance(to: q1) > 0.01 ? a.distance(to: b) / q0.distance(to: q1) : 1
        var t = LayerKit.translation(-q0.x, -q0.y)
        t = CATransform3DConcat(t, CATransform3DMakeRotation(-thetaDrawn, 0, 0, 1))
        t = CATransform3DConcat(t, CATransform3DMakeScale(s, 1, 1))
        t = CATransform3DConcat(t, CATransform3DMakeRotation(thetaNow, 0, 0, 1))
        t = CATransform3DConcat(t, LayerKit.translation(a.x, a.y))
        g.transform = t
        var turn = thetaNow - thetaDrawn
        while turn > .pi { turn -= 2 * .pi }
        while turn < -.pi { turn += 2 * .pi }
        return turn
    }

    /// a − b, wrapped into (−π, π].
    private func angleDiff(_ a: CGFloat, _ b: CGFloat) -> CGFloat {
        var d = a - b
        while d > .pi { d -= 2 * .pi }
        while d <= -.pi { d += 2 * .pi }
        return d
    }

    private func bonePivots(_ id: String) -> (CGPoint, CGPoint)? {
        let side = id.hasSuffix("-L") ? "L" : "R"
        if id.hasPrefix("upperarm-") { return pivot("pivot-shoulder-\(side)").flatMap { a in pivot("pivot-elbow-\(side)").map { (a, $0) } } }
        if id.hasPrefix("forearm-") { return pivot("pivot-elbow-\(side)").flatMap { a in pivot("pivot-wrist-\(side)").map { (a, $0) } } }
        if id.hasPrefix("tail-"), let i = Int(id.dropFirst(5)) {
            return pivot("pivot-tail-\(i)").flatMap { a in pivot(i < 6 ? "pivot-tail-\(i + 1)" : "pivot-tail-tip").map { (a, $0) } }
        }
        return nil
    }

    /// Raised paws (and their forearms) move in front of the head, resting ones behind the chin.
    /// Done by layer order, not zPosition, so offscreen rendering (snapshots, videos) agrees.
    private func setRaised(_ raised: Bool, side: String) {
        guard raisedSide[side] != raised else { return }
        raisedSide[side] = raised
        let ids = ["forearm-\(side)"] + PawState.allCases.map { "paw-\($0.rawValue)-\(side)" }
        for id in ids {
            guard let g = groups[id] else { continue }
            g.removeFromSuperlayer()
            if raised { pawContainer.addSublayer(g) } else { pawContainer.insertSublayer(g, below: altHeadGroup) }
        }
    }

    /// Shows exactly one paw drawing; a change of state cross-fades over 0.1 s.
    private func showPaw(_ state: PawState, side: String, paw: Paw) {
        let changed = lastPawState[paw] != state
        for s in PawState.allCases {
            guard let l = images["paw-\(s.rawValue)-\(side)"] else { continue }
            let target: Float = s == state ? 1 : 0
            if changed, lastPawState[paw] != nil, l.opacity != target {
                let fade = CABasicAnimation(keyPath: "opacity")
                fade.fromValue = l.opacity
                fade.toValue = target
                fade.duration = 0.1
                l.add(fade, forKey: "fade")
            }
            l.opacity = target
        }
        lastPawState[paw] = state
    }

    private func host(forOptional id: String) -> CALayer {
        if id.hasPrefix("acc-") { return headGroup }
        let base = id.split(separator: "-").dropFirst(2).joined(separator: "-")
        if base.hasPrefix("body") { return bodyGroup }
        if base.hasPrefix("chest") { return chestGroup }
        if let g = groups[base] { return g }
        return headGroup
    }

    private func refreshImages() {
        library.purge(keeping: theme, pixelsPerUnit: pixelsPerUnit)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for (id, l) in images {
            l.contents = library.image(part: id, theme: theme, pixelsPerUnit: pixelsPerUnit, flipped: true)
        }
        for (side, content) in eyeContent {
            content.mask?.contents = library.image(part: "eye-\(side)-socket", theme: theme, pixelsPerUnit: pixelsPerUnit, flipped: true)
        }
        CATransaction.commit()
    }

    private func smoothstep(_ a: CGFloat, _ b: CGFloat, _ x: CGFloat) -> CGFloat {
        let t = clamp((x - a) / (b - a), 0, 1)
        return t * t * (3 - 2 * t)
    }
}
