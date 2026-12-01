import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct CatalogTests {
    let std = BehaviorCatalog.standard

    func output(_ mode: Mode, activity: Activity? = nil, gestures: [Gesture] = []) -> BrainOutput {
        BrainOutput(mode: mode, startedActivity: activity, gestures: gestures, pawCommands: [],
                    gaze: .none, inZone: false, purring: false)
    }

    @Test func standardCatalogIsValid() {
        #expect(BehaviorCatalog.problems(modes: .standard, activities: std.activities, clips: Array(std.clips.values)) == [])
    }

    @Test func activitiesCarryTodaysData() {
        let expected: [(String, TimeInterval, Double, Double, Bool)] = [
            ("lookAround", 2.6, 3, 3, true), ("earTwitch", 0.5, 3, 3, true), ("groom", 4.6, 2, 2, true),
            ("stretch", 2.8, 1, 1, true), ("yawn", 2.5, 1, 3, true), ("tailCurl", 2.4, 2, 2, true),
            ("sitShift", 1.6, 2, 2, true), ("slowBlink", 1.8, 2, 2, true), ("wave", 2.2, 0, 0, false),
        ]
        let core = CatalogBuilder.build([CoreModule()])   // the cat before feature modules
        #expect(core.activities.count == expected.count)
        for (a, e) in zip(core.activities, expected) {
            #expect(a == Activity(name: e.0, duration: e.1, weight: e.2, sleepyWeight: e.3, wakes: e.4, clip: ClipID(e.0)))
        }
    }

    @Test func gesturesPlayRegisteredClips() {
        for g in [Gesture.startle, .gentleWake, .enterTap, .earsFlat, .landing] {
            #expect(std.clips[g.clip] != nil, "\(g)")
            #expect(g.clip.name == g.name)
        }
    }

    @Test func onlyTodaysClipsMirror() {
        #expect(Set(std.clips.values.filter(\.mirrorsRandomly).map(\.id)) == [.lookAround, .earTwitch, .sitShift])
        #expect(CatalogBuilder.build([CoreModule()]).clips.count == 17)
    }

    @Test func catalogProblemsDetectBrokenReferences() {
        let clips = Array(std.clips.values)
        let acts = std.activities
        let orphan = Activity(name: "orphan", duration: 1, weight: 1, sleepyWeight: 1, clip: ClipID("nowhere"))
        #expect(!BehaviorCatalog.problems(modes: .standard, activities: acts + [acts[0]], clips: clips).isEmpty)
        #expect(!BehaviorCatalog.problems(modes: .standard, activities: acts + [orphan], clips: clips).isEmpty)
        #expect(!BehaviorCatalog.problems(modes: .standard, activities: acts, clips: clips + [ClipSpec.groom]).isEmpty)
        let ghostMode = ModeTree.standard.adding(ModeSpec(id: Mode("m"), parent: .awake,
                                                          traits: [AnimationLifecycle(clipOnEnter: ClipID("ghost"))]))
        #expect(!BehaviorCatalog.problems(modes: ghostMode, activities: acts, clips: clips).isEmpty)
        #expect(!BehaviorCatalog.problems(modes: .standard, activities: [], clips: clips).isEmpty)
    }

    @Test func unknownClipIsIgnored() {
        var a = CatAnimator(geometry: .make(.ansi))
        var b = CatAnimator(geometry: .make(.ansi))
        let ghost = Gesture(name: "ghost", clip: ClipID("ghost"))
        for k in 0..<10 {
            let t = Double(k) / 30
            let pa = a.step(output(.idle, gestures: k == 2 ? [ghost] : []), dt: 1.0 / 30, now: t)
            let pb = b.step(output(.idle), dt: 1.0 / 30, now: t)
            #expect(pa == pb)
        }
    }

    @Test func activityClipsClearOnModeEntry() {
        var a = CatAnimator(geometry: .make(.ansi))
        var b = CatAnimator(geometry: .make(.ansi))
        let channels: [KeyPath<Pose, CGFloat>] = [\.headOffset.dy, \.headTilt, \.mouthOpen, \.tongue, \.earL, \.earR]
        func differs(_ p: Pose, _ q: Pose) -> Bool { channels.contains { abs(p[keyPath: $0] - q[keyPath: $0]) > 1e-9 } }
        var sawGroom = false
        for k in 0...24 {   // 0 … 0.8 s
            let t = Double(k) / 30
            let mode: Mode = t >= 0.5 ? .typing : .idle
            let pa = a.step(output(mode, activity: k == 0 ? .groom : nil), dt: 1.0 / 30, now: t)
            let pb = b.step(output(mode), dt: 1.0 / 30, now: t)
            if k == 12 { sawGroom = differs(pa, pb) }   // 0.4 s: the groom clip is visible
            if k == 24 { #expect(!differs(pa, pb)) }    // 0.8 s: cleared when typing began
        }
        #expect(sawGroom)
    }

    @Test func pickerUsesCatalogWeights() {
        let a = Activity(name: "a", duration: 1, weight: 1, sleepyWeight: 1, clip: ClipID("a"))
        let b = Activity(name: "b", duration: 1, weight: 1, sleepyWeight: 1, clip: ClipID("b"))
        let z = Activity(name: "z", duration: 1, weight: 0, sleepyWeight: 0, clip: ClipID("z"))
        var picker = ActivityPicker(seed: 3, activities: [a, b, z])
        var last: Activity?
        for _ in 0..<200 {
            let p = picker.next(sleepy: false)
            #expect(p != z)
            #expect(p != last)
            last = p
        }
    }

    // MARK: Review fixes

    @Test func catalogProblemsDetectNothingToPick() {
        let clips = Array(std.clips.values)
        #expect(!BehaviorCatalog.problems(modes: .standard, activities: [.wave], clips: clips).isEmpty)
        let awakeOnly = Activity(name: "a", duration: 1, weight: 1, sleepyWeight: 0, clip: .groom)
        #expect(!BehaviorCatalog.problems(modes: .standard, activities: [awakeOnly], clips: clips).isEmpty)
    }

    @Test func catalogProblemsDetectMissingGestureClips() {
        let withoutStartle = std.clips.values.filter { $0.id != .startle }
        #expect(!BehaviorCatalog.problems(modes: .standard, activities: std.activities, clips: Array(withoutStartle)).isEmpty)
    }

    @Test func catalogProblemsDetectClipIdMismatch() {
        let mislabelled = ClipSpec(ClipID("a")) { _ in Clip(id: ClipID("b"), duration: 1, keys: [ClipKey(0), ClipKey(1)], loops: false) }
        #expect(!BehaviorCatalog.problems(modes: .standard, activities: std.activities,
                                          clips: Array(std.clips.values) + [mislabelled]).isEmpty)
    }

    @Test func pickerRepeatsTheOnlyPickableActivity() {
        let chirp = Activity(name: "chirp", duration: 1, weight: 1, sleepyWeight: 1, clip: .groom)
        var picker = ActivityPicker(seed: 5, activities: [chirp, .wave])
        for sleepy in [false, true, false] { #expect(picker.next(sleepy: sleepy) == chirp) }
    }
}
