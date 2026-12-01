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
private struct BoxSource: PropSource {
    var props: [PropID] { [testBox] }
    func props(_ facts: BrainFacts, at t: TimeInterval) -> [PropState] {
        facts[BoxWanted.self].on ? [PropState(id: testBox, fill: 1)] : []
    }
}
@MainActor private final class BoxDrawing: PropDrawing {
    let back: CALayer = CAShapeLayer()
    var front: CALayer? { nil }
    func apply(_ pose: PropPose) {}
}
private let boxSpec = PropSpec(id: testBox) { _ in BoxDrawing() }

private func boxCatalog() -> BehaviorCatalog {
    BehaviorCatalog.standard.adding(projection: BoxProjection()).adding(prop: boxSpec).adding(propSource: BoxSource())
}

private func output(props: [PropState]) -> BrainOutput {
    BrainOutput(mode: .idle, startedActivity: nil, gestures: [], pawCommands: [], gaze: .none,
                inZone: false, purring: false, props: props)
}

@Suite struct PropsTests {
    @Test func propSourcesFeedBrainOutput() {
        let brain = CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 42, start: 0, catalog: boxCatalog())
        #expect(brain.tick(at: 0).props.isEmpty)
        brain.receive(WantBox(on: true), at: 0.1)
        #expect(brain.tick(at: 0.2).props == [PropState(id: testBox, fill: 1)])
    }

    @Test func propsPopInAndSlideAway() {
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
        let deepest = poses.filter { $0.0 > 1 }.compactMap { $0.1?.drop }.max() ?? 0
        #expect(deepest > 25)
        #expect(poses.filter { $0.0 > 1 }.allSatisfy { $0.1?.fill ?? 0.5 == 0.5 })   // keeps its fill as it leaves
        #expect(at(1.4) == nil)
    }

    @Test func catalogRejectsPropsWithoutSpecs() {
        struct GhostSource: PropSource {
            var props: [PropID] { [PropID("ghost")] }
            func props(_ facts: BrainFacts, at t: TimeInterval) -> [PropState] { [] }
        }
        let s = BehaviorCatalog.standard
        let problems = BehaviorCatalog.problems(modes: s.modes, activities: s.activities, clips: Array(s.clips.values),
                                                propSources: [GhostSource()], props: [])
        #expect(problems.contains { $0.contains("ghost") })
    }

    @MainActor @Test func rendererDrawsAndHidesProps() {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink, catalog: boxCatalog())
        var pose = Pose()
        pose.props = [PropPose(id: testBox, fill: 1, shown: 1, drop: 0, held: nil)]
        r.apply(pose)
        let drawn = r.propLayer(testBox)
        #expect(drawn != nil && drawn?.isHidden == false)
        pose.props = []
        r.apply(pose)
        #expect(r.propLayer(testBox)?.isHidden == true)
    }
}
