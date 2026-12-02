# Catav: everyday moments (design)

*Status: draft for the user's approval · 2026-12-02 (builder check done; music answered: "I love B, but we need to support browsers as well"). The user picked these from a list of ideas ("Let's do: 1, 2, 3, 4, 6, 7, 11, 12, 13"), added the Caps Lock glow ("when caps lock enabled make it glow"), and chose sunset by date with optional location for night ("Let's do B, but allow user to plug-in location info if user wants to"). Seasons wait for their time of year. **[call]** marks Claude's decisions.*

## 1. Intent

The cat should notice the small moments of a day at a Mac (a copy, a save, a held key, shouting in Caps Lock, night falling, the battery running low, music, coming back after hours away) and live a little on its own (the paper clip). The engine is ready for this. Most of it is modules, clips and props; three small engine additions are needed.

## 2. Goals, non-goals, anti-goals

**Goals:** the ten moments below, each switchable in Settings › Behavior (except the Caps Lock light), each with ▶ previews held to the preview contract.

**Non-goals:** seasons beyond the existing ones (later in the year); being on a call (not picked); eyes following the pointer (skipped earlier); reading what's copied, saved or played.

**Anti-goals:**
- **Neediness:** reactions are short and rate-limited. The cat never reacts to every copy or every save. Ambient moments wait for the person not to be typing, unless the moment is about the typing.
- **Privacy:** only key codes and modifiers, never text. The audio sensor never reads audio content. Location is opt-in, rounded to 0.1° (about 10 km), stored only in Catav's settings and never sent anywhere.
- **Energy:** new sensors poll slowly and only while their feature is on (battery every 30 s, audio every 2 s). Night dimming costs nothing per frame beyond a layer's opacity.
- **Changing existing behavior:** the golden traces stay byte-identical, with one deliberate exception. The `shortcutHold` scenario presses ⌘C, so the new copy reaction (on by default) appears in it. That one trace is re-recorded, after checking that the only difference is the chip pickup, and the commit says so (the README's process for new default behavior). Everything else needs keys, dates or senses the scenarios don't use. **[call]**, from the builder check.

## 3. The moments

### Reactions (the existing Reactions feature, four new switches, all on by default)

1. **Copy and paste.**
   - On ⌘C or ⌘X, the paw taps the key as today. A small glowing chip in the eye color then lifts from the keyboard into the cat's left paw, and the cat holds it there for up to 60 s.
   - On ⌘V while holding it, the cat pats the chip down onto the keyboard, with a soft ripple.
   - ⌘V with no chip gives a small pat only.
   - The chip is a prop. A fact keeps `copiedAt`. The pat is a gesture.
   - **[call]** Rate: one pickup per 3 s at most, and repeated ⌘C refreshes the hold.
2. **Save.** On ⌘S, a firm paw "stamp" on the keyboard's front edge (a small dust puff) and a slow blink. At most one every 10 s.
3. **A held key.** When a key auto-repeats for 1 s (any key; with macOS's default press-and-hold, letters show the accent menu instead of repeating, so this is mostly Delete, the arrows and Space):
   - the paw on it leans in (shoulder down, a small wobble), the head tilts and the eyes turn to the person;
   - the lean ends with the key-up.

   **[call]** This is an animation layer reading the held key and how long it has repeated, not a mode, so typing goes on as usual. It happens at most once every 10 minutes (decided after the builder check), because people hold Delete and the arrows all the time.
4. **Caps Lock typing.** While Caps Lock is on and letters are typed: ears flat back, eyes wide, a tiny lean back, once per burst (again only after 5 s without letters).

### The keyboard

5. **The Caps Lock light** (core, always on, like a real keyboard).
   - While Caps Lock is on, a small green light (`#3BE36B`, a soft glow around a bright core) sits at the top-left of the Caps Lock key on the cat's keyboard, as on a real Mac.
   - **[call]** It's green so it never reads as a pressed key (those light up in the eye color).
   - It's drawn by a prop on `.onKeyboard` from `PropScene.keyRect(.capsLock)`.

### The cat's own life

6. **Night eyes.** From sunset to sunrise:
   - the cat's fur and the keyboard dim by `night` (default 0.55 at full night);
   - the eyes, lit keys, key pop-ups and the keyboard backlight keep their brightness;
   - the eyes gain a soft glow;
   - dusk and dawn fade over 40 minutes.
   - **Sunset and sunrise:** the standard NOAA solar formulas from the date, the Mac's UTC offset and a position:
     - by default, the coordinates of the Mac's time-zone city from macOS's own time-zone table (`/usr/share/zoneinfo/zone.tab`: Europe/Amsterdam is 52.4°N 4.9°E). This is close to exact for most people, and asks no permission. **[call]**, after the builder check showed a UTC-offset longitude plus a fixed 45° latitude to be 1.5–2.3 h early in European summers;
     - for a time zone missing from the table, latitude 45° on the person's hemisphere and longitude from the standard (non-daylight-saving) UTC offset;
     - with a location set, the exact times.
   - **Settings, Night eyes:**
     - When: *After sunset* (default) / *Always* / *Off*;
     - Location: *Estimated from your time zone (Amsterdam)* or the set location, with **Use My Location** (asks macOS once) and **Clear**;
     - a footnote on privacy.
   - **[call]** No location permission is asked for unless the person presses the button.
7. **The paper clip.** A fourth routine under Routines while you're away, with a switch "Plays with a paper clip" (on).
   - The cat notices a paper clip on the keyboard's top edge, bats it gently twice while looking at the person, then nudges it off the edge. It falls out of sight below the keyboard.
   - Cooldown 6 h, weight 0.3, 14 s.
8. **Back after hours away.** A new feature, "Welcome back", on by default.
   - When the person returns (any input) after at least the chosen absence (1, 2 by default, or 4 hours), the cat gives a happy greeting once: ears up, bright eyes, a small hop and a slow blink.
   - If it was asleep, the greeting replaces the usual startle or gentle wake.
   - **[call]** The absence is measured from the last input. A Mac that slept counts as away (the brain's time jumps).

### New sensors

9. **Battery** (laptops only), a new feature "Battery", on by default.
   - Below 20 %: ears droop and the eyes are half-lidded, while awake and not typing.
   - Below 10 %: while idle, the cat flops flat on the keyboard edge (a pose of its own, not asleep).
   - Plugged in: a little perk-up with a small yellow lightning bolt beside the cat for 2 s.
   - **The sensor:** IOKit power sources every 30 s, sending `BatteryChanged(level:charging:)` on a change.
   - On a Mac without a battery, the feature's section says so in a footnote and nothing happens.
10. **Music,** a new feature "Music", on by default.
    - **What counts as music** (the user chose "only music apps … but we need to support browsers as well"):
      - a known music app playing sound, from a built-in list: Music, Spotify, TIDAL, Deezer, Amazon Music, Plexamp, Swinsian, Doppler, Vox, and the like;
      - or a web browser playing sound while no video plays (the Popcorn sensor) and no app is using the microphone (a call): Safari (its WebKit audio process), Chrome, Arc, Firefox, Edge, Brave, Opera, Vivaldi and Orion, helper processes included.
    - Anything else playing sound doesn't count: games, call apps, Podcasts, Catav's own purr. Music or a podcast in a browser tab both count; the app can't tell them apart without reading the audio.
    - **What the cat does:** after at least 5 s of music, a gentle steady head bob (about 100 bpm) while awake and not typing. With headphones on (the Headphones fact), the eyes close and it sways.
    - **The sensor:** CoreAudio's per-process audio objects (macOS 14+), every 2 s: which processes are playing output (bundle identifiers only) and whether any is using input. It sends `MusicPlayingChanged(on:)` on a change, through `SenseLoop`.
    - **[call]** No audio is ever read, so the bob can't follow the beat. Bundle identifiers are read only to match the two lists and are never stored.

## 4. Engine additions [call]

1. **Night light.**
   - A prop drawing may return `SceneLight(night: CGFloat)` alongside `KeyboardLighting`; the renderer takes the strongest.
   - The renderer dims the fur, body and keyboard body by `night`. The eyes, lit keys, key pop-ups, backlight and props on `.foreground` keep theirs.
   - The eyes get an extra glow layer whose opacity follows `night`.
   - It is implemented as layer opacity and color changes applied only when `night` changes.
2. **Caps Lock state.**
   - `BrainFacts.capsLock: Bool`, kept by the keyboard projection from every `KeyInput`'s and `ModifiersReported`'s modifiers.
   - The app's `ModifiersReported` mapping gains `.capsLock` (from `maskAlphaShift`), so the state is right at launch.
3. **Location setting.**
   - A new `SettingKind.location`, a pair of `SettingKey<Double>` (latitude, longitude; `NaN` = unset).
   - Settings shows it as the current place ("Estimated from your time zone" or "52.4°N, 4.9°E") with **Use My Location** and **Clear**.
   - The app asks CoreLocation for one fix on the button press, rounds it to 0.1° and stores it. An `NSLocationUsageDescription` string is added.
4. **Sun times.** `Sun.times(month:day:utcOffset:latitude:longitude:) -> (sunrise, sunset)` in seconds into the day, a pure function in CatKit.
   - `LocalTime` gains `utcOffset` (the current one, daylight saving included, for the clock) and the time zone's coordinates (from `zone.tab`, nil if missing), which the app fills in.
   - Polar day or night returns nil, and the cat stays in day or night accordingly.

The two new senses use `SenseLoop`. The new moods are ranked by relation:
- **the battery flop:** `.ambient.above(.drowsy)`, only while idle;
- **music:** an animation layer, not a mood.

## 5. Previews (each new switch's scene)

| Feature | Scene |
|---|---|
| Reactions | Copy and paste; Save; Held key; Caps Lock (added to the existing three) |
| Night eyes | Nightfall (dusk to night, skipped to the last minutes before sunset); Night |
| Routines | Paper clip |
| Welcome back | Back after hours (skips 2 h, then a key) |
| Battery | Low battery; Plugged in |
| Music | Music; With headphones |

The Caps Lock light shows in the Caps Lock scene.

## 6. Tests [call]

- Each moment's behavior, in its module's tests:
  - chip held, then patted; the save stamp rate;
  - the lean after 1 s of repeats, its end on key-up, and no second lean within 10 minutes;
  - Caps Lock typing once per burst, and the light while on;
  - night at a given date and place;
  - the paper clip in routines;
  - the greeting after 2 h, and none after 1 h 59 min;
  - the battery droop, flop and plug-in;
  - the music bob only without video or microphone.
- `Sun.times` against known values: Amsterdam on 21 June sets at about 22:06 (UTC+2), and Sydney on 21 June sets at about 16:54 (UTC+10).
- The `SenseLoop` declarations for battery and audio follow the same patterns, tested with fake readers.
- The preview contract covers every new scene. The golden traces stay byte-identical. `make bench` stays green.

## 7. Delivery

One branch, `feature/everyday-moments`, built natively in this order:
1. engine additions;
2. reactions and the Caps Lock light;
3. the paper clip and Welcome back;
4. night eyes;
5. battery and music.

Then one fresh review of the whole branch. The user reviews the art through the ▶ previews and decides the merge. No mid-way art sign-offs.

## 8. Left to the builder

The exact art and timings of every clip and prop (in the Ink style, checked in catsnap at several sizes), rate limits within the stated bounds, the dim amounts per part, and the CoreAudio and IOKit details.
