import AppKit

/// The menu bar glyph: a cat head with ears and slit eyes knocked out. A template image, so it
/// follows the menu bar's light/dark/tinted appearance like the system's own extras. Eye edges sit
/// on half-point boundaries so they stay crisp at 2x.
enum MenuBarIcon {
    static func make(sleeping: Bool = false) -> NSImage {
        let size = NSSize(width: 18, height: 16)
        let image = NSImage(size: size, flipped: true) { _ in
            let head = NSBezierPath()
            // Silhouette: ears (4.5 pt) + rounded head, 13.5 pt wide, y 1…15.5.
            head.move(to: NSPoint(x: 2.6, y: 7.6))
            head.line(to: NSPoint(x: 2.5, y: 2.2))
            head.curve(to: NSPoint(x: 3.8, y: 1.3), controlPoint1: NSPoint(x: 2.5, y: 1.2), controlPoint2: NSPoint(x: 3.2, y: 0.9))
            head.line(to: NSPoint(x: 6.9, y: 3.7))
            head.curve(to: NSPoint(x: 11.1, y: 3.7), controlPoint1: NSPoint(x: 8.2, y: 3.3), controlPoint2: NSPoint(x: 9.8, y: 3.3))
            head.line(to: NSPoint(x: 14.2, y: 1.3))
            head.curve(to: NSPoint(x: 15.5, y: 2.2), controlPoint1: NSPoint(x: 14.8, y: 0.9), controlPoint2: NSPoint(x: 15.5, y: 1.2))
            head.line(to: NSPoint(x: 15.4, y: 7.6))
            head.curve(to: NSPoint(x: 9.0, y: 15.5), controlPoint1: NSPoint(x: 16.6, y: 12.0), controlPoint2: NSPoint(x: 13.2, y: 15.5))
            head.curve(to: NSPoint(x: 2.6, y: 7.6), controlPoint1: NSPoint(x: 4.8, y: 15.5), controlPoint2: NSPoint(x: 1.4, y: 12.0))
            head.close()
            NSColor.black.setFill()
            head.fill()
            NSGraphicsContext.current?.compositingOperation = .destinationOut
            if sleeping {
                for x in [6.25, 11.75] {
                    let lid = NSBezierPath()
                    lid.move(to: NSPoint(x: x - 1.6, y: 9.0))
                    lid.curve(to: NSPoint(x: x + 1.6, y: 9.0), controlPoint1: NSPoint(x: x - 0.8, y: 10.4), controlPoint2: NSPoint(x: x + 0.8, y: 10.4))
                    lid.lineWidth = 1.2
                    lid.lineCapStyle = .round
                    lid.stroke()
                }
            } else {
                for x0 in [5.5, 11.0] {
                    NSBezierPath(roundedRect: NSRect(x: x0, y: 7.5, width: 1.5, height: 3.5), xRadius: 0.75, yRadius: 0.75).fill()
                }
            }
            return true
        }
        image.isTemplate = true
        image.accessibilityDescription = "Catav"
        return image
    }
}
