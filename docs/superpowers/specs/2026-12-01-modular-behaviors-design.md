# Catav: easy-to-add behavior modules (design)

*Status: outline approved by the user · 2026-12-01 ("Yes, I approve"). Grouping by feature: "A, by feature". Builder check: "nothing important left". Items marked **[call]** are Claude's.*
*Phases 7 and 8 of [2026-12-01-behavior-architecture-proposal.md](2026-12-01-behavior-architecture-proposal.md), after [popcorn](2026-12-01-popcorn-design.md).*

## 1. Intent and why

The user plans many more context-based behaviors and moods. The ones known so far:
1. Keyboard backlight: synced with the Mac's backlight, off, or set by hand.
2. Headphones whenever any are plugged in or connected.
3. Eyes follow the mouse.
4. When idle, a choice of routines instead of only getting tired and sleeping: sleep, eat, go poop, wash.
5. Turn any behavior off in Settings.
6. Customize any behavior in Settings, per extension.
7. Dozing off after typing for a long time, with the paws still typing.
8. Seasonal behaviors (Christmas, New Year, winter), for example tea instead of popcorn in winter.

Popcorn, the first new situation (phase 6), showed where the system is weak (§3). The user asked to fix that first, and to simplify, so that new behaviors aren't merely plugins but **easy-to-add** plugins: "I hope it worth it".

## 2. Goals, non-goals, anti-goals

**Goals**
- Fix the five weak spots popcorn exposed (§3).
- Make a new behavior a short, single-folder module with as few concepts and declarations as possible (§5.6).
- A **module contract**: every feature module has a name and a summary, an on/off switch the system enforces, and options it declares itself.
- Regroup today's built-in behaviors into feature modules **by feature** (the user's choice, "A"). Typing along stays always on.
- **Phase 8:** Settings › Behavior is generated from the modules' declarations, one section per feature.

**Non-goals** (each comes with its own feature)
- Idle routines (feature 4).
- Hooks that restyle existing parts, such as the keyboard backlight (feature 1).
- Season and holiday facts and variants (feature 8).
- Accessory slots driven by behaviors (feature 2). The theme's accessories stay as they are.
- Per-item switches, such as turning off only grooming. The user chose switches by feature.

**Anti-goals**
- **Changing existing behavior.** Phase 7 keeps the golden fixtures (`CatKitTests/BehaviorGolden/`) **byte-identical**. Popcorn's tests keep passing, adjusted only where an internal API changed.
- More ceremony per module than today.
- A needy cat. The attention budget and the bands stay.
- A performance regression, or a privacy regression: stimuli still carry no text.

## 3. What popcorn exposed

1. **Modules had to know about each other.** Nap Now and the "tired" sleep share one transition at `.rest` (400), so popcorn's watching mood (420) beat Nap Now, and popcorn's condition had to check `napAt`.
2. **Animation timing was copied by hand.** The kernel in the paw used fractions (30–60 %) that must match the bite clip's keyframes. A bite cut short behaved inconsistently.
3. **Strategies write facts.** `ActivityStrategy.tick` took `facts: inout` so popcorn could count bites. That broke the rule that strategies only read, and popcorn drew from the shared activity random stream, shifting the idle cat's later picks.
4. **Registration is order-dependent and checked at every step.** Each `adding(…)` validated a half-built catalog, so a prop source added before its drawing crashed at startup. A module was seven hand-chained calls.
5. **The benchmark gate is flaky.** Its 50 µs limit sits about 2 % above the typical scaled result, and main itself fails it about half the time.

## 4. Constraints

- Swift 6 strict concurrency, macOS 26, XcodeGen, Swift Testing.
- **Phase 7 is CatKit only, plus the minimal app changes needed to compile:**
  - the app keeps its hand-written Settings screen;
  - only how it hands values to the cat changes.
- `make test` passes at every commit. **The golden fixtures stay byte-identical through phase 7.** The golden scenarios' Swift setup may change to the new API; the recorded fixtures may not.
- Privacy and energy rules as before (README "Privacy, precisely").
- Keep it simple: no speculative engines. Each new mechanism has a consumer in this phase.

## 5. Design: phase 7, the engine

### 5.1 Commands beat moods

- **A new band**, `Priority.command`, at 750: above attention (petting, 700), below safety (800).
  - It's for things the person explicitly asks the cat to do.
  - Ties are still rejected, so a collision with `.attention + 50` is caught at build.
  - **[call]** The value. Update `Priority`'s doc comment.
- **Nap Now gets its own transition** into `asleep` at `.command`, on the condition "a nap was requested" (`napAt != nil`). "Tired" sleep stays at `.rest` on idle time only.
  - The "stays asleep" transition (`.safety + 50`, from `asleep`) keeps today's combined condition: nap **or** idle.
- **Popcorn's watching condition drops its `napAt` check.** `napNowWinsOverWatching` must still pass.
- **Golden fixtures:** the nap scenarios (`napNow`, `forcedWhileAsleep`) have nothing competing with the nap, so they should stay identical. The builder check confirmed this against the code. Nap Now now beats a break nudge, and typing or a stroke still wakes the cat by clearing the nap. `standardTableOrder`'s expected list gains the new transition.

### 5.2 Clip markers

- **A clip can name moments:** `ClipMarker(name, at)`, for example `"grab"` at 0.44 s and `"eat"` at 0.92 s in the bite.
- **The clip player announces clip events to the other layers**, the way paw landings reach every layer:
  - **started** (clip, start time);
  - **marker reached** (clip, name), fired once when playback passes it, even between frames;
  - **ended** (clip, cut short or not). It's cut short when a mode change or a restart removes it early.
- **Popcorn's motion layer uses these events** instead of the fractions:
  - the kernel appears at `"grab"` and goes at `"eat"`, or when the bite is cut short;
  - the heap shows one piece more until `"grab"`;
  - the refill swaps the heap at a `"bottom"` marker.

  The bucket's own drop curve stays a function of the refill's elapsed time, measured from its **started** event.
- **The brain doesn't change.** Markers are animation-side only.

### 5.3 The cat's own actions are events

- **When an activity starts, the brain passes `ActivityStarted(activity)` through the same door as every stimulus** (`receive`), within the same tick. Projections update facts before prop sources run. Rules, the key mirror and the activity engine ignore it today.
- **`ActivityStrategy.tick` goes back to read-only facts** (`facts: BrainFacts`); its `inout ActivityClock` stays. Strategies decide *when*; projections own *state*. **[call, from the builder check]**
  - **The rule covers parts that modules write:** strategies, conditions, rules and prop sources read facts; a module's state lives in its projection.
  - **Engine internals keep their writes:**
    - the activity engine and the brain's effects on `facts.activity`;
    - the key mirror's gaze target;
    - the attention budget;
    - mode lifecycles (`asleepSince`).

    Enforcing the rule there too would be a larger change with fixture risk, for no module-facing gain.
- **Popcorn's projection counts pieces and bites, and schedules the next snack, on `ActivityStarted`.**
  - Its jitter is deterministic per session, for example derived from the bite count and the session start, so popcorn never draws from the shared activity random stream.
  - **[call]** The exact jitter formula. It must keep the 8 → 25 s pace and the ±15 % spread that the existing tests pin.
- **Mode changes are not turned into events.** That isn't needed yet.

### 5.4 Modules, the builder, switches and options

**The module contract** (exact names left to the builder):

```swift
public protocol BehaviorModule: Sendable {
    var id: ModuleID { get }                 // stable, e.g. "popcorn"; also the settings key prefix
    var title: String { get }                // "Popcorn while watching videos" (localized)
    var summary: String { get }              // one line for Settings
    var switchable: Bool { get }             // false only for Core
    var enabledByDefault: Bool { get }
    var settings: [SettingSpec] { get }      // declared options (below)
    func register(into catalog: inout CatalogBuilder)
}
```

**The builder**
- `CatalogBuilder` collects every part a module registers, in any order:
  - modes with their entry rules (§5.6);
  - activities and gestures, which bring their own clips;
  - extra clips (for example, a mode's clip on entering);
  - projections, reaction rules and props;
  - animation layers, placed `before:` or `after:` a named layer.
- It tags each part with the module registering it.
- `build(modules:)` assembles the mode tree and the catalog, **validates once**, and reports every problem in one message.
- `BehaviorCatalog.standard` = build of `[Core, Sleep, IdleLife, Petting, Reactions, BreakReminders, Popcorn]`.
- `BehaviorCatalog.core` (phase 6) becomes the build of `[Core]` alone, or goes away. **[call]**
- **Order:** parts keep registration order, and the module list order is the global order. The builder must reproduce today's orders where they affect behavior:
  - the activity list order (which activity a random draw picks);
  - the projection order;
  - the reaction-rule order, which affects gesture order within a tick and attention-budget spending;
  - the animation layer order.

  The golden fixtures are the judge. If a grouping can't keep one of these orders, the builder records a ruling.
- **[call]** The existing `adding(…)` API and the immutable `BehaviorCatalog` may stay, as the output and for tests, or be replaced by the builder.

**Switches (enforced by the system, not by each module)**
- **Where it comes from:** the cat's config carries the module switches and option values (§5.5). A module that is off has:
  - its transitions skipped. If the cat is in one of its modes, the next winning transition takes it out. The core's fallback (`idle`, `Always`) guarantees there always is one.
  - its activities never picked: no candidate, as if their weights were zero;
  - its reaction rules silent;
  - its props gone, so they slide away.
- **Switches are filters on what starts, not cancellations.** Anything already in progress when a module turns off just finishes: a groom, a popcorn bite, the big-stretch clip. **[call, from the builder check]**
- **Projections keep running,** so facts stay current and turning a module back on resumes where it was.
- **The core's layers stay** (purr, zzz and so on). They have nothing to do when their module is off.
- **Cost when nothing is off:** none per tick beyond one empty-set check.
- **Core code that reads a module's switch today must read the switch** instead of `BrainConfig.reactionsEnabled` and friends:
  - "in the zone" (`CatBrain.swift:146`);
  - the delete spree (`KeyboardProjection.swift:25`);
  - the Return nod (`EnterTapRule.swift:10`).

  **[call]** Whether these pieces move into the Reactions module (preferred) or keep reading its switch.
- **Phase 6's `PopcornSwitchedOff` stimulus is removed.** The switch does its job. The app still sends `VideoPlayingChanged(on: false)` when popcorn turns off, so a stale session ends.

### 5.5 Options

- **A module declares its options** as `SettingSpec`s, each with:
  - a key, a title, an optional footnote, and a default;
  - a kind:
    - **toggle**;
    - **choice** (labelled values);
    - **slider** (range);
    - **time of day** (minutes from midnight);
  - an optional "shown only when option X is on".
- **The values reach the cat as part of its config** (`BrainConfig`), which already flows from the app to the brain. They're read typed: `facts.config.setting(Sleep.fallAsleepAfter)`, with typed keys that carry their default.
- **Today's config fields become views onto module options,** so the app and the golden scenarios keep working, and their default values don't change:

  | Today | Becomes |
  |---|---|
  | `sleepDelay` | Sleep › "Fall asleep after" |
  | `reactionsEnabled` | the Reactions switch |
  | `breakReminder` (interval, or nil when off) | the Break reminders switch + "Every" |
  | `mirroringPaused` | stays core |

  **[call]** Whether the old fields stay as computed accessors or callers migrate.
- **Options declared now, wired in phase 8:** bedtime on and its hours (the app computes bedtime today), purr on and volume (the app's synth), and Popcorn's switch for the app's video sensor.

### 5.6 Simplifications for module authors

1. **An activity or gesture owns its clip.**
   - One declaration: `Activity(name:, weight:, sleepyWeight:, wakes:, clip: ClipSpec)`. The duration comes from the clip; all nine activities' durations already equal their clips'.
   - Clip IDs derive from the name.
   - Mode lifecycle clips (`clipOnEnter`, `clipsClearedOnExit`, kneading) reference clip specs directly, or register them through the builder. **[call]**
   - The catalog collects clips automatically, so "unknown clip" errors can't happen.
2. **One `Prop` type** replaces `PropID` + `PropSource` + `PropSpec` + `PropDrawing` registration. It has:
   - an id;
   - "when shown, how full" (a pure function of facts, as today);
   - an **anchor**: scene, head, left paw or right paw;
   - how it's drawn.
   - A drawing may put parts on different anchors. Popcorn's bucket is on the scene; its held kernel is on the left paw, and the renderer moves it with the paw, which replaces `PropPose.held`.
   - The head anchor follows the head's transform. No real prop uses it in this phase; a test prop proves it, and headphones will use it.
3. **A mode is one declaration with its entry rules:** `ModeSpec(id:, parent:, traits:, entries: [Entry(when:, priority:, from: = [.cat])])`. Transitions are no longer listed separately.
4. **One-line conditions:** a named closure condition, for example `When("WatchingVideo") { facts, t in … }`. The decision trace prints the name. Struct conditions keep working.
5. **A module is a list of parts, in any order** (§5.4).

**[call]** Exact type and method names in this section.

### 5.7 Today's behaviors regrouped

| Module | Switchable | Contents (today's pieces) |
|---|---|---|
| **Core** | no | Engine. Senses: keyboard, pointer, system and requests projections. Branch modes: `cat`, `awake`, `attending`, `resting`. `idle` (fallback), `typing`, `dragged` + the landing gesture, `coveringEyes` (a privacy promise). The onboarding `wave` activity. All of today's standard animation layers. |
| **Sleep** | yes, on | `drowsy`, `asleep`, Nap Now (§5.1), the startle and gentle-wake gestures, the settle-to-sleep clip. Options: "Fall asleep after", "Bedtime" + hours. |
| **Idle life** | yes, on | lookAround, earTwitch, groom, stretch, yawn, tailCurl, sitShift, slowBlink (in today's order), and resting's spontaneous activities with eyes on the pointer. |
| **Petting** | yes, on | `petting`, kneading. Options: "Purr" (off), "Volume". |
| **Reactions to typing** | yes, on | Return nod, ears flat in a delete spree, "in the zone". |
| **Break reminders** | yes, **off** | `breakNudge` + the big-stretch clip. Option: "Every". |
| **Popcorn** | yes, on | As in phase 6. |

- Each module lives in `CatKit/Modules/<Name>/`. The core stays under `CatKit/Behavior/`, or moves to `Modules/Core/`. **[call]**
- **With Idle life off,** a resting cat sits still: no spontaneous activities, and eyes ahead.

  **[call]** The `resting` branch keeps `SpontaneousActivities` and pointer gaze in Core but reads Idle life's switch, or Idle life registers them as traits on `resting`. Choose whichever keeps the fixtures identical with less code.

### 5.8 Benchmark gate

- The scaled limit becomes **100 µs/frame**. At 60 fps that's about 0.6 % of one core, for 5× more behaviors than we expect to ship.
- The test's comment states the rationale.
- The measurement stays best of 10.

### 5.9 Tests (phase 7)

- **Golden fixtures byte-identical,** plus every existing test, adapted to the new API where needed.
- **Commands:**
  - Nap Now beats popcorn without popcorn knowing about naps;
  - a module's mode at `.command` with an existing priority is rejected.
- **Markers:**
  - a marker fires exactly once, including when a frame jumps past it;
  - a cut clip reports ended-cut;
  - popcorn's kernel follows the clip actually playing, and a bite cut short shows no kernel.
- **Own-action events:**
  - popcorn's counts change on `ActivityStarted`;
  - popcorn's strategy can't write facts (it compiles only with read-only facts);
  - an idle run after a video session picks the same activities as one without a session (no shared random stream).
- **Builder:**
  - parts registered in any order build the same catalog;
  - all problems are reported together;
  - two modules owning the same id are rejected.
- **Switches:**
  - with each module off, its moods don't start and a cat in one leaves;
  - its activities aren't picked, its rules are silent, and its props slide away;
  - turning a module back on resumes;
  - with every switch at its default, the fixtures don't change.
- **Options:**
  - typed reads return defaults;
  - the old config fields map onto them.
- **Props:**
  - a scene prop and a paw-anchored part render at their anchors;
  - a head-anchored test prop follows the head.
- **Authoring:** an `ExtensibilityTests` case adds a complete small module (a mood with an entry rule, an activity with its clip, a one-line condition, an option) in one file and shows it working. It replaces today's piecemeal extension tests where they overlap.

## 6. Design: phase 8, Settings (planned after phase 7 merges)

- **Settings › Behavior is generated** from the modules: one section per switchable module, in module order. Each section has:
  - the switch, with title and summary;
  - the module's options, rendered by kind, shown only while the switch is on (and their own "shown when");
  - the same grouped macOS form style as today.

  Sketch:

  ```
  ┌ Sleep                                   [on] ┐
  │ Fall asleep after               [2 minutes ▾] │
  │ Bedtime                                 [on] │
  │   Hours                  [23:00]  to  [06:00] │
  └ Dozes off when you're away; sleepier at bedtime.
  ┌ Idle life                               [on] ┐
  ┌ Petting                                 [on] ┐
  │ Purr                                   [off] │
  ┌ Reactions to typing                     [on] ┐
  ┌ Break reminders                        [off] ┐
  ┌ Popcorn while watching videos           [on] ┐
  ```

- **Values are stored under `catav.<module>.<key>`.** Existing stored values (`catav.sleepDelay`, `catav.reactionsEnabled`, `catav.breakRemindersEnabled`, `catav.breakInterval`, `catav.purrEnabled`, `catav.purrVolume`, `catav.bedtime*`, `catav.popcornWhileWatching`) are migrated once, so the user's choices carry over.
- **App wiring:**
  - the video sensor runs only while Popcorn is on;
  - Nap Now hides from the menu while Sleep is off;
  - the purr synth reads Petting's options;
  - bedtime reads Sleep's options.
- **Phase 8 gets its own plan,** and a short design addendum if needed.

## 7. Approaches (decided)

| Decision | Chosen | Rejected, and why |
|---|---|---|
| Nap Now vs. moods | A commands band; Nap Now gets its own transition | Transitions listing what blocks them: modules would still know each other. Keeping popcorn's `napAt` check: the same coupling. |
| Animation timing | Clip markers announced to layers | The brain scheduling sub-steps: the brain would know animation timing. Hand-copied fractions: the bug. |
| Strategy state | The cat's own actions as events to projections; read-only strategies | A per-mode memory slot: the bucket's fill must be visible to props and conditions, so state would split in two places. Write access by convention: unenforced. |
| Registration | A builder that validates once | Skipping checks on intermediate catalogs: the final check is easy to forget. |
| Switch granularity | By feature (user: "A") | Per item (30+ switches). |
| Enforcing "off" | The system, by ownership | Rebuilding the cat on change: it would lose its mood and state. Each module checking its own flag: forgettable. |
| Options | Declared per module, and Settings generated from them (phase 8) | Hand-written sections: every feature would edit the app. |
| Benchmark | A 100 µs limit, justified by energy | Optimizing the 500 synthetic rules: work without a user-visible benefit. |
| Built-in behaviors | Regrouped into module folders | Membership lists over today's folders: a feature's parts would stay scattered. |

## 8. Left to the builder

- Exact type, method and file names in §5.4–§5.6.
- How clip events reach layers: a hook like `pawLanded`, or events in `AnimationContext`.
- Popcorn's jitter formula (§5.3).
- How the builder reproduces today's orders (§5.4).
- Where the core lives (§5.7), and how `resting`'s idle life is switched.
- Whether `BrainConfig`'s old fields stay as accessors.
- Task split. Suggested order:
  1. commands band;
  2. markers;
  3. own-action events;
  4. builder and module contract;
  5. simplifications;
  6. regroup into modules;
  7. switches and options;
  8. benchmark and docs.

  The golden fixtures must stay byte-identical at every commit.
