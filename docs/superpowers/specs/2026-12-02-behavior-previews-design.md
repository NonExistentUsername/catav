# Catav: behavior previews in Settings (design)

*Status: draft for the user's approval · 2026-12-02. The user's words: "We need to add play buttons to actions that require to go into specific state, so user can see what it is." Where it plays: "in settings". On the rest: "go with your picks". Everything marked **[call]** is Claude's.*

## 1. Intent

Most of what the cat does only happens in a particular situation: after 90 s away, after 45 minutes of typing, while a video plays, on December 31 at midnight. Someone reading Settings › Behavior can't see what "Routines while you're away" or "New Year" look like without waiting for that moment. A ▶ beside each such feature plays it on demand, in a small live cat inside Settings, so the person can decide whether they want it and how to set it.

## 2. Goals, non-goals, anti-goals

**Goals**
- Every feature in Settings › Behavior that has a situational behavior gets a ▶ that shows it, with the waits skipped.
- The preview uses the person's own cat (fur, eyes, accessory, keyboard finish, keyboard layout) and their current options for that feature, so trying garland colors or a backlight level is a matter of changing the option and watching the preview change.
- A feature declares its own previews in its module. Settings builds the ▶ from them with no per-feature UI code, the same way it builds the options today. A future feature gets a preview by declaring one.

**Non-goals**
- Previews on the desktop cat (the user chose Settings).
- Previews for what's always visible: the Cat tab already has a live preview of the look.
- Recording or sharing a preview.

**Anti-goals** (failure even if it works)
- **Touching the real cat:** a preview never changes the desktop cat's state, timers or cooldowns (routine cooldowns, the dozing clock, the snow on its ears), and the real senses (date, idle time, video, keys, pointer, backlight) never reach the preview.
- **Privacy:** the preview types only scripted text; nothing the person types reaches it.
- **Energy:** nothing runs while no preview is open.
- **Changing existing behavior:** the golden fixtures stay byte-identical; the desktop cat behaves exactly as before.
- **Per-feature Settings code:** adding a preview must not mean editing `SettingsView.swift`.

## 3. Approaches

**Where it plays** (the user picked A):
- **A. In Settings (chosen).** ▶ opens a sandboxed live cat inside Settings. Safe for every feature, including the date-bound ones, because the sandbox has its own brain and senses nothing real. Smaller than the desktop cat and not in its corner.
- **B. On the desktop cat.** More real, but the app re-sends the real date, idle time and video state every second, so a demo would have to pause those senses and restore the cat's timers afterwards; Settings may also cover the cat.

**How previews are defined** (Claude's pick, approved with "go with your picks"):
- **Modules declare them (chosen).** Each module lists its previews in CatKit next to its options; Settings and `catsnap` read them from the catalog. New features get previews without UI changes, and a catalog-wide test holds every preview to what it promises.
- **A hand-written list in Settings.** Quicker today, but every feature needs Settings edits, and it would repeat the scene scripts `catsnap` already has.

## 4. What the person sees

```
 Routines while you're away                          ▶  [●]
 Eats, washes and visits the litter box between naps.
 ┌──────────────────────────────────────────────────────┐
 │                                                      │
 │               (live cat, ~320 pt wide)               │
 │                                                      │
 │        [ Eats | Washes | Litter box ]          ↻  ✕  │
 │  When you've been away a while, between naps.        │
 └──────────────────────────────────────────────────────┘
   How often                                  Sometimes ▾
   Eats                                               [●]
   Washes                                             [●]
   Visits the litter box                              [●]
```

- **One ▶ per feature [call]**, on the feature's title row, before its switch, for every feature that declares previews. One button per feature rather than one per option: the placement stays the same everywhere, and Idle life's eight actions don't crowd the form.
- **The ▶ shows even when the feature is off [call]**, so the person can see a feature before turning it on. The sandbox turns the feature on for the preview.
- **A stage that opens inside the feature's section [call]**, between the title row and the options, instead of a popover. A popover closes on any click outside it and would cover the options below, so you couldn't change an option and watch the result; the stage leaves the options visible and usable.
  - The live cat on the soft stage the Cat tab uses (`PreviewStage`), about 320 pt wide.
  - The feature's scenes: a segmented control for up to four, a menu for more (Idle life). The first scene plays when the stage opens; choosing another plays it.
  - One line on when it happens in real life.
  - ↻ replays the scene from the start; ✕ (or ▶ again) closes the stage. One stage is open at a time: opening another feature's closes the first. Leaving the Behavior tab or closing Settings closes it too.
  - **Options apply at once [call]:** while the stage is open, changing one of the feature's options updates the preview cat immediately, without restarting the scene (garland colors change on the running garland, the backlight follows the slider). ↻ is for seeing the scene again from the start.
- **A scene plays once** and the cat then carries on as itself in that situation (e.g. it keeps watching the video). Scenes of something lasting (the garland, the backlight) simply keep running.
- **Sound [call]:** the petting preview purrs, at the person's volume, when "Purr when petted" is on, with its own purr player that exists only while the stage is open, so the Volume slider can be tried there.
- **Accessibility:** ▶ is labelled "Preview <feature>"; the stage's controls are standard.

## 5. The previews

What each feature shows and how the sandbox stages it. "Their options" means the person's current options for that feature; anything a scene must have on to show itself is forced on in the sandbox only. **[call]** for all staging; exact times are the builder's.

**One feature at a time [call].** The sandbox cat wears the person's look (fur, eyes, accessory, keyboard finish, layout) but runs only the core cat and the feature being previewed; every other feature is off there. Otherwise other features would take over the scene: with Routines on (the default), a cat left alone for 90 s starts a meal or a nap in the middle of "Falls asleep", and during the snow shake's 10-minute skip it would nap. It also keeps each preview about its own feature: a Santa hat set to "Always" doesn't show up in every preview.

| Feature | Scene | Staged by | When it happens (caption) |
|---|---|---|---|
| Sleep | Falls asleep | no input; skip to just before drowsy | When you've been away for the "Fall asleep after" time |
| | Wakes with a start | asleep, then a key | A sleeping cat jumps when you type |
| Routines | Eats · Washes · Litter box | plays `eatMeal` / `wash` / `litterTrip` (with the bowl and the puffs) | When you've been away a while; between naps |
| Idle life | Stretch · Yawn · Groom · Slow blink · Look around · Ear twitch · Tail curl · Shifts position | plays the activity | Now and then while you're away |
| Petting | Being stroked | scripted pointer strokes over the head | Move the pointer back and forth over its head |
| Reactions | In the zone · Delete spree · Enter tap | fast steady typing; a run of deletes; a short word and Return | While you type |
| Dozing | Nods off at the keys · Caught napping | "after" shortened, steady typing, skip ahead; then a pause in typing | After a long stretch of typing |
| Break reminders | The nudge | "every" shortened, steady typing | After the "Every" time of typing without a break |
| Popcorn | Popcorn · Winter tea | a video starts (tea: a December date and Snack forced to tea) | While a video plays |
| Headphones | Puts them on | headphones on, then off | When you wear headphones |
| Keyboard backlight | The glow | Custom: their level; Sync: a slow sweep from dim to bright; Off: full (caption says it's off); keys typed | Always, at the level you chose |
| Christmas | Hat and snow · Snow shake | Dec 24; "Always" and a 10-minute skip for the shake | Around Christmas (per "When") |
| New Year | Garland and scarf · Fireworks · Midnight | Dec 28 with their colors and light mode; Dec 31 evening just before a burst; Dec 31 23:59:46 (countdown, finale, sparkler) | Around New Year; fireworks and midnight on Dec 31 |

"In the zone" is added to the approved list **[call]**: it is one of the two things Reactions' own summary names.

## 6. How it's built [call]

**CatKit**
- **`Preview`**: a scene a module declares.
  - id (unique in the module) and title, and the "when" caption.
  - Its setup: changes to the brain config on top of the person's options (the module forced on, a shortened delay, a forced option).
  - A skip: how many simulated seconds run, unrendered, before it's shown (the dozing stretch, the snow-shake's 10 minutes). At most 15 simulated minutes.
  - Its steps at times after the start: send a stimulus (a date, a video, headphones, a backlight level, Nap Now), play an activity, type text at a rate, press a key, stroke with the pointer.
  - What it shows, for the test: a mode, or an activity, the cat reaches within the scene.
- **`BehaviorModule.previews: [Preview]`**, empty by default; the catalog checks ids are unique and serves a module's previews.
- **Skipping ahead on a live view.** A live `CatView` gains a time offset, so it can run a span of brain time fast (stepped, not shown) and then carry on in real time. This is the one engine change outside the preview types.
- **A player** that drives a `CatView` through a preview: applies the setup, runs the skip, then fires the steps at their times as the view runs. The same player drives `catsnap`.

**Isolation.** The preview's `CatView` is created when the stage opens and released when it closes. It has its own brain, is never registered with `AppModel` (so no real key, pointer, date, idle, video, headphones or backlight report reaches it), ignores the real pointer (`tracksPointer = false`), and gets only the preview's scripted steps. The desktop cat is untouched.

**The same cat the test sees.** A live `CatView` picks a random seed today; the preview's view takes a fixed seed instead (a new optional seed on `CatView`), and runs only core plus the feature, so what the person sees is what the catalog-wide test checked.

**Options while open.** The stage watches the feature's options: on a change it sets the view's config again (the person's options with the scene's setup on top) without restarting.

**Settings.** `BehaviorSettings` shows ▶ for every module with previews, and opens one generic stage view inside that module's section. No per-feature code.

**`catsnap`.** `catsnap --scenario preview:<module>.<id>` renders any preview: 12 frames over its length. The existing hand-written scenes stay as they are; their capture times are hand-picked.

**Docs.** The README's "Adding a behavior" gains a line on declaring previews.

## 7. Tests

- **The contract, catalog-wide:** every preview of every standard module, run headless on a manual clock with default options and the preview's fixed seed, at both 30 and 60 fps (a live display's frame times vary), reaches what it says it shows within its skip and length. A new feature's previews are held to this with no new test.
- **Options while open:** changing an option on a running preview updates the cat without restarting the scene (the scene's time keeps running).
- **Unique ids**, and the skip cap.
- **Isolation:** a preview's view starts from a fresh brain; playing a routine preview leaves a separate real cat's routine cooldowns untouched.
- **Skipping ahead** keeps the brain's time and the view's in step (a skip of N seconds advances the brain by N).
- **Settings:** the UI snapshot (`-CatavSnapshotUI`) shows ▶ on the features with previews and none on the others.
- **Golden fixtures** unchanged.

## 8. Constraints

- Swift 6, XcodeGen, Swift Testing; `make test`, `make build`, `make bench` stay green.
- No networking; nothing typed stored, logged or sent.
- Copy in the app's voice (short, plain, sentence case), localizable.

## 9. Left to the builder

The exact timings and skips of each scene, the popover's size and spacing, the caption wording within the voice above, the encoding of steps, and how the player and the view share time.
