import CoreGraphics
import QuartzCore
import Foundation
import Testing
@testable import CatKit

@Suite struct HeadphonesTests {
    private func worn(_ f: TestCat.Frame) -> Bool { f.output.props.contains { $0.id == .headphones } }
    private func pose(_ f: TestCat.Frame) -> PropPose? { f.pose.props.first { $0.id == .headphones } }
    private func frame(_ cat: TestCat, at t: TimeInterval) -> TestCat.Frame { cat.frames.min { abs($0.t - t) < abs($1.t - t) }! }
    private func puts(_ cat: TestCat) -> Int { cat.gestures.filter { $0 == .putOnHeadphones }.count }

    @Test func detectionTable() {
        typealias D = HeadphonesDetection
        #expect(D.isHeadphones(transport: .builtIn, dataSourceIsHeadphones: true, name: "MacBook Pro Speakers"))
        #expect(!D.isHeadphones(transport: .builtIn, dataSourceIsHeadphones: false, name: "MacBook Pro Speakers"))
        #expect(D.isHeadphones(transport: .bluetooth, dataSourceIsHeadphones: false, name: "Living Room Speaker"))   // known limitation
        #expect(D.isHeadphones(transport: .usb, dataSourceIsHeadphones: false, name: "Jabra Evolve2 Headset"))
        #expect(!D.isHeadphones(transport: .usb, dataSourceIsHeadphones: false, name: "Scarlett 2i2"))
        #expect(!D.isHeadphones(transport: .other, dataSourceIsHeadphones: false, name: "LG HDR 4K"))
        // Final review: Macs that show the jack as its own built-in device, without a data source.
        #expect(D.isHeadphones(transport: .builtIn, dataSourceIsHeadphones: false, name: "External Headphones"))
    }

    @Test func onAndOffShowAndHideThem() {
        let cat = TestCat()
        cat.send(HeadphonesChanged(on: true), at: 1)
        cat.send(HeadphonesChanged(on: false), at: 3)
        cat.run(until: 4)
        #expect(worn(frame(cat, at: 1.1)))
        #expect(!worn(frame(cat, at: 3.1)))
        #expect(cat.frames.filter { $0.t > 3 && $0.t < 3.35 }.contains { (pose($0)?.leaving ?? 0) > 0 })
    }

    @Test func putOnGestureWhenAwakeAndIdle() {
        let idle = TestCat()
        idle.send(HeadphonesChanged(on: true), at: 1)
        idle.run(until: 2)
        #expect(puts(idle) == 1)

        let typing = TestCat()
        typing.type("hello world", from: 0.8, every: 0.06)
        typing.send(HeadphonesChanged(on: true), at: 1)
        typing.run(until: 2)
        #expect(puts(typing) == 0)
        #expect(worn(frame(typing, at: 1.5)))
    }

    @Test func appearsAtTheMarker() {
        let cat = TestCat()
        cat.send(HeadphonesChanged(on: true), at: 1)
        cat.run(until: 3)
        let start = cat.frames.first { $0.output.gestures.contains(.putOnHeadphones) }!.t
        let marker = start + 0.45
        #expect(cat.frames.filter { $0.t >= start && $0.t < marker - 0.02 }.allSatisfy { (pose($0)?.shown ?? 0) == 0 })
        #expect(abs((pose(frame(cat, at: marker + PropsLayer.popIn + 0.05))?.shown ?? 0) - 1) < 0.02)

        let typing = TestCat()
        typing.type("hello world", from: 0.8, every: 0.06)
        typing.send(HeadphonesChanged(on: true), at: 1)
        typing.run(until: 2)
        #expect(abs((pose(frame(typing, at: 1 + PropsLayer.popIn + 0.1))?.shown ?? 0) - 1) < 0.02)
    }

    @Test func asleepGetsHeadphonesWithoutWaking() {   // Review Focus 2
        let cat = TestCat()
        cat.nap(at: 1)
        cat.send(HeadphonesChanged(on: true), at: 2)
        cat.run(until: 10)
        #expect(frame(cat, at: 3).output.mode == .asleep)
        #expect(worn(frame(cat, at: 3)))
        #expect(puts(cat) == 0)
    }

    @Test func flappingHeadphonesDontSpamTheGesture() {   // Review Focus 1
        let cat = TestCat()
        for (i, t) in stride(from: 1.0, through: 4.0, by: 0.5).enumerated() {
            cat.send(HeadphonesChanged(on: i % 2 == 0), at: t)
        }
        cat.run(until: 6)
        #expect(puts(cat) <= 3)
    }

    @Test func switchOffTakesThemOff() {   // Review Focus 4
        let cat = TestCat()
        cat.send(HeadphonesChanged(on: true), at: 1)
        var off = BrainConfig()
        off.modules.set(.headphones, on: false)
        cat.set(off, at: 2)
        cat.set(BrainConfig(), at: 3)
        cat.run(until: 3.5)
        #expect(!worn(frame(cat, at: 2.1)))
        #expect(worn(frame(cat, at: 3.1)))
    }

    @MainActor @Test func theThemeAccessoryUsesTheSharedArt() {
        #expect(HeadphonesArt.layers(canvas: CatLayout.standard.canvas, palette: CatTheme().palette).count == 6)
    }
}

@MainActor @Suite struct HeadphonesLookTests {
    private func wornDrawing(_ theme: CatTheme) -> CALayer? {
        let r = CatRenderer(geometry: .make(.ansi), theme: theme)
        var pose = Pose()
        pose.props = [PropPose(id: .headphones, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        return r.propDrawing(.headphones)?.parts.first?.layer
    }

    /// Final review: with a scarf, the headphones were drawn in the scarf's red.
    @Test func headphonesUseTheHeadphonesLook() {
        let band = wornDrawing(CatTheme(accessory: .scarf))?.sublayers?.first as? CAShapeLayer
        let look = CatTheme(accessory: .headphones).palette
        #expect(band?.strokeColor == look.accessoryAccent.cgColor)
    }

    /// Final review: a theme that already wears headphones got a second pair popping in and a ghost pair leaving.
    @Test func noSecondPairWhenTheThemeWearsHeadphones() {
        let layer = wornDrawing(CatTheme(accessory: .headphones))
        #expect(layer?.sublayers?.isEmpty ?? true)
    }
}
