import AppKit
import CoreGraphics

/// Renders SVG with the system's own SVG support (`NSImage` → `_NSSVGImageRep`) and measures the
/// result. Pixel coordinates returned by the measuring functions are y-down (row 0 is the top).
@MainActor
public enum SVGRasterizer {
    public static func image(svg: String, pixelSize: CGSize, flipped: Bool = false) -> CGImage? {
        let w = Int(pixelSize.width.rounded(.up)), h = Int(pixelSize.height.rounded(.up))
        guard w > 0, h > 0, let data = svg.data(using: .utf8), let source = NSImage(data: data),
              let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        if flipped {
            ctx.translateBy(x: 0, y: CGFloat(h))
            ctx.scaleBy(x: 1, y: -1)
        }
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: false)
        source.draw(in: NSRect(x: 0, y: 0, width: w, height: h), from: .zero, operation: .copy, fraction: 1)
        NSGraphicsContext.restoreGraphicsState()
        return ctx.makeImage()
    }

    /// Smallest pixel rect containing every pixel with alpha above `threshold`.
    public static func alphaBounds(_ image: CGImage, threshold: UInt8 = 8) -> CGRect? {
        let (data, w, h) = alpha(image)
        var minX = w, minY = h, maxX = -1, maxY = -1
        for y in 0..<h {
            let row = y * w
            for x in 0..<w where data[row + x] > threshold {
                minX = min(minX, x); maxX = max(maxX, x)
                minY = min(minY, y); maxY = max(maxY, y)
            }
        }
        guard maxX >= 0 else { return nil }
        return CGRect(x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1)
    }

    /// Alpha-weighted centre of the image's pixels (pixel centres at +0.5).
    public static func alphaCentroid(_ image: CGImage) -> CGPoint? {
        let (data, w, h) = alpha(image)
        var sx = 0.0, sy = 0.0, sw = 0.0
        for y in 0..<h {
            let row = y * w
            for x in 0..<w {
                let a = Double(data[row + x])
                guard a > 0 else { continue }
                sx += (Double(x) + 0.5) * a; sy += (Double(y) + 0.5) * a; sw += a
            }
        }
        guard sw > 0 else { return nil }
        return CGPoint(x: sx / sw, y: sy / sw)
    }

    /// The alpha channel as one byte per pixel, rows top to bottom.
    private static func alpha(_ image: CGImage) -> ([UInt8], Int, Int) {
        let w = image.width, h = image.height
        var out = [UInt8](repeating: 0, count: w * h)
        out.withUnsafeMutableBytes { buf in
            guard let ctx = CGContext(data: buf.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w,
                                      space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue)
            else { return }
            ctx.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        }
        return (out, w, h)
    }
}
