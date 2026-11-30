import CoreGraphics
import Testing
@testable import CatKit

@Suite struct StrokeDetectorTests {
    @Test func threeReversalsInWindowIsStroke() {
        var s = StrokeDetector()
        let xs: [CGFloat] = [0, 10, 0, 10, 0]
        var result = false
        for (i, x) in xs.enumerated() {
            result = s.add(point: CGPoint(x: 100 + x, y: 60), overCat: true, at: Double(i) * 0.2)
        }
        #expect(result)
    }

    @Test func slowWiggleIsNotStroke() {
        var s = StrokeDetector()
        let xs: [CGFloat] = [0, 10, 0, 10, 0, 10]
        var any = false
        for (i, x) in xs.enumerated() {
            any = any || s.add(point: CGPoint(x: 100 + x, y: 60), overCat: true, at: Double(i) * 1.0)
        }
        #expect(!any)
    }

    @Test func pointerOffCatIsNotStroke() {
        var s = StrokeDetector()
        let xs: [CGFloat] = [0, 10, 0, 10, 0]
        var any = false
        for (i, x) in xs.enumerated() {
            any = any || s.add(point: CGPoint(x: 100 + x, y: 60), overCat: false, at: Double(i) * 0.2)
        }
        #expect(!any)
    }

    @Test func tinyJitterIsNotStroke() {
        var s = StrokeDetector()
        var any = false
        for i in 0..<20 {
            let x: CGFloat = i.isMultiple(of: 2) ? 0 : 0.8
            any = any || s.add(point: CGPoint(x: 100 + x, y: 60), overCat: true, at: Double(i) * 0.05)
        }
        #expect(!any)
    }
}
