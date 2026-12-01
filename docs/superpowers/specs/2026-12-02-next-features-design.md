# Catav: the engine for what's next, New Year details, dozing while typing, keyboard backlight, idle routines (design)

*Status: pre-approved by the user · 2026-12-02. Their words: "Continue thru other features as well. Make sure our system designed to flawlesly add each of them. I will be away from next 8 hours, so I approve in advance all your work for all listed features in a separate one single big branch. Your goal to make it work and production ready in this separate branch, I will review it and let you know if we can merge it to main. Add also leftovers that you mentioned. Take your time. We need to get high quality features." Everything below marked **[call]** is Claude's; the user reviews the branch before it merges.*

The features, in the user's words (2026-12-01):
- "Add keyboard backlight support, which will be in sync with real mac keyboard backlight brightness, or turned off or customizable."
- "If there is no activity, instead of tiring and go sleep, there is list of different activities [the cat] can do: sleep, eat, go poop, wash himself."
- "When [the cat] is typing for a long time, he can be tired and fall asleep hitting keyboard but keep typing with his paws."
- New Year: see `2026-12-01-seasons-design.md` (approved); §3 below records the builder's calls.

## 1. Goals, non-goals, anti-goals

**Goals**
- The three features and New Year, each a module: a folder under `CatKit/Modules/` with one `BehaviorModule`, its own switch and options in Settings › Behavior, and nothing outside its folder but what the engine offers every module.
- Engine first: every capability a feature needs that another feature could use too goes into the engine as a general mechanism, with its own tests, before the feature that first needs it (§2).

**Non-goals**
- Eyes following the mouse (the user: "Keep it as today, skip #1").
- Sounds for the new behaviors.

**Anti-goals** (failure even if it works)
- **Privacy:** nothing typed is stored, logged or sent; new stimuli carry numbers only (`stimuliCarryNoText` covers them); no networking.
- **Neediness:** the cat's own gestures stay ambient (rate-limited, never while typing); routines never interrupt the person; the backlight never flickers.
- **Energy:** no new polling except the backlight level (1 Hz, only while Sync is chosen and the feature is on); everything animates only while the cat is visible, at the mood's frame rate; `make bench` and `make energy` stay within budget (+1 pp of a core at most per feature).
- **Changing existing behavior:** the golden fixtures stay byte-identical. Routines can't start before 90 s of idleness (every golden scenario is shorter or sleeps first); dozing needs 20+ minutes of typing; New Year needs a date or "Always".
- **Amateur art:** everything in the "Ink" language (value separation, soft gradients, light from the upper left), checked in `catsnap` renders at several sizes and on light and dark desktops.

## 2. Engine additions [call]

Each is small, general, tested on its own, and named in the README's "Adding a behavior".

1. **Props see the keyboard.** A prop's drawing is made from a `PropScene` (the layout, the keyboard geometry, the keyboard's outline `keyboardBase`, and each key's rect), not the layout alone. When the keyboard layout changes (ANSI/ISO/JIS), the renderer drops its prop drawings and makes them again on the next frame. *Garlands, the countdown and the backlight's glow need it.*
2. **A prop's look can vary.** `PropState`/`PropPose` gain `variant: Int` ("which look": a color set and light mode), from the prop's new `variant(_ facts:)` (default 0). *Garland colors and light modes.*
3. **A neck anchor that stands in for the theme's accessory.** `PropAnchor.neck` draws in the body group above the theme's neck accessory (moving with the body). While any neck part is visible, the theme's own scarf or bow tie is hidden. *The holiday scarf.*
4. **Props can light the keyboard.** A prop drawing may return `KeyboardLighting` each frame: a backlight level (0…1) and keys lit in a color. The renderer combines them (the brightest backlight; lit keys merged) and draws the backlight as glowing legends with a soft light between the keycaps, and a lit key like a pressed key in its color. Real presses still show. *The keyboard backlight and the New Year countdown.*
5. **Wake calls.** `BrainFacts.wakeCalls` is a set of module ids that want the cat up. A sleeping cat stays asleep only while Nap Now is in force or no module calls. A module's projection adds its id while it needs the cat (and only while the module is on) and removes it after. *Routines between naps, the New Year countdown.*
6. **Ducking behind the keyboard.** A pose channel `duck` (0…1, also a clip channel) lowers the whole cat by up to 64 units; while it's above 0, the head and arms are cut off at the keyboard's top edge, so the cat disappears behind the keyboard. *The litter-box trip; any later hide-and-seek.*
7. **Options shown for one choice.** A setting can be shown only while a choice option has a given value (`shownWhen: (key, equals: value)`). *The backlight's Brightness slider, shown for Custom.*
8. **The calendar keeps time between reports.** `CalendarDay` remembers the brain time of its last report, so `secondsIntoDay(at: t)` runs smoothly between the 0.5 s reports. *Fireworks and the countdown, to the second.*

## 3. New Year: the builder's calls [call]

The approved behavior is in the seasons design §2 and §4; the art draft (`build/newyear/board.png`) is pre-approved. Decided here:
- **Props:** `garland` (on the keyboard: the wire around the keyboard's outline, bulbs about every 7 units, variant = colors × modes), `holidayScarf` (neck), `fireworks` (bursts behind the cat; confetti in front at the finale), `countdown` (lights keys, no layers), `sparkler` (right paw, while the cat holds it).
- **Light modes** (the classic 8-function controller), as brightness per bulb from the clock, each 0.15…1:
  - Steady: all on.
  - Twinkle: each bulb dips briefly at its own random moments.
  - Slow fade: all breathe together over 4 s.
  - Chase: one in three on, stepping every 0.3 s.
  - In waves: a soft brightness wave runs along the string every 3 s.
  - Alternating flash: odd and even bulbs swap every 0.6 s.
  - Random sparkle: about one bulb in eight flashes bright for 0.12 s, the rest at 0.55.
  - Combination: cycles through the seven every 30 s.
- **Color sets:**
  - Classic multicolor: red, green, blue, amber, pink.
  - Warm white.
  - Cool white.
  - Red & green.
  - Blue & silver.
  - Gold.
- **Fireworks schedule** (pure function of the local time, seeded by the date):
  - From 18:00, a burst every 45–90 s, alternating sides of the cat.
  - From 23:59:30, more often (every 8–12 s).
  - At 00:00:00, a finale: 12 bursts over 10 s, confetti for 15 s.
  - After that, a burst every 60–120 s until 00:30.
  - Each burst blooms in 0.5 s, droops and fades by 2.2 s.
- **The cat glances up at a burst:** an ambient gesture (rate-limited, never while typing), at most one per burst.
- **The `newYearsEve` mood (23:59:30–00:01):**
  - Awake, looking out at the person with bright eyes; the calm frame rate.
  - Priority `.rest + 80`: above sleep and routines, below typing; it wakes a sleeping cat through a wake call, but never against Nap Now.
- **The countdown and the sparkler:**
  - 23:59:50 lights `0`, 23:59:51 `9` … 23:59:59 `1`, each white-gold for its second.
  - At 00:00:00 the cat holds up a sparkler for 10 s (an activity the mood starts; the sparkler prop shows while it plays).
- **"Always":** the scarf and garland every day; fireworks every evening 18:00–00:30 with the finale every midnight.

## 4. Dozing while typing

**Behavior**
- After a long stretch of typing (gaps under 2 minutes don't break it), the cat starts nodding off while typing along with you. Its lids grow heavy, its head sinks, its eyes close, and it slowly bobs, with a small Zzz. Its paws keep typing every key exactly as before.
- After 20–40 s of dozing it jerks awake: wide eyes, ears up, a quick shake of the head. It types attentively for 1–3 minutes, then nods off again.
- If you stop typing while it dozes, it wakes with the same little start ("caught napping"), then goes on as usual.
- At bedtime it nods off after half the stretch.

**Settings ("Dozing off while typing")**
- The switch is on by default.
- "Nods off after": 20 min · 45 min (default) · 90 min of typing. **[call]**

**Design**
- A projection keeps the stretch (`TypingStretch`: its start and last key, from `KeyInput` key-downs) and the doze cycle (`Doze`: dozing until / alert until, decided from the stretch and the clock, with timings from a seeded generator so runs are repeatable).
- A child mode of typing, `dozingAtKeys` (entry `.work + 10`, from typing only):
  - It inherits typing's paw mirroring.
  - It sets the pose (lids closed, head down 6, ears relaxed), slow breathing, the Zzz after 2 s, no blinks.
  - Its status is "Typing in its sleep".
  - On leaving it plays the `caughtNapping` gesture.
- A small module layer adds the slow head bob (a 3 s sway of the head's height, deeper every few cycles) while in the mode.

## 5. Keyboard backlight

**Behavior**
- The cat's keyboard can be backlit like a MacBook's: the legends glow soft white and a faint light spills between the keys.
- **Sync with this Mac (default):** it follows your Mac's keyboard backlight live. That includes the Mac dimming it when you're idle and turning it off in bright light. The level is shown on a gentle curve, so the Mac's lowest levels still read on the small keyboard. **[call]**
- **Off:** no backlight.
- **Custom:** a Brightness slider (10–100%).
- On a Mac without a backlit keyboard, or if macOS stops reporting it, Sync shows no backlight. Settings says Sync needs a Mac with a backlit keyboard.

**Design**
- The app reads the level about once a second, and only while the feature is on and set to Sync. It uses CoreBrightness's `KeyboardBrightnessClient`, a private framework (checked on this Mac: `copyKeyboardBacklightIDs`, `brightnessForKeyboard:`, `isBacklightDimmedOnKeyboard:`, `isBacklightSuppressedOnKeyboard:`).
  - The reader is loaded dynamically and fails soft: if anything is missing it reports "no backlight".
  - It sends `KeyboardBacklightChanged(level: Double?)` (nil for "none") only when the level changes by more than 1%.
- A `KeyboardBacklight` prop's fill is the level to show; it reports nothing for Off, or for Sync with no level. Its drawing returns the lighting (engine §2.4). The backlight fades in and out with the prop's pop-in and leave, and follows level changes smoothly over 0.4 s.

## 6. Idle routines

**Behavior**
- When you've been away a while, the cat doesn't only get drowsy and nap. It lives its day:
  - **Eat:** a small ceramic food bowl appears on the keyboard's top edge. The cat sets its paws wide, lowers its head into the bowl and munches. Its head bobs, a few kibbles hop, and it pauses to chew and glance up, then licks its lips. The bowl slides away. About 30 s.
  - **Wash:** a thorough wash, not the short groom. It licks the right paw, wipes its face and over the ear, does the left side, licks its chest, then gives a contented slow blink. About 24 s.
  - **Litter box:** it glances left and right, then hops down out of sight behind the keyboard; only the ear tips show for a moment. A few puffs of litter fly up from behind the keyboard, scratch, scratch. It pops back up looking proud and relieved. About 16 s.
  - **Nap:** as today.
- **When:**
  - From 90 s of idleness (and not before the drowsy delay), when the cat is resting or drowsy, it picks: a nap (the normal sleep path) or a routine.
  - After a routine it rests 30–90 s and picks again, with naps more likely each time.
  - While asleep, after a nap of 15–30 minutes, it may wake on its own (a wake call) for a routine, then usually naps again.
  - At bedtime, routines are rare.
  - Each routine cools down: eat at most every 2 hours, the litter box every 3, washing every 30 minutes.
  - Nap Now is never interrupted.
- When you come back, the routine ends at once: typing, petting or the pointer wake it as today. The bowl slides away, and a hidden cat pops back up.

**Settings ("Routines while you're away")**
- The switch is on by default.
- "How often": Rarely · Sometimes (default) · Often. **[call]**
- Toggles, each on by default: "Eats", "Washes", "Visits the litter box".

**Design**
- A projection keeps a `Routines` fact: the routine due or playing, the last time of each, the next pick time, and the nap-wake time. It uses a generator seeded from the brain time so runs are repeatable, and it raises a wake call when a routine is due while the cat sleeps.
- A mode `routine` (parent `resting`, entry `.rest + 20` while a routine is due) starts that routine's activity at once; activity weights are 0, so they play only here.
- Props:
  - `foodBowl`: on the keyboard's top edge, drawn in front of the head; its fill is the kibble left.
  - `litterPuffs`: sand puffs rising from behind the keyboard, timed with the clip.
- The litter box uses the duck channel (engine §2.6).

## 7. Settings summary (generated in Settings › Behavior)

| Feature | Option | Kind and values (default first) |
|---|---|---|
| Dozing off while typing | Nods off after | choice: 45 min · 20 min · 90 min |
| Keyboard backlight | Backlight | choice: Sync with this Mac · Off · Custom |
| Keyboard backlight | Brightness | slider 10–100 %, shown for Custom |
| Routines while you're away | How often | choice: Sometimes · Rarely · Often |
| Routines while you're away | Eats / Washes / Visits the litter box | toggles, on |
| New Year | When · Garlands · Garland colors · Light mode · Holiday scarf · Fireworks | as in the seasons design §4 |

## 8. Approaches (decided)

| Decision | Chosen | Rejected |
|---|---|---|
| Lighting keys (backlight, countdown) | Props return lighting; the renderer draws it | A renderer setting per feature (each feature edits the renderer); new pose fields per feature |
| Waking a sleeping cat for a routine or the countdown | Wake calls the Sleep module honours | Priorities above "stays asleep" (850): would also beat Nap Now's band logic and tangle the bands |
| Routines | A mode that plays activities, like popcorn | A separate scheduler outside the brain (untestable, not traced) |
| The litter box | Ducking behind the keyboard | Walking off-screen (outside the corner, against the user's "A") |
| Backlight level | CoreBrightness, dynamically, fails soft | IOKit `AppleLMUController` (gone on Apple silicon); ambient light only (not what the user asked) |

## 9. Tests

- **Engine:**
  - A prop drawing gets the keyboard outline, and is remade after a layout change.
  - Variants reach the drawing.
  - A neck part hides the theme scarf, which comes back after.
  - A lighting prop lights keys and the backlight, and both clear when it leaves.
  - Wake calls wake a sleeping cat, but not against Nap Now.
  - Duck hides the head and arms behind the keyboard.
  - `shownWhen` works for a choice value.
  - The calendar runs between reports.
- **New Year:** as in the seasons design §8, plus each light mode's brightness pattern (Steady constant; Chase moves one step per 0.3 s; Combination changes every 30 s).
- **Dozing:**
  - No doze before the stretch, a doze after it, the doze cycle, and caught napping when typing stops.
  - The paws keep mirroring while it dozes.
  - Bedtime halves the stretch.
- **Backlight:**
  - Each mode.
  - A missing level means none.
  - Dimmed or suppressed means 0.
  - The level change threshold.
  - The lighting reaches the renderer.
- **Routines:**
  - None before 90 s.
  - A routine plays and ends.
  - Cooldowns and toggles are honoured.
  - It wakes between naps, but not against Nap Now.
  - Typing ends a routine at once.
  - The bowl and puffs show and leave.
  - Duck is 0 again after the litter box.
- **Throughout:** the golden fixtures are unchanged, `make bench` passes, `make energy` is recorded, and the Settings snapshots are checked.
