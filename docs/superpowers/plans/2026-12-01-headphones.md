# Headphones Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** When the Mac's sound goes to headphones, the cat puts on the theme's headphones (a quick paw-to-ears gesture when it's awake and idle); when it stops, they lift off and fade. The feature is a `Headphones` module with a Settings switch.

**Architecture:**
- **Two small engine changes that any worn prop needs:** prop drawings get the theme palette, and props leave their own way (`PropPose.leaving`).
- **The `Headphones` module** in `CatKit/Modules/Headphones/`: stimulus, fact, projection, a head-anchored prop reusing the theme art, a put-on gesture rule, and a motion layer synced to the gesture's `"on"` marker.
- **The app** has a CoreAudio listener that sends yes or no on change.

**Tech Stack:** Swift 6, Core Animation, CoreAudio (`AudioObject` property listeners), Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-headphones-design.md` (approved)

## Global Constraints

- **Keep it simple** (user).
- **Golden fixtures** stay byte-identical, and `make test` passes at every commit. No scenario sends `HeadphonesChanged`.
- **The art is the theme's existing headphones drawing,** shared in code rather than copied. The popcorn bucket's look and motion stay unchanged.
- **Privacy:** only "headphones: yes or no" reaches the cat, never device names. No permission prompts. `stimuliCarryNoText` covers the new stimulus.
- **Energy:** CoreAudio property listeners only; no polling.
- **Commits:** local only, on `feature/headphones`.

## Review Focus

1. **Bluetooth that flaps on and off** (connect, drop, reconnect within seconds) must not make the cat fidget: the put-on gesture is `.ambient`, so the attention budget caps it. Pinned by `flappingHeadphonesDontSpamTheGesture` (Task 2).
2. **Headphones connected while the cat sleeps:** they appear without waking it, and no gesture plays later on waking. Pinned by `asleepGetsHeadphonesWithoutWaking` (Task 2).
3. **A theme change while the headphones are on** recolors them to the new eye and accent colors. Pinned by `rendererRethemesPropDrawings` (Task 1) and the visual check (Task 2).
4. **Turning the Headphones switch off while they're on:** they lift and fade away, and turning it back on brings them back. Pinned by `switchOffTakesThemOff` (Task 2).
5. **The theme's accessory already being headphones:** turning on the feature changes nothing visible (the two drawings coincide). Checked in Task 2's visual check.

---

### Task 1: Props see the theme and leave their own way

**Files:**
- Modify:
  - `CatKit/Render/PropLayers.swift`: `PropDrawing.retheme(_:)`, with a default no-op;
  - `CatKit/Render/CatRenderer.swift`: retheme on creation and in `setTheme`;
  - `CatKit/Animation/Layers/PropsLayer.swift`: `PropPose.leaving`. Leaving props get `leaving` progress and no longer get `drop`.
  - `CatKit/Modules/Popcorn/PopcornBucket.swift`: the bucket maps `leaving` to its drop.
- Test: `CatKitTests/PropsTests.swift`, `PopcornTests.swift`.

**Interfaces:**
- **Produces:**
  - `PropDrawing.retheme(_ palette: CatPalette)`. The default does nothing. The renderer calls it right after `makeDrawing` and for every existing drawing in `setTheme`.
  - `PropPose.leaving: CGFloat`, 0…1 (default 0). `PropsLayer` sets it to `u` over the existing 0.35 s while a prop goes away, and leaves `drop` at 0. `drop` stays for feature motion such as popcorn's refill.
  - `PopcornBucketDrawing.apply`: the bucket translates by `pose.drop + PropsLayer.slideDistance * leaving * leaving`, which is today's curve.

- [ ] **Step 1: Write the failing tests.**
  - **`propsLeaveWithProgress`** (replaces the `drop` assertions in `propsPopInAndSlideAway`): after the prop vanishes, `leaving` rises from 0 to above 0.9 before removal; `drop` stays 0; fill is kept.
  - **`rendererRethemesPropDrawings`** (`@MainActor`): a test drawing records the palettes it receives. It gets one on creation; after `renderer.setTheme(CatTheme(eyes: .green))` it has received a second palette with that theme's `iris`.
  - **`bucketLeavesAsBefore`:** a `PopcornBucketDrawing` applied with `leaving: 0.5, drop: 0` has the same `bucket.transform` as `translation(0, 42 * 0.25)` combined with scale 1.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test` (read its stdout). Expected: `** TEST BUILD FAILED **` (`leaving` and `retheme` are undefined).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: success, with fixtures clean. Run `make snap SCENARIO=popcornEnd` and check the slide-away looks as before.
- [ ] **Step 5: Commit.** `git commit -m "feat: props see the theme and leave their own way"`

---

### Task 2: The Headphones module

**Files:**
- Create, in `CatKit/Modules/Headphones/`:
  - `HeadphonesModule.swift`;
  - `HeadphonesChanged.swift` (the stimulus);
  - `HeadphonesFact.swift` (the fact and its projection);
  - `HeadphonesProp.swift` (the prop and drawing);
  - `PutOnHeadphones.swift` (the gesture, its clip and the rule);
  - `HeadphonesMotionLayer.swift`.
- Create:
  - `CatKit/Render/HeadphonesArt.swift`: the theme art, moved out of `AccessoryLayers.buildHeadphones` so both use it;
  - `CatKit/Input/HeadphonesDetection.swift`;
  - `CatKitTests/HeadphonesTests.swift`.
- Modify:
  - `CatKit/Render/AccessoryLayers.swift`: uses `HeadphonesArt`;
  - `CatKit/Behavior/StandardCatalog.swift`: `HeadphonesModule()` last in `standardModules`;
  - `CatKitTests/StimulusTests.swift`;
  - `catsnap/Scenarios.swift`: a `headphones` scenario and a `.headphones(Bool)` event.

**Interfaces:**
- **Consumes:** Task 1's `retheme` and `leaving`.
- **Produces:**
  - `public struct HeadphonesChanged: Stimulus, Equatable { public var on: Bool }`.
  - `public enum HeadphonesDetection`:
    - a nested `public enum Transport: Sendable { case builtIn, bluetooth, usb, other }`;
    - `public static func isHeadphones(transport: Transport, dataSourceIsHeadphones: Bool, name: String) -> Bool`.

    Rules: built-in counts when the data source is headphones; Bluetooth always counts; USB counts when the lowercased name contains one of `headset`, `headphone`, `earphone`, `earbud`, `airpods`; everything else doesn't.
  - `ModuleID.headphones`, and `HeadphonesModule`: title "Headphones", summary "Puts on headphones when you're wearing yours.", on by default, no options.
  - `enum HeadphonesArt { @MainActor static func layers(canvas: CGSize, palette: CatPalette) -> [CALayer] }`: the exact paths, widths and colors from today's `buildHeadphones`.
  - **`HeadphonesProp`** (`PropID("headphones")`): shown with fill 1 while the fact is on. Its drawing:
    - is a single `.head` part: a group layer whose sublayers are rebuilt from `HeadphonesArt` in `retheme`;
    - in `apply`, scales by `shown` about (100, 40), translates up by `8 * leaving`, and sets opacity to `1 - leaving`.
  - **`Gesture.putOnHeadphones`:** priority `.ambient`. Its clip lasts about 0.9 s, with marker `"on"` at about 0.45 s: both paws rise to the ears, then lower, and a slow blink follows. The keyframes are the builder's call.
  - **`PutOnHeadphonesRule`:** plays `.putOnHeadphones` on `HeadphonesChanged(on: true)` when the fact was off and the cat isn't asleep (`facts.asleepSince == nil`).
  - **`HeadphonesMotionLayer`** (added after `"props"`):
    - on `.started(putOnHeadphones)`, it holds the headphones' `shown` at 0;
    - from the `"on"` marker (or on `.ended`), it pops them in with `PropsLayer.overshoot` (or `easeOut` under Reduce Motion) over `PropsLayer.popIn`;
    - without the gesture, `PropsLayer`'s own pop-in stands.

- [ ] **Step 1: Write the failing tests in `HeadphonesTests`.**
  - **`detectionTable`:**
    - built-in jack → true;
    - built-in speakers → false;
    - Bluetooth "Living Room Speaker" → true (documented limitation);
    - USB "Jabra Evolve2 Headset" → true;
    - USB "Scarlett 2i2" → false;
    - other → false.
  - **`onAndOffShowAndHideThem`:** `HeadphonesChanged(on: true)` at 1 → the headphones prop is in `output.props` by 1.1. Off at 3 → gone by 3.1, and `pose.props` shows `leaving` > 0 during 3.0–3.35.
  - **`putOnGestureWhenAwakeAndIdle`:** idle, on at 1 → `gestures` contains `.putOnHeadphones`. Typing at 0.8–1.4 with on at 1 → no `.putOnHeadphones`. The prop is still there.
  - **`appearsAtTheMarker`:** with the gesture, the headphones' `shown` is 0 until the `"on"` marker time and reaches 1 within `PropsLayer.popIn` after it. Without the gesture (while typing), `shown` reaches 1 within `popIn` of the stimulus.
  - **`asleepGetsHeadphonesWithoutWaking`** (Review Focus 2): napped at 1, on at 2 → still `.asleep` at 3, the prop is present, and there's no `.putOnHeadphones` through 10.
  - **`flappingHeadphonesDontSpamTheGesture`** (Review Focus 1): on/off toggled every 0.5 s from 1 to 4 → at most 3 `.putOnHeadphones` gestures.
  - **`switchOffTakesThemOff`** (Review Focus 4): on at 1; a config with the Headphones switch off at 2 → no prop by 2.1. Switch back on at 3 → present by 3.1.
  - **`theThemeAccessoryUsesTheSharedArt`:** `HeadphonesArt.layers(canvas: CatLayout.standard.canvas, palette: CatTheme().palette).count == 6`: the band's two strokes plus a cup and a light for each ear, as in today's `buildHeadphones`.
  - Add `HeadphonesChanged(on: true)` to `stimuliCarryNoText`.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`HeadphonesChanged` is undefined).
- [ ] **Step 3: Implement.** Move the art without changing a value.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: success, with fixtures byte-identical.
- [ ] **Step 5: Visual check.**
  1. Render `make snap SCENARIO=headphones SNAPARGS="--size 480"`. The scenario: headphones on at 1 while idle, then off at 4.
  2. View the sheet. Expected:
     - paws rise to the ears, the headphones snap on with a bounce, then a slow blink;
     - later they lift and fade;
     - the colors match the theme accessory.
  3. Also render the scenario with `--theme` set to an accessory of headphones (check `catsnap`'s options; add a scenario theme if needed). Expected: no visible doubling.
- [ ] **Step 6: Commit.** `git commit -m "feat: headphones — the cat wears them when you wear yours"`

---

### Task 3: The sensor (app)

**Files:**
- Create: `Catav/Input/HeadphonesSensor.swift`.
- Modify: `Catav/App/AppModel.swift`: start the sensor after the window exists; on each answer, `window?.catView.receive(HeadphonesChanged(on:))`.

**Interfaces:**
- **Consumes:** `HeadphonesDetection`, `HeadphonesChanged`.
- **Produces:** `@MainActor final class HeadphonesSensor` with `init(onChange: @escaping (Bool) -> Void)`.
  - It reads the default output device: `kAudioHardwarePropertyDefaultOutputDevice` on `kAudioObjectSystemObject`.
  - Its transport (`kAudioDevicePropertyTransportType`) maps to `HeadphonesDetection.Transport`: built-in → `.builtIn`; Bluetooth and BluetoothLE → `.bluetooth`; USB → `.usb`; anything else → `.other`.
  - Its output data source (`kAudioDevicePropertyDataSource`, output scope) counts as headphones when it equals `'hdpn'`.
  - Its name comes from `kAudioObjectPropertyName`.
  - It calls `onChange` once at start, then only when the answer changes.
  - It listens with `AudioObjectAddPropertyListenerBlock` on the main queue to the default-output change, and to the current device's data-source change, re-registering when the device changes.

- [ ] **Step 1: Implement.** Run `make build`. Expected: `** BUILD SUCCEEDED **`.
- [ ] **Step 2: Scratch check on this Mac.** In a throwaway script (not committed), read the current default output's transport, data source and name with the same calls. Print only the classification (`yes`/`no` and the transport kind), not the name. Record the result in the ledger.
- [ ] **Step 3: Run the tests.** Run `make test`. Expected: success.
- [ ] **Step 4: Commit.** `git commit -m "feat(app): headphones sensor (CoreAudio output route, listeners only)"`

---

### Task 4: Docs

**Files:** `README.md`.

- [ ] **Step 1: Update the README.**
  - **"Using it":** a line on headphones.
  - **"Privacy, precisely":** Catav reads which kind of device the sound goes to (built-in, Bluetooth, USB and its name) to tell whether it's headphones; only yes or no reaches the cat, nothing is stored.
- [ ] **Step 2: Commit.** `git commit -m "docs: headphones"`
