# Phase 6: Popcorn While Watching Video Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** When the person watches a video, a popcorn bucket (the signed-off art) appears beside the keyboard. After 30 s the cat starts eating, at a pace that slows over time, and refills the bucket with a quick animation when it's empty. The cat stays awake for the whole viewing.

**Architecture:**
- **Props, a new extension point.** The brain's output carries `props: [PropState]`, computed by catalog-listed **prop sources** from facts. A props animation layer turns them into per-frame `PropPose`s (pop-in, slide-away, the refill slide, a kernel held in the paw). The renderer draws them from a catalog **prop spec** registry.
- **The popcorn feature is one folder,** `CatKit/Modules/Popcorn/`:
  - the stimulus, a fact and a projection that keep the viewing session (it survives 20 s gaps);
  - a condition, the `watchingVideo` mode at `.rest + 20`;
  - the `eatPopcorn` and `refillPopcorn` activities with their clips;
  - the `PopcornSnacking` strategy;
  - the bucket's prop source and drawing (ported from the approved spike).
- **The sensor lives in the app.** It reads "keep the display awake" power assertions, minus Catav itself and call or presentation apps. The pure decision is in CatKit, so it can be tested.

**Tech Stack:** Swift 6 (strict concurrency), Swift Testing, Core Animation, IOKit power assertions, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-popcorn-design.md` (approved; art signed off)

## Global Constraints

- **Keep it simple** (user).
- **Art:** the popcorn must look exactly as signed off. Port `CatKit/Render/PopcornSpike.swift`'s geometry and colors verbatim, then delete the spike file and its `CATAV_POPCORN_SPIKE` hook in `CatRenderer.swift`.
- **Golden fixtures stay byte-identical,** and `make test` passes at every commit. No existing scenario plays a video.
- **Privacy:** only "a video is playing: yes or no" reaches the cat. `stimuliCarryNoText` covers the new stimulus.
- **Energy:**
  - the sensor runs at most every 2 s, and only while the cat is visible;
  - without a video session, the per-frame cost is a few empty-fact reads and an empty props array;
  - the Release benchmark (`make bench`) still passes.
- **Commits:** local only, on `feature/phase6-popcorn`.

## Review Focus

1. **The viewing session survives short gaps but ends after 20 s without video.** Pinned by `sessionSurvivesShortGapsAndEndsAfterTwentySeconds`.
2. **The bucket and its fill level persist through interruptions** (typing, petting, carrying, an already-sleeping cat). Pinned by `bucketStaysThroughInterruptions`.
3. **The pace and the refill:** the first bite at 30 s, intervals that grow from about 8 s to 25 s, and a refill after 15 bites. Pinned by `snackingPaceAndRefill`.
4. **The sensor ignores Catav, call apps and presentation apps.** Pinned by `videoDetectionIgnoresCallsPresentationsAndCatav`.
5. **The look and motion match the signed-off art.** Checked by rendering a `catsnap` popcorn video and comparing it with `build/popcorn/v3-*`.

---

### Task 1: Props — the extension point

**Files:**
- Create: `CatKit/Behavior/Props.swift` (`PropID`, `PropState`, `PropSource`), `CatKit/Animation/Layers/PropsLayer.swift`, `CatKit/Render/PropLayers.swift` (`PropSpec`, `PropDrawing`, the renderer's prop containers), `CatKitTests/PropsTests.swift`. The catalog also gains `adding(layer:after:)`.
- Modify:
  - `CatKit/Behavior/CatBrain.swift` (`BrainOutput.props`, computed from the catalog's prop sources each tick);
  - `CatKit/Behavior/BehaviorCatalog.swift` and `StandardCatalog.swift` (`propSources`, `props` registry, `adding(propSource:)`, `adding(prop:)`, problems);
  - `CatKit/Animation/Pose.swift` (`props: [PropPose]`);
  - `CatKit/Animation/AnimationLayer.swift` (`"props"` layer appended last, after `"paws"`);
  - `CatKit/Render/CatRenderer.swift` (prop containers: "back" between the body and the keyboard, "front" above the paws; it takes a catalog);
  - `CatKit/View/CatView.swift` (passes the catalog to the renderer).

**Interfaces:**
- **`PropID`:** `public struct PropID: Hashable, Sendable, CustomStringConvertible { public let name: String }`.
- **`PropState`:** `public struct PropState: Sendable, Equatable { public var id: PropID; public var fill: Double }`, where `fill` runs from 0 to 1.
- **`PropSource`:** `public protocol PropSource: Sendable` with `var props: [PropID] { get }` (declared, for validation) and `func props(_ facts: BrainFacts, at t: TimeInterval) -> [PropState]`. The brain evaluates every source at the end of `tick`, and `BrainOutput.props` (default `[]`) holds the result.
- **`PropPose`:** `public struct PropPose: Sendable, Equatable` with:
  - `id: PropID` and `fill: Double`;
  - `shown: CGFloat`: 0 to 1, a pop-in scale with a little overshoot;
  - `drop: CGFloat`: canvas units downward, used by slide-away and the refill;
  - `held: CGPoint?`: a piece held in the left paw.
- **`PropsLayer`** (layer name `"props"`, after `"paws"`) is generic and knows nothing about popcorn. It reads `output.props`:
  - a newly present prop pops in over 0.25 s;
  - a vanished prop slides down by 30 units over 0.35 s, then is removed.

  It writes `frame.pose.props`, carrying each prop's `fill`. Feature-specific prop motion belongs to the feature's own layer, added after `"props"`.
- **`BehaviorCatalog.adding(layer:after:)`:** `public func adding(layer: LayerSpec, after name: String) -> BehaviorCatalog`, the counterpart of `adding(layer:before:)`.
- **`PropDrawing`:** `@MainActor public protocol PropDrawing: AnyObject` with `var back: CALayer { get }`, `var front: CALayer? { get }` and `func apply(_ pose: PropPose)`.
- **`PropSpec`:** `public struct PropSpec: Sendable { public let id: PropID; public let make: @MainActor @Sendable (CatLayout) -> any PropDrawing }`.
- **`BehaviorCatalog`:**
  - new properties `propSources: [any PropSource]` (default `[]`) and `props: [PropID: PropSpec]` (default `[:]`);
  - new init parameters `propSources: … = []` and `props: [PropSpec] = []`;
  - new methods `adding(propSource:)` and `adding(prop:)`; every rebuild carries both new lists;
  - new problems: duplicate prop ids, and a source declaring a prop with no spec.
- **`CatRenderer`:**
  - `init(geometry:theme:layout:catalog: BehaviorCatalog = .standard)`;
  - `apply(_ pose:)` creates a prop's drawing lazily on first sight and calls `apply(propPose)`;
  - a prop absent from the pose has its layers hidden.

- [ ] **Step 1: Write the failing tests in `PropsTests`.** Use a test-only prop `PropID("testBox")`, with a `PropSource` that shows it while a module fact flag is set, and a `PropDrawing` that's a plain square layer.
  - **`propSourcesFeedBrainOutput`:** a brain without the flag has empty `props`; with it, `props == [PropState(id: testBox, fill: 1)]`.
  - **`propsPopInAndSlideAway`:** an animator fed outputs where the prop appears at 0 and disappears at 1 s:
    - `shown` rises from 0 to 1 by 0.3 s;
    - after 1 s, `drop` grows past 25 by 1.4 s;
    - the prop is gone from `pose.props` by 1.5 s.
  - **`catalogRejectsPropsWithoutSpecs`:** a source declaring `PropID("ghost")` with no spec gives a problem.
  - **`rendererDrawsAndHidesProps`:** a `CatRenderer` with a catalog holding the test spec creates the drawing when the pose has the prop, and hides it once the pose no longer has it.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`PropID` is undefined).
- [ ] **Step 3: Implement.** Run `make test && make build`. Expected: both succeed, with the fixtures untouched.
- [ ] **Step 4: Commit.** `git commit -m "feat: props — a new extension point for objects beside the cat (sources, animation, drawing)"`

---

### Task 2: The popcorn module

**Files:**
- Create the folder `CatKit/Modules/Popcorn/` with:
  - `VideoPlayingChanged.swift`, the stimulus;
  - `PopcornFact.swift`, the fact and its projection;
  - `WatchingVideo.swift`, the condition;
  - `WatchingVideoMode.swift`, the mode spec and pose;
  - `PopcornActivities.swift`, `eatPopcorn` and `refillPopcorn` with their clips;
  - `PopcornSnacking.swift`, the activity strategy;
  - `PopcornBucket.swift`, the prop source, `PropSpec` and `PropDrawing`, ported from the spike;
  - `PopcornMotionLayer.swift`, the refill drop and the kernel held in the paw;
  - `PopcornModule.swift`, `static func adding(to: BehaviorCatalog) -> BehaviorCatalog`.

  Also create `CatKitTests/PopcornTests.swift`.
- Modify:
  - `CatKit/Behavior/Modes/Strategies.swift` and `CommonStrategies.swift`, plus `ActivityEngine.swift`: `ActivityStrategy.tick` takes `facts: inout BrainFacts`, so a strategy can keep its own counters;
  - `StandardCatalog.swift` (the standard catalog goes through `PopcornModule.adding(to:)`);
  - `StimulusTests.swift` (the new stimulus joins `stimuliCarryNoText`);
  - `catsnap/Scenarios.swift` (a `popcorn` scenario).
- Delete: `CatKit/Render/PopcornSpike.swift`, and the `CATAV_POPCORN_SPIKE` line in `CatRenderer.swift`.

**Interfaces:**
- **`VideoPlayingChanged`:** `public struct VideoPlayingChanged: Stimulus, Equatable { public var on: Bool }`.
- **`Popcorn`:** a `Fact` with `sessionSince: TimeInterval?`, `videoOn: Bool`, `offSince: TimeInterval?`, `piecesLeft = 15` and `bites = 0`.
- **`PopcornProjection`:**
  - on `on: true`: set `videoOn`, clear `offSince`, and start a session if none (`sessionSince = t`, `piecesLeft = 15`, `bites = 0`);
  - on `on: false`: clear `videoOn` and set `offSince = t`;
  - `tick` ends the session (sets `sessionSince = nil`) once `offSince` is at least **20 s** old.
- **`WatchingVideo`:** a `Condition` that holds when a session exists and `t - sessionSince >= 3`.
- **The mode:** `Mode.watchingVideo`, under `.awake`. Its transition is `Transition(to: .watchingVideo, when: WatchingVideo(), priority: .rest + 20)`. Traits:
  - `UsesPose(WatchingVideoPose())`: a calm, attentive sit, ears slightly forward, `headOffset.dy` about 1;
  - `UsesGaze(LookAtUser())`;
  - `UsesActivities(PopcornSnacking())`;
  - `AnimationLifecycle(clearsActivityClipsOnEnter: true)`;
  - `FrameRatePreference.calm`;
  - `StatusText(String(localized: "Watching with you"))`.
- **Activities:**
  - `Activity.eatPopcorn` (duration 1.6, weights 0/0, `wakes: false`). Its clip uses `ClipAnchors`: the left paw reaches the bucket's rim near (50, 82) on the standard layout, rises to the mouth, and the mouth opens and closes twice. The head turns slightly toward the bucket on the reach.
  - `Activity.refillPopcorn` (duration 1.0, weights 0/0, `wakes: false`). Its clip is a quick head dip toward the bucket with a slight lean; the bucket's motion comes from `PropsLayer`.
  - Both clips go into the module's catalog additions. The activities are listed after the standard ones, and since their weights are 0, they're never picked at random.
- **`PopcornMotionLayer`:** an `AnimationLayer` named `"popcornMotion"`, added by the module with `adding(layer:after: "props")`. It adjusts the `.popcornBucket` entry in `frame.pose.props`:
  - when `startedActivity` is `refillPopcorn`, `drop` goes 0 → 30 → 0 over the activity's 1.0 s: down fast in the first 0.3 s, a short pause, then back up with a small overshoot;
  - while an `eatPopcorn` started within the last 1.6 s is in its 25–70% window, `held = frame.pose.pawL.target`.
- **`PopcornSnacking`:** an `ActivityStrategy` (`cancelsCurrentActivity: false`). Its `tick`:
  1. Nothing before `sessionSince + 30`, or while the clock says busy (`t < activityUntil || t < nextActivityAt`).
  2. If `piecesLeft == 0`: start `refillPopcorn`. Set `piecesLeft = 15`, `activityUntil = t + 1.0` and `nextActivityAt = activityUntil + 2`.
  3. Otherwise start `eatPopcorn`. Decrement `piecesLeft`, increment `bites`, set `activityUntil = t + 1.6`, and set `nextActivityAt = activityUntil + interval`, where `interval = min(25, 8 + 1.2 * bites) * (0.85 + 0.3 * picker.unit())`.
- **`PopcornBucketSource`:** declares `[.popcornBucket]`. It returns `[PropState(id: .popcornBucket, fill: Double(piecesLeft) / 15)]` when a session exists and `t - sessionSince >= 3`; otherwise `[]`.
- **`PopcornBucketDrawing`:**
  - The `back` layer holds the inside, heap, wall and rim, ported verbatim from the spike.
  - The heap has three stages: fill above 2/3 is full, above 1/5 is half, otherwise nearly empty. All three stage layers are built once; `apply` switches which one is visible.
  - The `front` layer is one kernel, made with the same `kernel(...)` drawing, centered at `held`.
  - `apply` sets a transform: scale `shown` about the base center (43.5, 108), then translate by `drop`.
  - The `back` layer sits in the renderer's back container, between the body and the keyboard, so the keyboard hides the dropped bucket.
- **`catsnap`:** scenario `popcorn`. It sends `VideoPlayingChanged(on: true)` at 0.5 s and steps 65 s, so the frames cover pop-in, the first bites and a refill. To shorten it, use a test-only fact preset where needed; otherwise render frames at the interesting times.

- [ ] **Step 1: Write the failing tests in `PopcornTests`** (TestCat with `send(VideoPlayingChanged(on:), at:)`).
  - **`sessionSurvivesShortGapsAndEndsAfterTwentySeconds`** (Review Focus 1):
    - on at 1 → `watchingVideo` at 4.0, and the bucket in `output.props` from 4.0;
    - off at 10 and on at 25 (a 15 s gap) → still `watchingVideo` throughout;
    - off at 40 → props still present at 59.9, gone at 60.1, and the mode leaves `watchingVideo` by 60.1.
  - **`snackingPaceAndRefill`** (Review Focus 3):
    - on at 0 → the first `eatPopcorn` starts at 30;
    - the gaps between eats grow, but every gap is at most 25 × 1.15 + 1.6;
    - the 16th snack activity is `refillPopcorn`, after which eating resumes;
    - the bucket's `fill` reads 1.0, then 14/15 after the first bite, and so on; 0 just before the refill; 1.0 after it.
  - **`bucketStaysThroughInterruptions`** (Review Focus 2):
    - with video on, typing at 40–42 → mode `.typing`, and the bucket is still in `props` with an unchanged `fill`;
    - a petting stroke at 50 → `.petting` with the bucket present;
    - a separate cat napped (Nap Now) at 1, with video on at 2 → it stays `.asleep`, and the bucket appears at 5.
  - **`watchingKeepsTheCatAwake`:** video on and no input for 10 minutes (default `sleepDelay` 120) → the mode is `watchingVideo` at 600, never `.asleep`.
  - **`traceExplainsPopcorn`:** a tracing cat records `mode idle → watchingVideo (420 WatchingVideo)` and `started eatPopcorn`.
  - Add `VideoPlayingChanged(on: true)` to the samples in `stimuliCarryNoText`.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`VideoPlayingChanged` is undefined).
- [ ] **Step 3: Implement the module, then port the art.**
  - Port `PopcornSpike` into `PopcornBucketDrawing`, with the same coordinates, colors and kernel geometry.
  - Delete the spike file and its hook.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build && make bench`. Expected:
  - all succeed;
  - the fixtures are untouched;
  - `BENCH scaled` is still under 50 µs.
- [ ] **Step 5: Visual check.**
  1. Run `make snap SCENARIO=popcorn SNAPARGS="--size 720 --video"`.
  2. View the sheet: the bucket matches `build/popcorn/v3-full.png`; the bite reads as paw → bucket → mouth, with the kernel visible in the paw; the refill drops behind the keyboard and pops back up full.
  3. Fix the clip keyframes until it reads cleanly. The motion is the builder's call; the art is not.
- [ ] **Step 6: Commit.** `git commit -m "feat: popcorn while watching video — session, watching mood, snacking and refill, the bucket prop"`

---

### Task 3: Video sensor and setting (app)

**Files:**
- Create: `CatKit/Input/VideoDetection.swift` (pure logic), `Catav/Input/VideoSensor.swift` (IOKit + NSRunningApplication), `CatKitTests/VideoDetectionTests.swift`.
- Modify: `Catav/App/AppModel.swift` (poll every 2 s while the cat is visible; send the stimulus on change), `Catav/App/AppSettings.swift` (`popcornWhileWatching`, default `true`, key `catav.popcornWhileWatching`), `Catav/UI/Settings/SettingsView.swift` (a toggle next to "Hide when an app is in full screen": "Popcorn while watching video").

**Interfaces:**
- **`VideoDetection.isWatching`:** `public enum VideoDetection` with `public static func isWatching(assertions: [Int32: [String]], ownPID: Int32, bundleID: (Int32) -> String?) -> Bool`. It returns true when any process other than `ownPID` holds `"PreventUserIdleDisplaySleep"` or `"NoDisplaySleepAssertion"`, and that process's bundle ID is not in `ignoredBundleIDs`.
- **`ignoredBundleIDs`:** `public static let ignoredBundleIDs: Set<String>`, containing:
  - Zoom: `us.zoom.xos`
  - FaceTime: `com.apple.FaceTime`
  - Microsoft Teams: `com.microsoft.teams`, `com.microsoft.teams2`
  - Webex: `com.cisco.webexmeetingsapp`, `Cisco-Systems.Spark`
  - Slack: `com.tinyspeck.slackmacgap`
  - Discord: `com.hnc.Discord`
  - Keynote: `com.apple.iWork.Keynote`
  - PowerPoint: `com.microsoft.Powerpoint`
- **`VideoSensor`:** `final class VideoSensor` (`@MainActor`) with `func poll() -> Bool`.
  - It reads `IOPMCopyAssertionsByProcess` into `[pid: [assertion type strings]]`, then calls `VideoDetection.isWatching` with `ProcessInfo.processInfo.processIdentifier` and `NSRunningApplication(processIdentifier:)?.bundleIdentifier`.
  - Unknown or nil bundles count as not ignored.
- **`AppModel`:**
  - Every 4th activity poll (the activity poll runs every 0.5 s, so every 2 s), it computes `watching = settings.popcornWhileWatching && catVisible && videoSensor.poll()`.
  - When that differs from the last value sent, it sends `cat.receive(VideoPlayingChanged(on: watching))`.
  - Turning the setting off sends `on: false` at once.

- [ ] **Step 1: Write the failing tests in `VideoDetectionTests`.**
  - **`videoDetectionIgnoresCallsPresentationsAndCatav`** (Review Focus 4):
    - pid 10 (`com.apple.Safari`) with `PreventUserIdleDisplaySleep` → true;
    - only Catav's pid → false;
    - only Zoom → false;
    - only Keynote → false;
    - Zoom and Safari → true;
    - an unrelated assertion type (`PreventUserIdleSystemSleep`) → false;
    - an unknown bundle with `NoDisplaySleepAssertion` → true.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`VideoDetection` is undefined).
- [ ] **Step 3: Implement.** Run `make test && make build`. Expected: both succeed.
- [ ] **Step 4: Manual check** (record in the ledger). Run `make install`, open a YouTube video in Safari in a window, and wait. After about 3 s the bucket appears, and after 30 s the cat eats. Pause the video; after 20 s the bucket slides away. Look for the toggle in Settings.
- [ ] **Step 5: Commit.** `git commit -m "feat(app): video sensor (display-awake assertions, minus calls and presentations) and the popcorn setting"`

---

### Task 4: Docs

**Files:** `README.md`, `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` (§10's phase-6 row).

- [ ] **Step 1: Update the README.**
  - **"Using it":** one line on popcorn.
  - **"Privacy, precisely":** Catav reads which apps ask macOS to keep the screen awake, to guess "a video is playing". Only yes or no is used; nothing is stored.
  - **"Adding a behavior":** add the feature-folder pattern (`CatKit/Modules/Popcorn/` as the worked example) and props (`PropSource`, `PropSpec`).
- [ ] **Step 2: Update the spec.** §10's phase-6 row becomes "Popcorn while watching video (popcorn design doc)".
- [ ] **Step 3: Commit.** `git commit -m "docs: popcorn — usage, privacy note, the module and props patterns"`
