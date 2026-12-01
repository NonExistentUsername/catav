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
        container.addSublayer(lip)
        container.addSublayer(body)
        container.addSublayer(highlight)
        container.addSublayer(strip)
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

    func setDown(_ code: KeyCode, _ isDown: Bool) {
        if isDown { down.insert(code) } else { down.remove(code) }
        if let k = keys[code] {
            if !isDown {
                let fade = CABasicAnimation(keyPath: "fillColor")
                fade.fromValue = palette.keyDown.cgColor
                fade.toValue = palette.kbKey.cgColor
                fade.duration = 0.22
                fade.timingFunction = CAMediaTimingFunction(name: .easeOut)
                k.shape.add(fade, forKey: "release")
            }
            k.shape.fillColor = (isDown ? palette.keyDown : palette.kbKey).cgColor
            k.shape.strokeColor = (isDown ? palette.keyDown : palette.kbKeyEdge).cgColor
            k.label.foregroundColor = (isDown ? palette.keyDownLabel : palette.kbLabel).cgColor
            k.label.opacity = isDown ? 1 : labelOpacity
            k.shape.shadowOpacity = isDown ? 0.7 : 0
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
        for (code, k) in keys {
            let isDown = down.contains(code)
            k.shape.fillColor = (isDown ? palette.keyDown : palette.kbKey).cgColor
            k.shape.strokeColor = (isDown ? palette.keyDown : palette.kbKeyEdge).cgColor
            k.label.foregroundColor = (isDown ? palette.keyDownLabel : palette.kbLabel).cgColor
            k.shape.shadowColor = palette.keyDown.cgColor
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
