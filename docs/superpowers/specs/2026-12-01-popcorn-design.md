# Catav: popcorn while you watch a video (design)

*Status: approved by the user · 2026-12-01. Behavior: "Let's do it! Looks awesome! Make sure popcorn visually fits current design and looks professional". Art draft: "looks great". Items marked **[call]** are Claude's.*
*Phase 6 of [2026-12-01-behavior-architecture-proposal.md](2026-12-01-behavior-architecture-proposal.md): the first new situation, built end to end on the behavior system from phases 1–5.*

## 1. What and why

The user wants this: when they're watching a video, a popcorn bucket appears next to the keyboard, and after 30 s of watching the cat starts eating. The cat stays awake for the whole video (the user chose this over dozing off). The bucket isn't bottomless: when it's empty, the cat refills it with "a simple fast animation". The popcorn must fit the cat's current look and look professional.

It's a delight feature for the desk companion. It's also the proof that a new situation is a module: a sensor, an event, a fact, a mood, activities and art, with nothing else touched.

## 2. Behavior (approved)

**Start**
- A video plays in a window and the person isn't typing.
- After about **3 s**, so short clips don't trigger it, the bucket **pops in** beside the keyboard.
- The cat sits still, eyes on the screen.

**Eating**
- The first bite comes **30 s** after watching starts.
- Each bite takes about **1.5 s**: paw to the bucket, popcorn to the mouth, a few chews.
- The pace starts at about **one bite every 8 s** and slows to about **one every 25 s** over a long video, with a little randomness.

**Staying awake**
- The cat stays awake for as long as the video plays, however long that is.

**Bucket**
- It holds about **15 pieces**, and the heap visibly lowers in three stages: full, half, nearly empty.
- When it's empty, the cat refills it in about **1 s**. It peeks in; the bucket slides down out of sight, then pops back up full with a small bounce. Eating then resumes.

**Interruptions**
- If the person types, the cat types along as usual, and the bucket stays while the video plays. When they stop, the cat goes back to watching and eating.
- More generally, the bucket stays beside the keyboard for as long as a video session is on, whatever the cat is doing (typing, being petted or carried, or asleep), and it keeps its fill level. **[call, extending the user's "stays while you type"]**
- **A viewing session survives short gaps.** Autoplay, ad breaks and next-episode countdowns of up to **20 s** don't end it. So the cat doesn't fall asleep between episodes, and the bucket doesn't flicker. **[call]**
- Petting, being carried and Nap Now still win.
- If the cat was already asleep when the video started, it stays asleep until the person interacts. Sleep's "stay asleep" outranks watching.

**End**
- When the session ends (no video for 20 s), the bucket slides away, and the cat returns to normal.

**Full screen**
- Popcorn follows the cat. "Hide in full screen" is off by default, so a visible cat snacks during full-screen video too.
- If the person turned "Hide in full screen" on, the cat is hidden there, and so is the popcorn. **[call: the user approved the art without objecting to this recommendation]**

**Not shown**
- Known video-call and presentation apps (see §5).
- With Reduce Motion, the motions are smaller.

**Setting**
- "Popcorn while watching video", on by default.

**Privacy**
- Only "a video is playing: yes or no" reaches the cat, never which app or what's on screen.

## 3. Goals, non-goals, anti-goals

**Goals**
- The behavior above.
- Built only through the phase 1–5 extension points: a stimulus, a projection with a fact, a condition, a mode with traits, an activity strategy, and clips. The one new extension point is **props**.

**Non-goals**
- Detecting what is being watched.
- Popcorn during calls.
- Any other prop (the registry should allow them, but none are built).

**Anti-goals**
- **A needy cat:** popcorn must never make the cat distracting during work.
- **Amateur-looking art.** The user has rejected earlier art; the bucket must look like it belongs to the "Ink" cat.
- **A privacy leak:** no app names or titles reach the cat.
- **Energy drain.**
- **Changing any existing recorded behavior:** golden fixtures stay byte-identical, because no existing scenario plays a video.

## 4. Constraints

- **Code:** Swift 6 strict concurrency, macOS 26. The sensor lives in the app target; behavior and props live in CatKit.
- **Sensor permissions:** none. The sensor uses public API (IOKit power assertions, NSWorkspace/NSRunningApplication).
- **Energy:** the sensor polls at most every **2 s** and only while the cat is visible. The watching mood uses the calm frame rate.
- **Privacy rule:** stimuli carry no text (`stimuliCarryNoText` must keep passing). The sensor maps processes to a yes/no in the app.

## 5. Approaches

**Detecting "watching a video"** (the hard part, because macOS has no public "video is playing" API):

| Approach | Trade-off | Choice |
|---|---|---|
| **A. "Keep the screen awake" power assertions** (`PreventUserIdleDisplaySleep` / `NoDisplaySleep`) held by another app. Video players and browsers take one while video plays. | Catches YouTube in a browser, which is the common case. Also fires for video calls, presentations and some games. | **Chosen**, with known call and presentation apps ignored by bundle ID **[call]** |
| **B. A list of video apps** (QuickTime, IINA, VLC, TV) | Misses browser video, where most video is watched | No |
| **C. Audio output running** | Music would count as video | No |

The ignore list holds Zoom, FaceTime, Microsoft Teams (both bundle IDs), Webex, Slack, Discord, Keynote and PowerPoint. A call in a browser tab will still look like a movie; that's accepted.

**Drawing the popcorn:**

| Approach | Trade-off | Choice |
|---|---|---|
| **A. A small prop registry** in the catalog: each prop says how to draw itself and where it sits, and a mode says which props it shows | One new extension point, the same pattern as clips and layers; future props cost a file each | **Chosen** **[call]** |
| **B. Hard-code the bucket into `CatRenderer`** | Quickest, but every future prop means editing the renderer | No |
| **C. A separate window or view** | Can't sit behind or with the cat consistently | No |

**Refill animation:** the user asked for "simple fast". The bucket slides down out of sight and pops back up full. The cat doesn't walk away; the current rig can't move the whole cat off screen.

## 6. Design

**Sensor (app)**
- `VideoSensor` lists display-sleep assertions every 2 s via `IOPMCopyAssertionsByProcess`.
- It ignores assertions held by Catav itself and by the apps on the ignore list (process → bundle ID via `NSRunningApplication`).
- When the setting is off, it reports nothing.
- It sends `VideoPlayingChanged(on:)` through `CatView.receive` only when the answer changes. "Changed" means a change, per phase 3's rule.

**Stimulus and fact**
- `VideoPlayingChanged(on: Bool)` is a CatKit stimulus.
- A `VideoProjection` keeps a module fact `Popcorn`:
  - `videoSince: TimeInterval?`
  - `piecesLeft` (15 when full)
  - `bites` (for the pace)

**Mode**
- `watchingVideo` sits under `.awake`.
- It's entered by the condition `WatchingVideo` (`videoSince` is set and at least 3 s ago) at priority **`.rest + 20`**:
  - above sleep (400) and drowsy (300), so the cat stays awake;
  - below typing (500), petting (700), safety, carried, and "stay asleep" (850).
- Its traits:
  - a calm, attentive pose, with eyes up toward the screen (`LookAtUser` gaze);
  - `ShowsProps([.popcornBucket])`;
  - status text "Watching with you";
  - the `.calm` frame rate;
  - `UsesActivities(PopcornSnacking())`.

**Activities**
- `eatPopcorn` takes about 1.6 s. Its clip moves the left paw to the bucket, then to the mouth, then chews.
- `refillPopcorn` takes about 1.0 s. Its clip is a head tilt down and a small lean; the bucket's slide is drawn by the prop.
- **`PopcornSnacking`** is an activity strategy:
  - no activity until 30 s after `videoSince`;
  - then it eats, at intervals that grow from 8 s to 25 s with jitter;
  - when `piecesLeft == 0`, it refills instead, which restores 15.
- Bites and refills update the `Popcorn` fact. The builder decides how the strategy gets write access: `ActivityStrategy` takes `facts` read-only today **[call left to the builder]**.

**Props (new extension point)** **[call, from the builder check]**
- Props are shown by facts, not modes, because the bucket outlives the watching mood.
  - The brain's output gains `props: [PropState]`: id, plus a small fill value.
  - Modules list **prop sources** in the catalog. A prop source is a pure function of the facts, like a condition. The popcorn module's source says "bucket, at fill N" whenever a video session is on.
- A `PropSpec(id:make:)` registry in `BehaviorCatalog`. `make` builds the prop's layers for a layout and palette.
- A props animation layer turns `output.props` into per-frame states in the `Pose`:
  - **pop-in and slide-away:** on appearing and disappearing;
  - **the refill slide:** during the refill activity;
  - **the piece in the paw:** during a bite.

  The fill stage comes straight from the fact, so it carries through every interruption.
- The renderer creates prop layers lazily from the catalog and applies each frame's states.

**Art direction (signed off by the user: "looks great")**
- The renderer's own visual language: planes separated by value, not outlines, with soft gradients for volume and light from the upper left, like the cat's rim light.
- The bucket is seen slightly from above, like the keyboard: an oval opening with a light rim, and its dark inside visible as the bucket empties.
- The wall is a tapered cylinder with seven vertical stripes in muted warm red and cream, shaded darker on the right.
- The heap is kernels made of irregular overlapping lobes, in white, cream and butter, at three fill stages: a full dome, level with the rim, and a few kernels peeking up. A couple of kernels spill over the front rim when full.
- **Size and place:** the wall is about 30 canvas units tall (the heap adds about 10), centered at x ≈ 43.5, left of the cat. Its base hides behind the keyboard's top-left edge, so the refill slide can drop it out of sight behind the keyboard.
- Colors are fixed across themes.
- **Draft:** `CatKit/Render/PopcornSpike.swift`. It's uncommitted spike code, behind the `CATAV_POPCORN_SPIKE` hook in `CatRenderer`. Renders are in `build/popcorn/v3-*`. After sign-off, the plan ports it into the real prop and removes the hook.

**Settings:** a toggle in the app's Settings, persisted like the other settings.

**Trace:** decisions show `mode idle → watchingVideo (420 WatchingVideo)`, `started eatPopcorn` and `started refillPopcorn`.

**Tests**
- With `TestCat` and a video stimulus:
  - the mode starts after 3 s;
  - the first bite comes at 30 s;
  - the pace slows;
  - a refill comes after 15 bites;
  - typing interrupts and resumes;
  - a sleeping cat stays asleep;
  - video off removes the bucket after the linger.
- Props:
  - the bucket's visibility, fill stage and slide;
  - the catalog validates prop references.
- Privacy: `VideoPlayingChanged` passes `stimuliCarryNoText`.
- Golden fixtures stay unchanged.

## 7. Left to the builder

- Exact pose values and clip keyframes.
- The bucket's exact coordinates and sizes. The art spike settles these with the user.
- The precise interval curve and jitter.
- The prop registry's exact types.
- How `PopcornSnacking` updates the fact.
- The polling timer's home in the app (e.g. next to `ActivityMonitor`).
- How the sensor is unit-tested: inject a fake assertion source.
