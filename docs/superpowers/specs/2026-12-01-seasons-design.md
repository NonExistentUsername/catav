# Catav: winter tea, Christmas and New Year (design)

*Status: behavior approved by the user · 2026-12-01; builder check done (three calls added, marked "from the builder check"). Their words: "Santa hat and snow at Christmas, fireworks on New Year, can be disabled or force-enabled for larger time window … as much creativity as possible … new year scarf and garlands around keyboard (customizable of course, with real-life replication of different color patterns and lightnings)"; "Let's do A" (everything stays in the cat's corner); "Yes, go with your picks". Items marked **[call]** are Claude's.*

## 1. Intent

The cat celebrates the season with the person, tied to real dates and back every year, without ever getting in the way. Three deliveries share one foundation, built in date order so each arrives before it's needed:
1. **Winter tea:** now (it's winter).
2. **Christmas:** before Dec 20.
3. **New Year:** before Dec 27.

## 2. Behavior (approved)

**Everything stays in the cat's corner** (the user's "A"). Nothing is drawn outside the cat's panel; snow and fireworks live in the canvas around the cat.

**Winter tea** (an option on the Popcorn feature)
- While a video plays in winter, the cat has a steaming mug instead of the popcorn bucket.
- Same viewing session and pace as popcorn: sips instead of bites, and a refill when the mug is empty.
- **Art, signed off by the user ("looks great"):**
  - a cream ceramic mug with a deep red band and a white snowflake; the band follows the cylinder's curve, after the user's note;
  - amber tea, which sinks as it runs low;
  - three soft steam wisps;
  - it stands where the popcorn bucket stands (x ≈ 45), clear of the cat, after the user's note.

  The draft is `CatKit/Render/TeaSpike.swift` (uncommitted), with renders in `build/tea/`.
- **Motion [call]:**
  - **Sip:** the left paw lifts the mug to the mouth, a sip with eyes closed, a steam puff, then the mug goes back down.
  - **Refill:** the mug dips behind the keyboard and pops back up full, like the bucket.

**Christmas** (a feature module)
- The cat wears a Santa hat, and gentle snow falls around it.
- **[call] Extras:**
  - snow slowly settles on the keyboard's top edge and the cat's ears;
  - now and then (rate-limited like other ambient gestures, never while typing) the cat shakes it off.
- **With headphones:** the hat sits on top and the band tucks under its fur trim. **[call]**
- **Art, signed off by the user ("oh, got it, continue pls", after the renders):**
  - a red Santa hat on top of the head, its tip flopping right with a pom-pom, and a soft arched fur brim; the ear tips poke out on both sides;
  - flakes in two depths with a faint cool rim (far ones behind the cat, a few near ones in front);
  - a drift along the keyboard's top edge, under the paws;
  - caps on the ear tips.

  The draft is `CatKit/Render/ChristmasSpike.swift` (uncommitted), with renders in `build/xmas/`.

**New Year** (a feature module)
- **Garlands** around the keyboard, imitating real light strings: the person picks a color set and a light mode (§4).
- **A knitted holiday scarf** (red, green and white with snowflakes). While shown, it stands in for the theme's scarf or bow tie. **[call]** The pattern.
- **Fireworks** in the canvas sky around the cat (the empty space beside and above it):
  - from 18:00 on December 31, small bursts now and then (about one a minute), and the cat glances up at each **[call]**;
  - in the last 10 seconds before midnight, the keyboard's number row lights the countdown 0, 9, 8 … 1, one key per second **[call]**;
  - at midnight, a finale (several bursts and falling confetti) while the cat holds up a sparkler for about 10 s **[call]**;
  - after midnight, occasional bursts until 00:30 on January 1 **[call]**.
- **Midnight with a sleeping cat** **[call, from the builder check]**:
  - a short `newYearsEve` mood from 23:59:30 to 00:01 gently wakes the cat for the countdown and finale, then lets it doze again;
  - it ranks above sleep and below commands, so Nap Now keeps the cat asleep;
  - it uses the calm frame rate, so the finale is smooth;
  - under "Always", this happens every night, as the person chose.
- **While the person types** **[call, from the builder check]**:
  - the fireworks, countdown and finale are scenery and always play; only the cat's own glances and sparkler wait (they're ambient gestures);
  - the countdown keys glow white-gold, distinct from the eye-colored glow of real key presses, so the two never blur together.

**Dates (the "Auto" windows) [call]**
- **Christmas:** Dec 20–26.
- **New Year:** scarf and garlands Dec 27 – Jan 7; fireworks on Dec 31 from 18:00 to 00:30.
- **Tea:** meteorological winter. That's Dec–Feb in the northern hemisphere and Jun–Aug in the southern, judged from the Mac's region setting (a short list of southern regions).
- **Holiday season** (the "force on for a longer window" choice): Dec 1 – Jan 15, the same in both hemispheres.
- All dates use the Mac's local date and time.

## 3. Goals, non-goals, anti-goals

**Goals**
- The behavior above.
- Every piece can be turned off or forced on (§4), and its art is signed off by the user before building.

**Non-goals**
- Whole-screen effects (the user chose A).
- Other holidays. The calendar fact makes them easy later.
- Changing popcorn itself.

**Anti-goals**
- **Distraction:** snow is gentle and sparse; fireworks are small, and frequent only around midnight; no motion is triggered while the person types (gestures are ambient).
- **Energy drain:**
  - effects animate only while the cat is visible, at the current mood's frame rate (snow drifts slowly enough to read at the sleeping 10 fps);
  - nothing new is polled;
  - the Release benchmark still passes.
  - **Budget** **[call, from the builder check]**: snow and garlands together add at most about one percentage point of CPU over the README's idle and asleep figures. Snow is drawn as one batched shape per depth (not a layer per flake), and garland bulbs as a few batched shapes per color.
  - Each delivery measures this in Activity Monitor and records it in the README.
- **Amateur art:** everything matches the "Ink" visual language (value separation, soft gradients, light from the upper left) and is signed off.
- **Changing existing behavior:** golden fixtures stay byte-identical. No scenario sends dates; with an unknown date, everything seasonal is off and the snack is popcorn.

## 4. Settings (generated in Settings › Behavior)

| Feature | Option | Kind and values (default first) |
|---|---|---|
| Popcorn | Snack | choice: Auto (tea in winter) · Popcorn · Tea |
| Christmas | When | choice: Around Christmas · Holiday season · Always |
| Christmas | Santa hat | toggle, on |
| Christmas | Snow | toggle, on |
| New Year | When | choice: Around New Year · Holiday season · Always |
| New Year | Garlands | toggle, on |
| New Year | Garland colors | choice: Classic multicolor · Warm white · Cool white · Red & green · Blue & silver · Gold (shown while Garlands is on) |
| New Year | Light mode | choice: Combination (cycles through all) · Steady · Twinkle · Slow fade · Chase · In waves · Alternating flash · Random sparkle (shown while Garlands is on) |
| New Year | Holiday scarf | toggle, on |
| New Year | Fireworks | toggle, on |

- Each feature's switch is its Off. "Always" also makes the fireworks evening happen every evening at the same hours, so it can be seen and tested. **[call]**
- The light modes follow the classic 8-function light-string controller. Combination cycles through the others every 30 s or so. **[call]**

## 5. Approaches (decided)

| Decision | Chosen | Rejected |
|---|---|---|
| Where effects happen | Only in the cat's corner (user: A) | A whole-screen midnight show; whole-screen snow |
| Snow, fireworks, garland lights | Our own lightweight particle drawing: predictable from time, renders in `catsnap` for sign-off, testable, and pauses with the cat | Core Animation's emitter layers: can't be rendered offscreen for checking, and run continuously |
| Tea | A "Snack" option on Popcorn | A separate Winter module swapping Popcorn's parts: needs a variants engine nothing else uses |
| Season controls | Two feature modules, Christmas and New Year, each with a "When" option and per-item toggles | One switch per item, each with its own dates: clutters Settings |

## 6. Engine additions (small, shared)

1. **Calendar fact (Core).**
   - The app sends a `LocalTime` stimulus each activity poll (0.5 s), carrying only numbers: month, day, seconds into the day, and whether the region is southern.
   - A Core projection keeps a `Calendar` fact with helpers: `isWinter`, `within(month/day range)`, and `secondsToMidnightOn(month:day:)`.
   - An unknown date (no stimulus yet) means nothing seasonal.
2. **Props know the keyboard and the time.** A prop's drawing gets:
   - the keyboard's outline (`CatLayout.keyboardBase(geometry)`), at creation and when the keyboard layout changes;
   - an animation clock (seconds) in `PropPose`, so lights, snow and fireworks animate from time.
3. **A neck anchor that stands in for the theme's accessory.**
   - `PropAnchor.neck` follows the body like the theme's scarf.
   - A part can claim the neck slot; while it's shown, the renderer hides the theme's own neck accessory (scarf or bow tie).
   - The Santa hat sits on the existing head anchor, above head accessories.
4. **Lighting keys from a module.** A module's animation layer may mark keys to glow in a given color (the countdown's white-gold). The renderer draws them like a pressed key, in that color.

## 7. Design per delivery

**Delivery 1: winter tea**
- Popcorn gains `Snack` (Auto / Popcorn / Tea) and a `TeaMug` prop shown instead of the bucket, under the same conditions.
- New activities `sipTea` and `refillTea` replace eat and refill when tea is chosen. The strategy picks by snack, and the pace and counts are shared.
- Steam wisps rise from the mug (from the drawing's clock).
- First step: an art spike (mug, steam, sip, refill), rendered with `catsnap` for sign-off.

**Delivery 2: Christmas**
- A `Christmas` module:
  - the `SantaHat` prop (head);
  - a `Snow` prop (scene: particles falling across the canvas, behind and in front of the cat in two depths, plus a slowly growing cap on the keyboard edge and ears);
  - a `ShakeOffSnow` ambient gesture, played by a tick rule when the cap is high and the cat is idle.
- First step: an art spike (hat, flakes, snow cap), signed off.

**Delivery 3: New Year**
- A `NewYear` module:
  - the `Garland` prop (scene, around the keyboard outline; bulbs with the chosen colors and mode, each bulb's glow from the clock);
  - the `HolidayScarf` prop (neck, claims the slot);
  - the `Fireworks` prop (scene sky: bursts as particle rings with fading trails, and confetti at the finale);
  - a countdown layer that lights the number-row keys;
  - a sparkler clip (the cat holds it up; sparks drawn by the prop at the paw anchor);
  - a "glance up" ambient gesture for each burst.
- First step: an art spike (garland in two color sets, scarf, one burst, confetti, sparkler), signed off.

## 8. Tests (per delivery)

- **The calendar fact:**
  - date ranges, including those that wrap past New Year;
  - winter by hemisphere;
  - seconds to midnight;
  - an unknown date gives nothing.
- **Tea:**
  - Auto gives tea in winter and popcorn otherwise;
  - the pace and refill are shared with popcorn;
  - the switch and the "Popcorn" choice give the bucket.
- **Christmas:**
  - Auto shows the hat and snow only Dec 20–26; "Holiday season" and "Always" widen it;
  - the hat and snow toggles work;
  - shake-off is ambient (held while typing).
- **New Year:**
  - the windows;
  - the garland colors and modes (bulb brightness patterns as functions of time; Steady is constant; Chase moves one bulb per step);
  - the scarf hides the theme's neck accessory and brings it back after;
  - the fireworks schedule (none before 18:00 on Dec 31, a finale at 00:00:00);
  - the countdown lights 0 at 23:59:50 and 1 at 23:59:59.
- **Throughout:**
  - privacy (`stimuliCarryNoText` covers `LocalTime`);
  - the golden fixtures are unchanged;
  - the Release benchmark passes.

## 9. Left to the builder

- Art and motion details, subject to the user's sign-off.
- Particle counts and speeds, within the anti-goals.
- The southern-region list.
- The exact bulb count and spacing.
- How the clock reaches drawings.
- Whether `LocalTime` is sent every poll or only on change of second.
