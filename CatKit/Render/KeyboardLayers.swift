import AppKit
import QuartzCore

/// The cat's little keyboard: body, keys with labels, and the F-key strip.
@MainActor
final class KeyboardLayers {
    let container: CALayer
    private let canvas: CGSize
    private let lip: CAShapeLayer
    private let body: CAShapeLayer
    private let strip: CAShapeLayer
    private let highlight: CAShapeLayer
    private let keyShades: CAShapeLayer
    private var labelOpacity: Float = 1
    private var stripSlots: [CAShapeLayer] = []
    private(set) var keys: [KeyCode: (shape: CAShapeLayer, label: CATextLayer, rect: CGRect)] = [:]
    private var labels: [KeyCode: String] = [:]
    private var palette: CatPalette
    private var geometry: KeyboardGeometry
    private let layout: CatLayout
    private(set) var down: Set<KeyCode> = []
    /// The backlight, 0 … 1, and keys lit in a color (`setLighting`).
    private(set) var backlight: CGFloat = 0
    /// How many times the legends were recolored for the backlight (tests).
    private(set) var legendRepaints = 0
    /// The backlight as the legends show it: in 16 steps, so a fading backlight recolors them only
    /// when the change is visible.
    private var legendStep: CGFloat = 0
    /// The palette's key colors, made once per palette (and the legend color once per step).
    private struct Colors { var key, keyEdge, label, down, downLabel, litLabel: CGColor; var legend: CGColor }
    private var colors: Colors?
    private(set) var lit: [KeyCode: RGBA] = [:]
    /// Light between the keycaps, under them.
    let underglow: CAShapeLayer
    /// The backlight's color, and a lit key's legend.
    static let glow = RGBA(0xF3F7FF)
    static let litLabel = RGBA(0x2B2210)

    var keyCount: Int { keys.count }

    init(geometry: KeyboardGeometry, layout: CatLayout, palette: CatPalette) {
        canvas = layout.canvas
        self.geometry = geometry
        self.layout = layout
        self.palette = palette
        container = LayerKit.group(layout.canvas)
        lip = LayerKit.shape(layout.canvas)
        body = LayerKit.shape(layout.canvas)
        strip = LayerKit.shape(layout.canvas)
        highlight = LayerKit.shape(layout.canvas)
        keyShades = LayerKit.shape(layout.canvas)
        underglow = LayerKit.shape(layout.canvas)
        underglow.isHidden = true
        // A soft spill: the gap light blurs a little past the keycaps.
        underglow.shadowColor = Self.glow.cgColor
        underglow.shadowOffset = .zero
        underglow.shadowRadius = 1.4
        underglow.shadowOpacity = 0.9
        container.addSublayer(lip)
        container.addSublayer(body)
        container.addSublayer(highlight)
        container.addSublayer(strip)
        container.addSublayer(underglow)
        container.addSublayer(keyShades)
        rebuild()
    }

    func setGeometry(_ g: KeyboardGeometry) {
        geometry = g
        rebuild()
    }

    func setPalette(_ p: CatPalette) {
        palette = p
        applyColors()
    }

    func setLabels(_ l: [KeyCode: String]) {
        labels = l
        for (code, k) in keys { k.label.string = label(for: code) }
        layoutLabels()
    }

    func frame(of code: KeyCode) -> CGRect? {
        if let k = keys[code] { return k.rect }
        if let slot = geometry.stripTarget(for: code) { return layout.canvasRect(keyRect: slot, geometry: geometry) }
        return nil
    }

    func setLabelOpacity(_ o: Float) {
        labelOpacity = o
        for k in keys.values { k.label.opacity = o }
    }

    /// Lights the keyboard (see `KeyboardLighting`); touches layers only for what changed.
    func setLighting(backlight b: CGFloat, keys newLit: [KeyCode: RGBA]) {
        let level = min(max(b, 0), 1)
        if abs(level - backlight) > 0.001 || (level == 0) != (backlight == 0) {
            backlight = level
            underglow.isHidden = level == 0
            underglow.opacity = Float(0.3 * level * backlightStrength)
            let step = (level * 16).rounded() / 16
            if step != legendStep { legendStep = step; applyBacklight() }
        }
        if newLit != lit {
            let changed = Set(newLit.keys).union(lit.keys)
            lit = newLit
            for code in changed { paint(code) }
        }
    }

    func setDown(_ code: KeyCode, _ isDown: Bool) {
        if isDown { down.insert(code) } else { down.remove(code) }
        if let k = keys[code] {
            if !isDown {
                let fade = CABasicAnimation(keyPath: "fillColor")
                fade.fromValue = palette.keyDown.cgColor
                fade.toValue = restingFill(code)
                fade.duration = 0.22
                fade.timingFunction = CAMediaTimingFunction(name: .easeOut)
                k.shape.add(fade, forKey: "release")
            }
            paint(code)
            k.label.opacity = isDown ? 1 : labelOpacity
            let t = isDown ? LayerKit.translation(0, 0.7) : CATransform3DIdentity
            k.shape.transform = t
            k.label.transform = CATransform3DConcat(LayerKit.flipY, t)
        } else if let slot = slotIndex(code) {
            stripSlots[slot].fillColor = isDown ? palette.keyDown.cgColor : nil
        }
    }

    // MARK: - Build

    private func rebuild() {
        keys.values.forEach { $0.shape.removeFromSuperlayer(); $0.label.removeFromSuperlayer() }
        stripSlots.forEach { $0.removeFromSuperlayer() }
        keys.removeAll()
        stripSlots.removeAll()
        down.removeAll()

        let base = layout.keyboardBase(geometry)
        body.path = CGPath(roundedRect: base, cornerWidth: 5.5, cornerHeight: 5, transform: nil)
        lip.path = CGPath(roundedRect: base.offsetBy(dx: 0, dy: 2.2), cornerWidth: 5.5, cornerHeight: 5, transform: nil)
        let hl = CGMutablePath()
        hl.move(to: CGPoint(x: base.minX + 5, y: base.minY + 0.7))
        hl.addLine(to: CGPoint(x: base.maxX - 5, y: base.minY + 0.7))
        highlight.path = hl
        highlight.lineWidth = 0.6
        highlight.fillColor = nil

        let stripRect = layout.canvasRect(keyRect: geometry.stripRect, geometry: geometry).insetBy(dx: 0.6, dy: 0)
        strip.path = CGPath(roundedRect: stripRect, cornerWidth: 1, cornerHeight: 1, transform: nil)
        for i in 0..<13 {
            let w = stripRect.width / 13
            let r = CGRect(x: stripRect.minX + CGFloat(i) * w + 0.3, y: stripRect.minY, width: w - 0.6, height: stripRect.height)
            let s = LayerKit.shape(canvas)
            s.path = CGPath(roundedRect: r, cornerWidth: 0.8, cornerHeight: 0.8, transform: nil)
            container.addSublayer(s)
            stripSlots.append(s)
        }

        for cap in geometry.keys {
            let r = layout.canvasRect(keyRect: cap.rect, geometry: geometry).insetBy(dx: 0.55, dy: 0.45)
            let shape = LayerKit.shape(canvas)
            shape.path = CGPath(roundedRect: r, cornerWidth: 1.7, cornerHeight: 1.5, transform: nil)
            shape.lineWidth = 0.35
            shape.shadowPath = shape.path
            shape.shadowRadius = 2.2
            shape.shadowOffset = .zero
            shape.shadowOpacity = 0
            let label = CATextLayer()
            LayerKit.configure(label, canvas)
            label.alignmentMode = .center
            label.truncationMode = .none
            label.string = self.label(for: cap.code)
            container.addSublayer(shape)
            container.addSublayer(label)
            keys[cap.code] = (shape, label, r)
        }
        let shades = CGMutablePath()
        for k in keys.values {
            shades.move(to: CGPoint(x: k.rect.minX + 1.2, y: k.rect.maxY - 0.25))
            shades.addLine(to: CGPoint(x: k.rect.maxX - 1.2, y: k.rect.maxY - 0.25))
        }
        keyShades.path = shades
        keyShades.lineWidth = 0.5
        keyShades.fillColor = nil
        let glow = CGMutablePath()
        for k in keys.values {
            glow.addRoundedRect(in: k.rect.insetBy(dx: -0.7, dy: -0.7), cornerWidth: 1.2, cornerHeight: 1.2)
        }
        underglow.path = glow
        underglow.shadowPath = glow   // a known shape: no offscreen pass for its soft edge
        layoutLabels()
        applyColors()
    }

    private func layoutLabels() {
        for (code, k) in keys {
            let text = (k.label.string as? String) ?? ""
            let size: CGFloat = text.count <= 1 && text.unicodeScalars.first.map({ CharacterSet.letters.contains($0) || CharacterSet.decimalDigits.contains($0) }) == true ? 4.6 : 3.4
            let weight: NSFont.Weight = text.count <= 1 ? .semibold : .medium
            k.label.font = NSFont.systemFont(ofSize: size, weight: weight)
            k.label.fontSize = size
            LayerKit.upright(k.label, frame: CGRect(x: k.rect.minX, y: k.rect.midY - size * 0.62, width: k.rect.width, height: size * 1.3))
            if down.contains(code) { k.label.transform = CATransform3DConcat(LayerKit.flipY, LayerKit.translation(0, 0.7)) }
            k.label.opacity = down.contains(code) ? 1 : labelOpacity
        }
    }

    private func applyColors() {
        body.fillColor = palette.kbBody.cgColor
        body.strokeColor = palette.kbEdge.cgColor
        body.lineWidth = 0.6
        lip.fillColor = palette.kbLip.cgColor
        strip.fillColor = palette.kbKey.cgColor
        strip.opacity = 0.55
        highlight.strokeColor = CGColor(gray: 1, alpha: palette.kbBody.r > 0.6 ? 0.7 : 0.10)
        keyShades.strokeColor = CGColor(gray: 0, alpha: 0.2)
        underglow.fillColor = Self.glow.cgColor
        colors = nil
        applyBacklight()
    }

    /// The key colors for this palette and backlight step.
    private var keyColors: Colors {
        if let c = colors { return c }
        let c = Colors(key: palette.kbKey.cgColor, keyEdge: palette.kbKeyEdge.cgColor, label: palette.kbLabel.cgColor,
                       down: palette.keyDown.cgColor, downLabel: palette.keyDownLabel.cgColor,
                       litLabel: Self.litLabel.cgColor,
                       legend: RGBA.mix(palette.kbLabel, Self.glow, lightKeys ? 0 : legendStep).cgColor)
        colors = c
        return c
    }

    /// Light keycaps (Silver): a backlight can't brighten them, so only the gaps glow, faintly.
    private var lightKeys: Bool {
        let k = palette.kbKey
        return 0.2126 * k.r + 0.7152 * k.g + 0.0722 * k.b >= 0.5
    }
    private var backlightStrength: CGFloat { lightKeys ? 0.35 : 1 }

    /// Recolors the legends for the backlight's step (the gap glow follows every change on its own).
    private func applyBacklight() {
        legendRepaints += 1
        underglow.isHidden = backlight == 0
        underglow.opacity = Float(0.3 * backlight * backlightStrength)
        colors?.legend = RGBA.mix(palette.kbLabel, Self.glow, lightKeys ? 0 : legendStep).cgColor
        for code in keys.keys { paint(code) }
    }

    /// A key's fill when it isn't pressed: its lit color, or the keycap.
    private func restingFill(_ code: KeyCode) -> CGColor { lit[code]?.cgColor ?? keyColors.key }

    /// Colors one key from its state: pressed beats lit beats the (backlit) keycap. Legends glow by
    /// color, not by shadow (sixty text shadows would cost an offscreen pass every frame).
    private func paint(_ code: KeyCode) {
        guard let k = keys[code] else { return }
        let c = keyColors
        if down.contains(code) {
            k.shape.fillColor = c.down
            k.shape.strokeColor = c.down
            k.label.foregroundColor = c.downLabel
            k.shape.shadowColor = c.down
            k.shape.shadowOpacity = 0.7
        } else if let lit = lit[code] {
            let color = lit.cgColor
            k.shape.fillColor = color
            k.shape.strokeColor = color
            k.label.foregroundColor = c.litLabel
            k.shape.shadowColor = color
            k.shape.shadowOpacity = 0.8
        } else {
            k.shape.fillColor = c.key
            k.shape.strokeColor = c.keyEdge
            k.label.foregroundColor = c.legend
            k.shape.shadowColor = c.down
            k.shape.shadowOpacity = 0
        }
    }

    private func label(for code: KeyCode) -> String {
        if let l = labels[code] { return l }
        if let cap = geometry.cap(for: code), let s = cap.symbol { return s }
        return USKeyLabels.labels[code] ?? ""
    }

    private func slotIndex(_ code: KeyCode) -> Int? {
        guard let slot = geometry.stripTarget(for: code) else { return nil }
        return Int((slot.minX / (geometry.stripRect.width / 13)).rounded())
    }

}
