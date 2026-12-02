import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// A two-keyframe clip with nothing in it, for tests that only need a name.
func stubClip(_ name: String) -> ClipSpec { ClipSpec(name) { _ in Clip(duration: 1, keys: [ClipKey(0), ClipKey(1)]) } }

@Suite struct CatalogTests {
    let std = BehaviorCatalog.standard

    func output(_ mode: Mode, activity: Activity? = nil, gestures: [Gesture] = []) -> BrainOutput {
        BrainOutput(mode: mode, startedActivity: activity, gestures: gestures, pawCommands: [],
                    gaze: .none, inZone: false, purring: false)
    }

    @Test func standardCatalogIsValid() {
        #expect(BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: std.activities, clips: Array(std.clips.values)) == [])
    }

    @Test func activitiesCarryTodaysData() {
        let expected: [(String, TimeInterval, Double, Double, Bool)] = [
            ("wave", 2.2, 0, 0, false), ("lookAround", 2.6, 3, 3, true), ("earTwitch", 0.5, 3, 3, true), ("groom", 4.6, 2, 2, true),
            ("stretch", 2.8, 1, 1, true), ("yawn", 2.5, 1, 3, true), ("tailCurl", 2.4, 2, 2, true),
            ("sitShift", 1.6, 2, 2, true), ("slowBlink", 1.8, 2, 2, true),
        ]
        let snacks: Set<String> = ["eatPopcorn", "refillPopcorn", "sipTea", "refillTea", "holdSparkler", "eatMeal", "wash", "litterTrip", "batPaperClip"]
        let today = std.activities.filter { !snacks.contains($0.name) }   // before popcorn and tea
        #expect(today.count == expected.count)
        for (a, e) in zip(today, expected) {
            #expect(a.name == e.0 && a.duration == e.1 && a.weight == e.2 && a.sleepyWeight == e.3 && a.wakes == e.4)
            #expect(a.clip == ClipID(e.0))
        }
    }

    /// An activity is one value: name, numbers and clip together; the builder registers its clip.
    @Test func anActivityIsOneDeclaration() {
        let chirp = Activity(name: "chirp", weight: 1, sleepyWeight: 1,
                             clip: ClipSpec("chirp") { _ in Clip(duration: 0.8, keys: [ClipKey(0), ClipKey(0.8)]) })
        #expect(chirp.duration == 0.8)
        #expect(chirp.clip == ClipID("chirp"))
        #expect(chirp.clipSpec.clip().id == ClipID("chirp"))
        struct Chirper: BehaviorModule {
            let activity: Activity
            var id: ModuleID { ModuleID("chirper") }
            var title: String { "Chirper" }
            var summary: String { "Test-only." }
            func register(into catalog: inout CatalogBuilder) { catalog.add(activity) }
        }
        let catalog = CatalogBuilder.build(BehaviorCatalog.standardModules + [Chirper(activity: chirp)])
        #expect(catalog.activities.contains(chirp))
        #expect(catalog.clips[ClipID("chirp")] != nil)
    }

    @Test func gesturesPlayRegisteredClips() {
        for g in [Gesture.startle, .gentleWake, .enterTap, .earsFlat, .landing] {
            #expect(std.clips[g.clip] != nil, "\(g)")
            #expect(g.clip.name == g.name)
        }
    }

    @Test func onlyTodaysClipsMirror() {
        #expect(Set(std.clips.values.filter(\.mirrorsRandomly).map(\.id)) == [ClipID("lookAround"), ClipID("earTwitch"), ClipID("sitShift")])
        #expect(std.clips.count == 38)   // + perkUp, batPaperClip, welcomeBack, pickUpChip, patChip, smallPat, saveStamp, leanOnKey, capsShout, putOnHeadphones, sipTea, refillTea, glanceUpLeft, glanceUpRight, holdSparkler, caughtNapping, eatMeal, wash, litterTrip
    }

    @Test func catalogProblemsDetectBrokenReferences() {
        let clips = Array(std.clips.values)
        let acts = std.activities
        let orphan = Activity(name: "orphan", weight: 1, sleepyWeight: 1, clip: stubClip("nowhere"))
        #expect(!BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: acts + [acts[0]], clips: clips).isEmpty)
        #expect(!BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: acts + [orphan], clips: clips).isEmpty)
        #expect(!BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: acts, clips: clips + [Activity.groom.clipSpec]).isEmpty)
        let ghostMode = BehaviorCatalog.standard.modes.adding(ModeSpec(id: Mode("m"), parent: .awake,
                                                          traits: [AnimationLifecycle(clipOnEnter: ClipID("ghost"))]))
        #expect(!BehaviorCatalog.problems(modes: ghostMode, activities: acts, clips: clips).isEmpty)
        #expect(!BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: [], clips: clips).isEmpty)
    }

    @Test func unknownClipIsIgnored() {
        var a = CatAnimator(geometry: .make(.ansi))
        var b = CatAnimator(geometry: .make(.ansi))
        let ghost = Gesture(name: "ghost", clip: stubClip("ghost"))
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
        let a = Activity(name: "a", weight: 1, sleepyWeight: 1, clip: stubClip("a"))
        let b = Activity(name: "b", weight: 1, sleepyWeight: 1, clip: stubClip("b"))
        let z = Activity(name: "z", weight: 0, sleepyWeight: 0, clip: stubClip("z"))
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

    @Test func aCatalogWithNothingToPickIsValid() {   // Ruling R5: like Idle life switched off
        let clips = Array(std.clips.values)
        #expect(BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: [.wave], clips: clips).isEmpty)
        #expect(CatalogBuilder.problems([CoreModule()]).isEmpty)
        let cat = TestCat(catalog: CatalogBuilder.build([CoreModule()]), fps: 5)
        cat.run(until: 120)
        #expect(cat.startedActivities.isEmpty)
        var picker = ActivityPicker(seed: 1, activities: [.wave])
        let picked = picker.next(sleepy: false)
        #expect(picked == nil)
    }

    @Test func catalogProblemsDetectMissingGestureClips() {
        let withoutStartle = std.clips.values.filter { $0.id != ClipID("startle") }
        #expect(!BehaviorCatalog.problems(modes: BehaviorCatalog.standard.modes, activities: std.activities, clips: Array(withoutStartle)).isEmpty)
    }

    @Test func pickerRepeatsTheOnlyPickableActivity() {
        let chirp = Activity(name: "chirp", weight: 1, sleepyWeight: 1, clip: Activity.groom.clipSpec)
        var picker = ActivityPicker(seed: 5, activities: [chirp, .wave])
        for sleepy in [false, true, false] { #expect(picker.next(sleepy: sleepy) == chirp) }
    }
}
