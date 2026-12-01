import AppKit

/// The menu bar glyph: a cat head with ears, eyes cut out. Template image, so it follows
/// the menu bar's light/dark/tinted appearance like system icons.
enum MenuBarIcon {
    static func make(sleeping: Bool = false) -> NSImage {
        let size = NSSize(width: 19, height: 16)
        let image = NSImage(size: size, flipped: true) { _ in
            let head = NSBezierPath()
            // ears + head as one silhouette
            head.move(to: NSPoint(x: 3.2, y: 7.2))
            head.line(to: NSPoint(x: 3.0, y: 1.8))
            head.curve(to: NSPoint(x: 4.4, y: 1.3), controlPoint1: NSPoint(x: 3.0, y: 1.1), controlPoint2: NSPoint(x: 3.8, y: 0.9))
            head.line(to: NSPoint(x: 7.6, y: 3.6))
            head.curve(to: NSPoint(x: 11.4, y: 3.6), controlPoint1: NSPoint(x: 8.8, y: 3.2), controlPoint2: NSPoint(x: 10.2, y: 3.2))
            head.line(to: NSPoint(x: 14.6, y: 1.3))
            head.curve(to: NSPoint(x: 16.0, y: 1.8), controlPoint1: NSPoint(x: 15.2, y: 0.9), controlPoint2: NSPoint(x: 16.0, y: 1.1))
            head.line(to: NSPoint(x: 15.8, y: 7.2))
            head.curve(to: NSPoint(x: 9.5, y: 15.0), controlPoint1: NSPoint(x: 17.4, y: 11.6), controlPoint2: NSPoint(x: 13.8, y: 15.0))
            head.curve(to: NSPoint(x: 3.2, y: 7.2), controlPoint1: NSPoint(x: 5.2, y: 15.0), controlPoint2: NSPoint(x: 1.6, y: 11.6))
            head.close()
            NSColor.black.setFill()
            head.fill()
            // eyes are knocked out of the silhouette
            NSGraphicsContext.current?.compositingOperation = .destinationOut
            if sleeping {
                for x in [6.6, 12.4] {
                    let lid = NSBezierPath()
                    lid.move(to: NSPoint(x: x - 1.6, y: 8.6))
                    lid.curve(to: NSPoint(x: x + 1.6, y: 8.6), controlPoint1: NSPoint(x: x - 0.8, y: 10.0), controlPoint2: NSPoint(x: x + 0.8, y: 10.0))
                    lid.lineWidth = 1.1
                    lid.lineCapStyle = .round
                    lid.stroke()
                }
            } else {
                for x in [6.6, 12.4] {
                    NSBezierPath(ovalIn: NSRect(x: x - 1.15, y: 7.1, width: 2.3, height: 3.0)).fill()
                }
            }
            return true
        }
        image.isTemplate = true
        image.accessibilityDescription = "Catav"
        return image
    }
}
