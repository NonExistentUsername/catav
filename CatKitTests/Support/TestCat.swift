import CoreGraphics
import Foundation
@testable import CatKit

/// The cat in tests, in the domain's own words: say what happens and when, then run the clock.
/// Built on the golden-master runner, so it drives the brain and animator the way the app does.
final class TestCat {
    struct Frame {
        let t: TimeInterval
        let output: BrainOutput
        let pose: Pose
    }

    private let cat: Cat
    private var lastPose = Pose()
    private let fps: Double
    private var queue: [(t: TimeInterval, e: GoldenEvent)] = []
    private var k = 0
    private(set) var frames: [Frame] = []

    init(catalog: BehaviorCatalog = .standard, config: BrainConfig = BrainConfig(), fps: Double = 30,
         tracing: Bool = false) {
        cat = Cat(geometry: .make(.ansi), config: config, seed: 42, start: 0, catalog: catalog)
        cat.tracing = tracing
        self.fps = fps
    }

    // MARK: What happens

    func press(_ code: KeyCode, at t: TimeInterval) { schedule(GoldenScenarios.tap(code, "", at: t)) }
    func type(_ text: String, from t: TimeInterval, every dt: TimeInterval) { schedule(GoldenScenarios.type(text, from: t, every: dt)) }
    func stroke(from: TimeInterval, to: TimeInterval) { schedule(GoldenScenarios.strokes(from: from, to: to)) }
    func pointer(_ p: CGPoint, at t: TimeInterval) { schedule([(t, .pointer(p, overCat: false))]) }
    func send(_ stimulus: any Stimulus, at t: TimeInterval) { schedule([(t, .stimulus(stimulus))]) }
    func nap(at t: TimeInterval) { schedule([(t, .nap)]) }
    func play(_ activity: Activity, at t: TimeInterval) { schedule([(t, .force(activity))]) }
    /// The person changes the settings (a module switch or option).
    func set(_ config: BrainConfig, at t: TimeInterval) { schedule([(t, .config(config))]) }

    /// Ticks the brain and animator at `fps` up to and including `end`, applying what was scheduled.
    @discardableResult
    func run(until end: TimeInterval) -> [Frame] {
        var out: [Frame] = []
        while Double(k) / fps <= end + 1e-9 {
            let t = Double(k) / fps
            while let next = queue.first, next.t <= t + 1e-9 {
                queue.removeFirst()
                GoldenRunner.apply(next.e, at: next.t, cat: cat)
            }
            let f = cat.step(dt: 1 / fps, now: t)
            lastPose = f.pose
            out.append(Frame(t: t, output: f.output, pose: f.pose))
            k += 1
        }
        frames += out
        return out
    }

    // MARK: What the cat did

    var mode: Mode { frames.last?.output.mode ?? .idle }
    var pose: Pose { lastPose }
    var startedActivities: [Activity] { frames.compactMap(\.output.startedActivity) }
    var gestures: [Gesture] { frames.flatMap(\.output.gestures) }

    private func schedule(_ events: [(t: TimeInterval, e: GoldenEvent)]) {
        queue = (queue + events).enumerated()
            .sorted { ($0.element.t, $0.offset) < ($1.element.t, $1.offset) }
            .map(\.element)
    }
}
