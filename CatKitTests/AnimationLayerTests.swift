import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct AnimationLayerTests {
    let geometry = KeyboardGeometry.make(.ansi)
    let layout = CatLayout.standard

    func mode(_ traits: [any CatKit.Trait]) -> ResolvedMode {
        ResolvedMode(path: [.idle], traits: Traits(traits))
    }

    func context(now: TimeInterval = 0, dt: CGFloat = 1.0 / 60) -> AnimationContext {
        var ctx = AnimationContext(layout: layout, geometry: geometry)
        ctx.now = now
        ctx.dt = dt
        return ctx
    }

    @Test func standardLayerOrder() {
        #expect(BehaviorCatalog.standard.layers.map(\.name) == [
            "modePose", "dozeBob", "musicBob", "clips", "breathing", "earFlicks", "purr", "gaze", "landBump",
            "blink", "limits", "posture", "tail", "zzz", "paws", "props", "popcornMotion", "teaMotion", "headphonesMotion", "snowShake",
        ])
    }

    @Test func breathingFollowsItsTrait() {
        var layer = BreathingLayer()
        var ctx = context(now: 1)
        ctx.reduceMotion = false
        let m = mode([Breathing(scale: 2, period: 4)])
        layer.enter(m, from: m, &ctx)
        var frame = AnimationFrame(pose: Pose(layout: layout))
        layer.apply(&frame, &ctx)
        #expect(abs(frame.pose.breath - 2) < 1e-9)
    }

    @Test func zzzShowsAfterItsDelay() {
        var layer = ZzzLayer()
        var ctx = context()
        ctx.modeSince = 0
        let m = mode([Zzz(after: 1)])
        layer.enter(m, from: m, &ctx)
        func zzz(at t: TimeInterval) -> Bool {
            ctx.now = t
            var frame = AnimationFrame(pose: Pose(layout: layout))
            layer.apply(&frame, &ctx)
            return frame.pose.zzz
        }
        #expect(zzz(at: 0.9) == false)
        #expect(zzz(at: 1.1) == true)
    }

    @Test func blinkingOffNeverBlinks() {
        var layer = BlinkLayer()
        var ctx = context(dt: 1.0 / 30)
        let m = mode([Blinking(false)])
        layer.enter(m, from: m, &ctx)
        for k in 0...300 {
            ctx.now = Double(k) / 30
            var frame = AnimationFrame(pose: Pose(layout: layout))
            frame.pose.eyeOpen = 1
            layer.apply(&frame, &ctx)
            #expect(frame.pose.eyeOpen == 1, "t = \(ctx.now)")
        }
    }

    @Test func blinksDoNotDependOnClipMirroring() {
        let plain = TestCat()
        let mirrored = TestCat()
        mirrored.play(.lookAround, at: 0.5)
        let a = plain.run(until: 10)
        let b = mirrored.run(until: 10)
        #expect(a.count == b.count)
        #expect(a.contains { $0.pose.eyeOpen < 0.5 }, "a blink happened in the window")
        for (x, y) in zip(a, b) {
            #expect(abs(x.pose.eyeOpen - y.pose.eyeOpen) < 1e-9, "t = \(x.t)")
        }
    }

    @Test func landingBumpsTheHeadAndKicksTheTail() {
        let idle = mode([])
        let landing = PawLanding(paw: .left, code: .a)

        var bump = LandBumpLayer()
        var ctx = context()
        bump.enter(idle, from: idle, &ctx)
        bump.pawLanded(landing, &ctx)
        var frame = AnimationFrame(pose: Pose(layout: layout))
        bump.apply(&frame, &ctx)
        #expect(frame.landBump[.left] > 0.9)
        #expect(frame.pose.headOffset.dy > 0.3)

        var kicked = TailLayer(layout: layout)
        var still = TailLayer(layout: layout)
        kicked.enter(idle, from: idle, &ctx)
        still.enter(idle, from: idle, &ctx)
        kicked.pawLanded(landing, &ctx)
        var a = AnimationFrame(pose: Pose(layout: layout))
        var b = AnimationFrame(pose: Pose(layout: layout))
        kicked.apply(&a, &ctx)
        still.apply(&b, &ctx)
        #expect(a.pose.tailAngles != b.pose.tailAngles)
    }

    @Test func aCatalogWithoutPawsStillAnimates() {
        let std = BehaviorCatalog.standard
        let catalog = BehaviorCatalog(modes: std.modes, activities: std.activities, clips: Array(std.clips.values),
                                      layers: LayerSpec.standard.filter { $0.name != "paws" })
        var a = CatAnimator(geometry: .make(.ansi), catalog: catalog)
        let cap = geometry.cap(for: .a)!
        let target = CGPoint(x: cap.rect.midX, y: cap.rect.minY + 0.25)
        var breaths: [CGFloat] = []
        for k in 0..<90 {
            let commands: [PawCommand] = k % 10 == 0 ? [.press(.left, target: target, hold: false, isReturn: false, code: .a)] : []
            let out = BrainOutput(mode: .typing, startedActivity: nil, gestures: [], pawCommands: commands,
                                  gaze: .none, inZone: false, purring: false)
            breaths.append(a.step(out, dt: 1.0 / 30, now: Double(k) / 30).breath)
            #expect(a.pressedKeys.isEmpty)
            #expect(a.landedKeys.isEmpty)
        }
        #expect(breaths.max()! - breaths.min()! > 0.1)
    }

    /// Times (s) at which `signal` is true, applying `layer` every 1/30 s for 60 s.
    func times<L: AnimationLayer>(of layer: L, mode m: ResolvedMode, where signal: (AnimationFrame, AnimationContext) -> Bool) -> [TimeInterval] {
        var layer = layer
        var ctx = context()
        layer.enter(m, from: m, &ctx)
        var out: [TimeInterval] = []
        for k in 0..<1800 {
            ctx.now = Double(k) / 30
            var frame = AnimationFrame(pose: Pose(layout: layout))
            layer.apply(&frame, &ctx)
            if signal(frame, ctx) { out.append(ctx.now) }
        }
        return out
    }

    /// How many separate stretches the times fall into (a gap over 2 s starts a new one).
    func stretches(_ ts: [TimeInterval]) -> Int {
        zip(ts, ts.dropFirst()).reduce(ts.isEmpty ? 0 : 1) { $0 + ($1.1 - $1.0 > 2 ? 1 : 0) }
    }

    @Test func sighsRecurWhileSighsAreOn() {
        func sighTimes(_ on: Bool) -> [TimeInterval] {
            times(of: BreathingLayer(), mode: mode([Breathing(scale: 1, period: 4.3, sighs: on)])) { f, c in
                abs(f.pose.breath) > 1 * c.motion + 0.01
            }
        }
        #expect(stretches(sighTimes(true)) >= 2)
        #expect(sighTimes(false).isEmpty)
    }

    @Test func earFlicksRecurWhileOn() {
        func flickTimes(_ on: Bool) -> [TimeInterval] {
            times(of: EarFlickLayer(), mode: mode([EarFlicks(on)])) { f, _ in f.pose.earR > 0 }
        }
        #expect(stretches(flickTimes(true)) >= 2)
        #expect(flickTimes(false).isEmpty)
    }

    @Test func aCatalogWithoutModePoseStillAnimates() {
        let std = BehaviorCatalog.standard
        let catalog = BehaviorCatalog(modes: std.modes, activities: std.activities, clips: Array(std.clips.values),
                                      layers: LayerSpec.standard.filter { $0.name != "modePose" })
        var a = CatAnimator(geometry: .make(.ansi), catalog: catalog)
        var last = Pose(layout: layout)
        for k in 0..<90 {
            let out = BrainOutput(mode: .idle, startedActivity: nil, gestures: [], pawCommands: [],
                                  gaze: .none, inZone: false, purring: false)
            last = a.step(out, dt: 1.0 / 30, now: Double(k) / 30)
        }
        #expect(last.pawL.target.x.isFinite && last.pawL.target.y.isFinite)
        #expect(last.pawR.target.x.isFinite && last.pawR.target.y.isFinite)
    }

    @Test func duplicateLayerNamesAreAProblem() {
        let std = BehaviorCatalog.standard
        let clips = Array(std.clips.values)
        #expect(BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: std.activities, clips: clips, layers: LayerSpec.standard).isEmpty)
        #expect(!BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: std.activities, clips: clips,
                                          layers: LayerSpec.standard + [LayerSpec.standard[0]]).isEmpty)
    }
}
