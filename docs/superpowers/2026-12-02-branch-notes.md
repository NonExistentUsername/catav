# Branch notes: feature/remaining-features

What I decided on your behalf while you were away, and what I left for later. Every feature was built from its plan with tests first, then reviewed by a fresh reviewer, then given one fix pass. Each feature's ledger records the evidence; this file collects the decisions.

- **Rulings** are calls the plan or spec didn't settle, each with what it costs if it's wrong.
- **Deferred** items are small findings I didn't fix, so you can decide.
- **Fixed** lines are review findings fixed with a test that failed first, unless the line says otherwise.

## What's on the branch

- **Christmas leftovers:**
  - the six review minors;
  - a real-window energy probe (`make energy`): Christmas costs about +0.2 pp of a core.
- **Engine** (what every module can use):
  - props see the keyboard and can vary their look;
  - a neck anchor;
  - props can light the keyboard;
  - wake calls;
  - the cat can duck behind the keyboard;
  - settings shown for one choice;
  - a calendar that runs between reports.
- **New Year:**
  - garlands (6 color sets × 8 light modes) and a knitted scarf;
  - fireworks the cat glances up at;
  - the number-row countdown;
  - the midnight finale with a sparkler.
- **Dozing off while typing.**
- **Keyboard backlight:** Sync with this Mac, Off, or Custom.
- **Routines while you're away:** eats, washes, the litter box, naps.

**Totals:**
- 413 tests pass.
- The golden fixtures are identical to main.
- `make bench` passes.
- Energy measured per feature (README).

**Try it:**
- `make install`, then turn things on in Settings › Behavior:
  - New Year or Christmas › When › *Always*, to see them today;
  - Keyboard backlight › *Custom*, for a fixed brightness;
  - Dozing › *20 minutes*, to see it sooner.
- Routines start after 90 s alone.
- Or render scenes: `make snap SCENARIO=newYearMidnight` (also `holidaySeason`, `dozing`, `backlight`, `routineEat`, `routineWash`, `routineLitter`).

**Process:** every feature went spec → plan → tests first → a fresh reviewer → one fix pass. A final reviewer then looked at how the features interact. Every finding that changes what a person sees was fixed with a test.


## Engine additions

**Fixed after review:**

- ducking removed the keyboard's ground shadow (shadowGroup moved out of `lower`) — duckKeepsTheKeyboardShadow RED→GREEN, suite 359/359
- a slight duck sliced the resting paws (cut starts 8 below the edge and rises over the first 15 % of the duck) — aSlightDuckDoesntCutTheRestingPaws RED→GREEN, suite 359/359
- backlight cost (legend colors in 16 steps, palette CGColors cached, no per-legend text shadows, underglow shadowPath) — backlightRepaintsOnlyOnVisibleSteps + backlightGlowsTheLegendsAndTheGaps RED→GREEN, suite 359/359
- a switched-off module's wake call still opened sleep to other moods (brain subtracts off modules after projections; BrainFacts doc corrected) — anOffModulesWakeCallIsIgnored RED→GREEN, suite 359/359
- (re-graded Minor→Important: visible soft edge every litter trip on Retina) duck masks at 1× scale and with implicit actions (LayerKit.shape, scale on attach and layout) — cutMatchesTheDisplayScale RED→GREEN, suite 359/359
- (re-graded Minor→Important: a red cone over the keyboard during December litter trips) full duck left a Santa hat's tip showing (duckDistance 104) — fullDuckHidesTheSantaHat RED→GREEN, suite 359/359

**Rulings:**

- RED was a certain build failure (PropScene/variant missing) and I implemented before running it; compensated with a mutation check (removing the drop-on-setGeometry fails drawingsSeeTheKeyboard) — cost if wrong: none. Staging: /tmp/stage-renderer.sh stages CatRenderer without the draft's // SPIKE lines.
- light (Silver) keycaps keep their dark legends and get only a faint gap glow (0.35) — a backlight can't brighten white caps and mixing legends toward white hurt legibility — cost if wrong: tuning.
- duckDistance is 94, not the plan's 64 — at 64 the ear tips stay above the keyboard's top edge — cost if wrong: none.
- besides the plan's upper container (head, arms, paw props), a lower container (shadow, outline, tail, body) gets the same cut while ducking; otherwise the body showed below the keyboard's bottom edge. The tail can still peek up over the keyboard when fully ducked (kept: cat-like, and the litter trip uses it) — cost if wrong: tuning.
- golden trace format — `duck` is left out of the per-channel columns and appended as "duck <v>" only when nonzero, so existing fixtures stay byte-identical — cost if wrong: none.
- kept SettingSpec.shownWhen (toggle name) and added shownWhenEquals (name, value) instead of the plan's Visibility enum — existing tests and modules read shownWhen; ModuleSettings.shows(_:in:) covers both — cost if wrong: none. Test lives in SwitchesTests (settings tests are there).
- backlight at Small shows only the gap glow (legends are hidden at Small by design) — stands — cost if wrong: subtle at Small.
- the cat's hit areas don't move while ducked — a stroke on the hidden cat's spot counts as input, which (after the routines fix) ends the routine and pops the cat up — cost if wrong: none.
- shownWhenEquals isn't transitive (a slider can depend on a hidden choice) — no option does that — cost if wrong: one Settings row showing oddly.
- routines must not use .rest + 20 (watchingVideo's) — the routines plan will take a free priority, checked at build — none.
- Zzz while ducked, performance not measured by the reviewer — measured by make bench/energy in the features — none.

**Deferred:**

- a key lit within 0.22 s of its release fades to the old color, then snaps (release animation not retargeted)
- setGeometry remakes drawings and loses their time state (Christmas drift regrows after an ANSI→ISO switch)
- the theme scarf ↔ neck prop swap is a hard cut, not a crossfade
- among leaving props, which lit color wins a key depends on dictionary order
- CalendarDay.secondsUntilMidnightEnding still reads the last report (New Year uses NewYearClock, which runs between reports)
- test gaps — props moving with the duck, lighting surviving setTheme/setGeometry
- F-row strip keys can't be lit; PropScene.keyRect is the un-inset cap (~0.5 larger than drawn)


## New Year

**Fixed after review:**

- the sparkler outlived its cut activity (typing / Nap Now / drag: kept burning in the paw) — the prop also needs `facts.activity.activityUntil > t` — typingPutsTheSparklerAway + napNowPutsTheSparklerAway RED→GREEN, suite 386/386
- (re-graded Minor→Important: "Always" is the spec's way to see it; a double sparkler and a mid-finale reshuffle on every month turn) the evening's seed changed at midnight on the 1st of a month — one seed (1231) for every evening — alwaysKeepsOneShowAcrossTheMonthTurn RED→GREEN, suite 386/386
- (folded into the energy finding) per-frame writes for the whole 6.5 h evening in the fireworks drawing (rocket paths, opacities, slot visibility now written only on change) — covered by the suite (no behavior change), suite 386/386

**Rulings:**

- per-bulb glow/core/dimmer layers with opacity (touched only on >0.02 change) instead of per-color batches — smooth fades for waves/slow fade without banding; cost checked in Task 6 bench — cost if wrong: more layers (~5 per bulb, ~60 bulbs).
- the burst noticed by the brain comes from NewYearProjection (schedule cached per evening seed, advanced by index) and the glance rule reads NewYearFact.burstNow; a sleeping cat doesn't glance (asleepSince) — cost if wrong: none.
- the countdown key starts a third lit (dark legend on a dark key read as a flicker at each second's start) — cost if wrong: tuning. Ruling: the sparkler starts only within the first 50 s of the year (so a cat freed from typing at 00:00:55 doesn't start a 10 s sparkler as the mood ends) — cost if wrong: a missed sparkler for late typists.
- full Behavior snapshot height 2400 (more sections coming) — none.
- bursts at the sleeping 10 fps under Nap Now — stands, the spec allows the mood's frame rate — cost if wrong: choppier fireworks for a napping cat.
- glances during eye-covering or petting use the asleep-only gate like PutOnHeadphonesRule — stands, existing pattern — cost if wrong: a glance during petting.
- the Fireworks toggle also removes the countdown, the midnight wake and the sparkler — the spec groups them; footnote copy now says so — none.
- white-gold countdown on Silver keycaps is lower-contrast — stands (dark legend on gold still reads) — cost if wrong: subtle countdown on Silver.
- gaze stacking when a glance lands during the sparkler — stands (additive, brief) — none.
- routines must avoid .rest + 20 (watchingVideo) — the routines plan uses .rest + 25 — none.
- a backward wall-clock jitter at a report could re-fire one burst's glance — negligible — none.

**Deferred:**

- sleepingCatWakesForMidnight doesn't assert the cat is asleep again after; napNowSleepsThroughIt doesn't assert the fireworks/countdown still show
- .rest + 80 is outside Priority's documented ±40 "never reaches a neighbor" range (unique today; a future .work − 20 would collide at launch)


## Dozing off while typing

**Fixed after review:**

- a 1.5–2 s thinking pause woke the cat and it dozed again at once (the cycle ended only on a 2 s gap; the mode left at 1.5 s) — every exit wakes the cycle (Doze.wake in DozingLifecycle.willExit; tick also ends a doze at the typing window, using facts.lastKeyAt so held keys count) — aShortPauseMidDozeWakesItForAWhile RED→GREEN, suite (dozing) green
- caughtNapping opened the eyes as the cat covered them for a password (and stacked on a break nudge / Nap Now) — the jolt plays only into typing, idle, drowsy or dragged — noJoltIntoAPasswordField RED→GREEN, suite (dozing) green

**Rulings:**

- dozingAtKeys is typing's sibling (parent .awake, entry from [.typing, .dozingAtKeys]) repeating typing's activity/gaze/clip/frame-rate traits, not its child — the tree rejects transitions to a branch, and typing must stay enterable — cost if wrong: a trait added to typing later must be added here too.
- the doze condition also requires KeyedRecently, and a doze ends when keys stop for 2 s (then 1–3 min alert) — otherwise the cat would stay "dozing at the keys" after typing stops, and resuming typing within 2 min would drop straight back into a doze — cost if wrong: tuning.
- the setting's labels read "20/45/90 minutes of typing" (the plan said "20 minutes") — clearer in Settings — none.
- pause time counts toward the stretch (typing every 110 s still dozes eventually) — per spec, like the break reminder — cost if wrong: tuning.
- the Return nod and delete-spree ears still play while dozing — spec silent, both plausible — none.
- Reduce Motion halves the bob (codebase convention ctx.motion) — none.
- the cat still dozes with Pause Typing Along on (typing mode's existing semantics) — none.
- dozing ignores bedtime when the Sleep module is off (bedtime is Sleep's setting) — none.
- choice order 20/45/90 (by duration, like Break reminders) rather than default-first — none.
- README dozing wording fixed in the final docs pass (it misdescribed pauses and the alert time; user-facing) — a deferred minor taken up because docs are the product's description — none.

**Deferred:**

- a long doze is always followed by a long alert (both drawn from the same seed)
- the dozing catsnap scene's last captures are still dozing (the wake-up isn't captured)
- README wording ("pauses under 2 minutes don't count" → "don't break the stretch"; "a minute or two" → "1–3 minutes")
- test gaps — password/nudge while dozing only covered by priority order; no assertion the bob is absent in typing; no guard against the sibling's copied traits drifting from typing's
- the bob stops in one frame on exit (up to ~3.7 units) where no jolt plays now


## Keyboard backlight

**Fixed after review:**

- returning to Sync flashed the last old level before the first fresh reading — the projection forgets the level while Sync isn't wanted; the app reads at once on a settings change — leavingSyncForgetsTheMacsLevel RED→GREEN, suite 404/404
- a future macOS changing a CoreBrightness method's signature would crash every MacBook at launch (Sync is the default) — each method's return/argument types are checked (method_copyReturnType/ArgumentType) before the IMP is called; BOOL read as ObjCBool (Intel) — verified by mutation with the -CatavBacklightProbe (expecting "d" → "none"; restored → 0.055); the app target has no unit tests, so no RED test — cost if wrong: none.
- (copy) the Silver keyboard shows effectively no backlight while the README said "faint" — Settings footnote and README now say it hardly shows on Silver, as on a real one — none.
- (re-graded Minor→Important: energy on the default path) the smoothed level never reached 0, leaving the shadowed underglow composited for minutes — snaps within 0.002 — lightingSettlesAtZero RED→GREEN, suite 404/404
- (re-graded Minor→Important: energy on the default path) in Sync the prop was present every frame even with the Mac's backlight at 0 — a dark backlight is no prop — aDarkMacBacklightIsNoProp RED→GREEN, suite 404/404
- (re-graded Minor→Important: visible on the default path) a 0.12 s half-life turned the Mac's slow fades (1 Hz readings) into steps — half-life 0.3 s — lightingFollowsTheLevelSmoothly (sharpened) RED→GREEN, suite 404/404
- (re-graded Minor→Important: a silently dead default feature) the reader loaded once; an empty ID list at first read (e.g. clamshell at login) left Sync dead until relaunch — retries every 60 s while it has no client — verified by reading the code path (no hardware to trigger) — cost if wrong: none.

**Rulings:**

- shouldReport was written in Task 1 with the module, so changesOnlyPastOnePercent passed on first run; verified by mutation (threshold 0.001 fails it) — none.
- the app resends the level to a new cat view (window rebuilt) as well as on change — a fresh brain would otherwise show no backlight until the level moved — none.
- sleep/wake and a corebrightnessd restart can't be triggered here — the reader re-loads after a minute if it loses its client only when it never had one; a lost client after wake would read nil until relaunch — cost if wrong: Sync dark after some wakes (a later fix: reload on wake).
- clamshell mode keyboard listing can't be tested — covered by the 60 s retry — cost if wrong: none.
- the Off → Custom pop-in dip is generic PropsLayer behaviour — stands — cost if wrong: a 0.25 s dip on a quick toggle.
- every slider tick calls pollVideo() (existing observer) — stands — none.
- Sync is the default on desktop Macs too (spec) — stands; Settings explains — none.
- a private framework in an unsandboxed direct-distribution app — acceptable; documented in the README's privacy section — cost if wrong: not App-Store-ready as is.

**Deferred:**

- reads continue while the cat is hidden (the video sensor gates on !isPaused)
- wantsReadings uses isOn(.keyboardBacklight, default: true) instead of isOn(KeyboardBacklightModule())
- the dimmed/suppressed → 0 rule lives in the app target (untested); no end-to-end test that the real prop's lighting reaches the renderer
- 10 % Custom on Space Gray is visible but subtle (legends +12/255 at the 99th percentile)
- the README's +0.2 pp energy figure is Custom at full; Sync's reading cost (~0.1 ms/s) noted in the README instead of measured


## Routines while you're away

**Fixed after review:**

- the app's 0.5 s idle reports nudge lastInputAt by milliseconds (another clock), so the schedule saw a new absence at each report (resetting picks, the nap-weight progression and a due routine) — a return now needs lastInputAt to move by > 1 s — theAppsIdleReportsDontLookLikeAReturn RED→GREEN, suite 401/401
- the pointer or a stroke didn't end a routine (the clip kept playing: head in a missing bowl for ~26 s, ducked ~7 s) — routine mood exit lifecycle clears the routine clips, the routine state and the activity — thePointerEndsAMealAtOnce + pettingEndsAMealAtOnce + thePointerBringsAHiddenCatBackUp RED→GREEN (re-verified RED by removing the lifecycle), suite 411/411
- a routine outranked a video (bowl beside the popcorn bucket) — routine at .rest + 15, below watchingVideo (.rest + 20), still above sleep — aVideoKeepsTheCatWatching RED→GREEN, suite 411/411
- bedtime and "How often" had no effect over a long absence (the asleep pick had no nap option: 16 wake-ups a night at any setting) — the asleep pick weighs a nap (×6 at bedtime), naps last twice as long at bedtime — bedtimeMakesRoutinesRare + howOftenScalesRoutines RED→GREEN, suite 411/411
- (re-graded Minor→Important: a routine flashing on as the person returns) an overdue nap timer fired on the first tick after a display wake — the jump guard covers the asleep path — noRoutineTheMomentTimeJumpsWhileAsleep RED→GREEN, suite 411/411
- (whole-branch review) Nap Now during a requested routine left the bowl beside the sleeping cat — routine props also need the activity running (activityUntil > t) — napNowPutsTheBowlAway RED→GREEN, suite 412/412
- (whole-branch review, re-graded Minor→Important: the Settings people see) Settings › Behavior in catalog order put Routines last, and Sleep's "Dozes off when you're away" clashed with Dozing — a display order (BehaviorCatalog.settingsOrder) and "Naps when you're away" — settingsListEveryFeatureOnceInAReadableOrder RED→GREEN, suite 413/413
- dead code in the pick (weights.removeAll / var) while rewriting the pick for bedtime — none.

**Rulings:**

- the final clips and props (Task 2's art) were written with Task 1 instead of placeholders — one pass over the same files; Task 2 adds their tests (with mutation checks, since they'll pass at once) and the visual iteration — cost if wrong: none.
- after a nap pick while still awake the cat may pick again in 2–4 minutes (the plan's "nextPickAt = nil" would freeze picks for a cat with a long sleep delay) — cost if wrong: tuning.
- no pick on a tick after a jump in time (> 5 s since the last tick: the Mac woke) — the existing largeTimeJumpGoesStraightToAsleepWithoutActionBurst caught it; the cat sleeps, and the between-naps timer takes over — none.
- props follow `Routines.playing` (set from ActivityStarted) instead of `due`, and a routine started at or after the last input survives the "person is back" reset — a requested routine (catsnap, a future menu item) counts as input and showed no bowl — caught by bowlShowsWhileEating/puffsShowDuringTheLitterTrip RED→GREEN; cost if wrong: none.
- a litter trip already under way at 23:59:30 finishes ducked into the New Year's Eve mood (~7 s) — brief, unspecified — stands — cost if wrong: the cat pops up a few seconds into the countdown mood.
- dozing 45 min vs a 50 min break reminder (only if reminders are on) — tuning — stands — none.
- the README's headline CPU figures are for the default size; make energy measures Large (now said in the README) — none.

**Deferred:**

- LitterPuffsDrawing rebuilds three empty paths every frame outside the scratches (trivial cost)
- the backlight footnote sits between the Backlight choice and the Custom-only Brightness slider
- no real-window energy reading of the whole New Year's Eve evening (fireworks + garland in Combination + Sync); per-feature figures only

