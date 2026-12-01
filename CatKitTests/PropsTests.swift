import CoreGraphics
import Foundation
import QuartzCore
import Testing
@testable import CatKit

// Test-only prop: a box shown while a module fact says so.
private let testBox = PropID("testBox")
private struct BoxWanted: Fact { var on = false; static let initial = BoxWanted() }
private struct WantBox: Stimulus { var on: Bool }
private struct BoxProjection: Projection {
    mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if let s = stimulus as? WantBox { facts[BoxWanted.self].on = s.on }
    }
}
private struct Box: Prop {
    var id: PropID { testBox }
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { facts[BoxWanted.self].on ? 1 : nil }
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing { BoxDrawing() }
}
@MainActor private final class BoxDrawing: PropDrawing {
    let parts = [PropPart(anchor: .scene, layer: CAShapeLayer())]
    var palettes: [CatPalette] = []
    func apply(_ pose: PropPose) {}
    func retheme(_ theme: CatTheme) { palettes.append(theme.palette) }
}

// Test-only prop copied from `Box`, shown at the same time; it must still be reported as itself.
private let testBoxCopy = PropID("testBoxCopy")
private struct BoxCopy: Prop {
    var id: PropID { testBoxCopy }
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { facts[BoxWanted.self].on ? 0.5 : nil }
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing { BoxDrawing() }
}

// Test-only prop with one part at each of three anchors; the brain never shows it on its own.
private let testRig = PropID("testRig")
private struct Rig: Prop {
    var id: PropID { testRig }
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { nil }
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing { RigDrawing() }
}
@MainActor private final class RigDrawing: PropDrawing {
    let parts = [PropAnchor.scene, .head, .leftPaw].map { PropPart(anchor: $0, layer: CALayer()) }
    func apply(_ pose: PropPose) {}
}

// Test-only prop with a part on each depth anchor.
private let testDepths = PropID("testDepths")
private struct Depths: Prop {
    var id: PropID { testDepths }
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { nil }
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing { DepthsDrawing() }
}
@MainActor private final class DepthsDrawing: PropDrawing {
    let parts: [PropPart] = ([.backdrop, .onKeyboard, .foreground, .leftEar, .rightEar, .scene, .head] as [PropAnchor])
        .map { PropPart(anchor: $0, layer: CALayer()) }
    func apply(_ pose: PropPose) {}
}

// Test-only prop that remembers the scene its drawing was made from, in look 7.
private let testScene = PropID("testScene")
private struct SceneWanted: Fact { var on = false; static let initial = SceneWanted() }
private struct WantScene: Stimulus {}
private struct SceneProjection: Projection {
    mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if stimulus is WantScene { facts[SceneWanted.self].on = true }
    }
}
private struct SceneProp: Prop {
    var id: PropID { testScene }
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { facts[SceneWanted.self].on ? 1 : nil }
    func variant(_ facts: BrainFacts, at t: TimeInterval) -> Int { 7 }
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing { SceneDrawing(scene) }
}
@MainActor private final class SceneDrawing: PropDrawing {
    let keyboard: CGRect
    let oneKey: CGRect?
    let parts = [PropPart(anchor: .onKeyboard, layer: CALayer())]
    init(_ scene: PropScene) { keyboard = scene.keyboard; oneKey = scene.keyRect(.one) }
    func apply(_ pose: PropPose) {}
}

// Test-only prop worn at the neck.
private let testNeck = PropID("testNeck")
private struct NeckProp: Prop {
    var id: PropID { testNeck }
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { nil }
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing { NeckDrawing() }
}
@MainActor private final class NeckDrawing: PropDrawing {
    let parts = [PropPart(anchor: .neck, layer: CALayer())]
    func apply(_ pose: PropPose) {}
}

private func boxCatalog() -> BehaviorCatalog {
    BehaviorCatalog.standard.adding(projection: BoxProjection()).adding(prop: Box()).adding(prop: Rig()).adding(prop: Depths())
        .adding(projection: SceneProjection()).adding(prop: SceneProp()).adding(prop: NeckProp())
}

private func output(props: [PropState]) -> BrainOutput {
    BrainOutput(mode: .idle, startedActivity: nil, gestures: [], pawCommands: [], gaze: .none,
                inZone: false, purring: false, props: props)
}

@Suite struct PropsTests {
    @Test func propsFeedBrainOutput() {
        let brain = CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 42, start: 0, catalog: boxCatalog())
        #expect(brain.tick(at: 0).props.isEmpty)
        brain.receive(WantBox(on: true), at: 0.1)
        #expect(brain.tick(at: 0.2).props == [PropState(id: testBox, fill: 1)])
    }

    /// The brain reports each prop under its own id, so one prop can't draw as another.
    @Test func eachPropIsReportedUnderItsOwnID() {
        let brain = CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 42, start: 0,
                             catalog: boxCatalog().adding(prop: BoxCopy()))
        brain.receive(WantBox(on: true), at: 0.1)
        #expect(brain.tick(at: 0.2).props == [PropState(id: testBox, fill: 1), PropState(id: testBoxCopy, fill: 0.5)])
    }

    @Test func propsLeaveWithProgress() {
        var a = CatAnimator(geometry: .make(.ansi), catalog: boxCatalog())
        var poses: [(TimeInterval, PropPose?)] = []
        for k in 0...60 {
            let t = Double(k) / 40
            let pose = a.step(output(props: t < 1 ? [PropState(id: testBox, fill: 0.5)] : []), dt: 1.0 / 40, now: t)
            poses.append((t, pose.props.first { $0.id == testBox }))
        }
        func at(_ t: TimeInterval) -> PropPose? { poses.min { abs($0.0 - t) < abs($1.0 - t) }!.1 }
        #expect((at(0)?.shown ?? 1) < 0.2)
        #expect(abs((at(0.3)?.shown ?? 0) - 1) < 0.05)
        let leaving = poses.filter { $0.0 > 1 }.compactMap(\.1)
        #expect((leaving.map(\.leaving).max() ?? 0) > 0.9)
        #expect(leaving.allSatisfy { $0.drop == 0 })        // each drawing leaves its own way
        #expect(poses.filter { $0.0 > 1 }.allSatisfy { $0.1?.fill ?? 0.5 == 0.5 })   // keeps its fill as it leaves
        #expect(at(1.4) == nil)
    }

    @Test func duplicatePropIDsAreRejected() {
        let s = BehaviorCatalog.standard
        let problems = BehaviorCatalog.problems(modes: s.modes, activities: s.activities, clips: Array(s.clips.values),
                                                props: [Box(), Box()])
        #expect(problems == ["duplicate prop testBox"])
    }

    @MainActor private func depthsRenderer(earL: CGFloat = 0) -> (CatRenderer, DepthsDrawing) {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink, catalog: boxCatalog())
        var pose = Pose()
        pose.earL = earL
        pose.props = [PropPose(id: testDepths, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        return (r, r.propDrawing(testDepths) as! DepthsDrawing)
    }

    /// Where a layer sits among the canvas's direct children (its ancestor that is one).
    @MainActor private func depth(_ layer: CALayer, in r: CatRenderer) -> Int {
        let canvas = r.rootLayer.sublayers![0]
        var l = layer
        while let up = l.superlayer, up !== canvas { l = up }
        return canvas.sublayers!.firstIndex { $0 === l }!
    }

    @MainActor @Test func drawingsSeeTheKeyboard() {   // Review Focus 1 (engine plan)
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink, catalog: boxCatalog())
        var pose = Pose()
        pose.props = [PropPose(id: testScene, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        let first = r.propDrawing(testScene) as! SceneDrawing
        #expect(first.keyboard == CatLayout.standard.keyboardBase(.make(.ansi)))
        #expect(first.oneKey != nil)
        r.setGeometry(.make(.iso))
        r.apply(pose)
        let second = r.propDrawing(testScene) as! SceneDrawing
        #expect(second !== first)
        #expect(second.keyboard == CatLayout.standard.keyboardBase(.make(.iso)))
        #expect(first.parts[0].layer.superlayer == nil)
    }

    @MainActor @Test func neckPartStandsInForTheThemeAccessory() {   // Review Focus 2 (engine plan)
        var theme = CatTheme.ink
        theme.accessory = .scarf
        let r = CatRenderer(geometry: .make(.ansi), theme: theme, catalog: boxCatalog())
        #expect(r.themeNeckShown)
        var pose = Pose()
        pose.props = [PropPose(id: testNeck, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        #expect(!r.themeNeckShown)
        let neck = r.propDrawing(testNeck)!.parts[0].layer
        #expect(neck.superlayer?.superlayer != nil)            // drawn, in the body group
        pose.props = []
        r.apply(pose)
        #expect(r.themeNeckShown)
        r.setTheme(theme)                                       // a theme change keeps the rule
        #expect(r.themeNeckShown)
    }

    @Test func variantReachesTheDrawing() {
        let cat = TestCat(catalog: boxCatalog())
        cat.send(WantScene(), at: 0.5)
        cat.run(until: 1)
        let pose = cat.frames.last!.pose.props.first { $0.id == testScene }
        #expect(pose?.variant == 7)
    }

    @MainActor @Test func anchorsDrawAtTheirDepth() {
        let (r, d) = depthsRenderer()
        let at = { (a: PropAnchor) in self.depth(d.parts.first { $0.anchor == a }!.layer, in: r) }
        #expect(at(.backdrop) < at(.scene))            // behind the body (the scene sits just above it)
        #expect(at(.scene) < at(.onKeyboard))          // above the keyboard …
        #expect(at(.onKeyboard) < at(.head))           // … below the head and arms
        #expect(at(.foreground) == r.rootLayer.sublayers![0].sublayers!.count - 1)
        #expect(at(.leftEar) == at(.head) && at(.rightEar) == at(.head))
    }

    @MainActor @Test func earPartsRotateWithTheEars() {   // Review Focus 3 (Christmas plan)
        func spots(_ earL: CGFloat) -> (ear: CGPoint, head: CGPoint) {
            let (r, d) = depthsRenderer(earL: earL)
            let ear = d.parts.first { $0.anchor == .leftEar }!.layer, head = d.parts.first { $0.anchor == .head }!.layer
            return (r.rootLayer.convert(CGPoint(x: 72, y: 23), from: ear), r.rootLayer.convert(CGPoint(x: 72, y: 23), from: head))
        }
        let still = spots(0), flicked = spots(0.6)
        #expect(hypot(flicked.ear.x - still.ear.x, flicked.ear.y - still.ear.y) > 1)
        #expect(hypot(flicked.head.x - still.head.x, flicked.head.y - still.head.y) < 0.01)
    }

    @MainActor @Test func rendererRethemesPropDrawings() {   // Review Focus 3
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink, catalog: boxCatalog())
        var pose = Pose()
        pose.props = [PropPose(id: testBox, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        let drawing = r.propDrawing(testBox) as? BoxDrawing
        #expect(drawing?.palettes.count == 1)
        let green = CatTheme(eyes: .green)
        r.setTheme(green)
        #expect(drawing?.palettes.count == 2)
        #expect(drawing?.palettes.last?.iris == green.palette.iris)
    }

    @MainActor @Test func bucketLeavesAsBefore() {
        let d = PopcornBucketDrawing(layout: .standard)
        d.apply(PropPose(id: .popcornBucket, fill: 1, shown: 1, drop: 0, leaving: 0.5))
        let expected = CATransform3DConcat(LayerKit.scale(1, 1, about: PopcornBucketDrawing.anchor),
                                           LayerKit.translation(0, PropsLayer.slideDistance * 0.25))
        #expect(CATransform3DEqualToTransform(d.bucket.transform, expected))
    }

    @MainActor @Test func rendererDrawsAndHidesProps() {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink, catalog: boxCatalog())
        var pose = Pose()
        pose.props = [PropPose(id: testBox, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        let drawn = r.propDrawing(testBox)?.parts.first?.layer
        #expect(drawn != nil && drawn?.isHidden == false)
        #expect(drawn?.superlayer != nil)
        pose.props = []
        r.apply(pose)
        #expect(drawn?.isHidden == true)
    }

    /// Scene parts stay put, head parts follow the head, paw parts ride the paw.
    @MainActor @Test func rendererPlacesPartsAtTheirAnchors() throws {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink, catalog: boxCatalog())
        var pose = Pose()
        pose.props = [PropPose(id: testRig, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        let parts = try #require(r.propDrawing(testRig)?.parts)
        #expect(parts.allSatisfy { $0.layer.superlayer != nil })
        // Where a canvas point drawn in the part at `anchor` lands on the canvas (no layout: canvas = root).
        func spot(_ anchor: PropAnchor) -> CGPoint {
            let layer = parts.first { $0.anchor == anchor }?.layer
            return r.rootLayer.convert(CGPoint(x: 100, y: 100), from: layer)
        }
        func moved(_ a: CGPoint, _ b: CGPoint, by d: CGVector) -> Bool {
            abs(b.x - a.x - d.dx) < 1e-6 && abs(b.y - a.y - d.dy) < 1e-6
        }
        let scene = spot(.scene), head = spot(.head), paw = spot(.leftPaw)
        #expect(moved(scene, CGPoint(x: 100, y: 100), by: .zero))

        pose.pawL.target = pose.pawL.target + CGPoint(x: 10, y: -5)
        r.apply(pose)
        #expect(moved(paw, spot(.leftPaw), by: CGVector(dx: 10, dy: -5)))
        #expect(moved(head, spot(.head), by: .zero))
        #expect(moved(scene, spot(.scene), by: .zero))

        pose.headOffset = CGVector(dx: 3, dy: 2)
        r.apply(pose)
        #expect(moved(head, spot(.head), by: CGVector(dx: 3, dy: 2)))
        #expect(moved(scene, spot(.scene), by: .zero))
    }
}
