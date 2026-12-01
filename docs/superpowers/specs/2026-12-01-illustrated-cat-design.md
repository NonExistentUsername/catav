# Catav: illustrated cat art (design)

*Status: approved by the user ("Let's do #1 first, keep #2 in mind") · 2026-12-01*
*Extends [2026-12-01-typing-cat-design.md](2026-12-01-typing-cat-design.md). Everything there still holds unless this document changes it.*

Items marked **[call]** are decisions Claude made without the user choosing them. Everything else was decided by the user in this conversation.

---

## 1. What this is, and why

The cat in Catav v1 is drawn from shapes in code. The user reviewed it and several redesigns (three style directions, three arm studies, two anatomy-based leg studies) and judged them ugly, most of all the forelegs and paws. They want the cat to look **professional, cute and natural**, with legs **"as close as possible to a real cat's leg."**

Code-drawn character art has hit its ceiling. So the user chose: **a human character illustrator draws the cat as separate, rig-ready parts, and Claude rigs and animates those parts in the existing app.**

**What success looks like:** someone seeing the cat for the first time thinks a real studio made it. It is clearly a cat, cute enough to smile at, and its paws and legs look and move like a real cat's.

## 2. Goals, non-goals, anti-goals

### Goals
1. **Professional character art.** It's drawn by an illustrator, reviewed by the user at every milestone, and replaces all code-drawn cat parts.
2. **Natural anatomy, cute proportions.** Real cat anatomy, in proportions closer to a kitten's (see §5).
3. **Same life as today.** Every existing behavior keeps working with the new art: typing on the exact key, breathing, blinking, idle actions, drowsy, sleep, petting, covering eyes, waving, being dragged, the reactions, the full-screen auto-hide and the S/M/L sizes.
4. **Legs that bend like legs.** Each foreleg has a real shoulder, elbow and wrist. The paw changes shape when it lifts, presses, waves or covers the eyes.
5. **Customization survives.** It keeps the five coats (Ink, Smoke, Ginger, Snow, Calico), four eye colors, four accessories and three keyboard finishes, within the limits of §6.5.

### Non-goals
- No change to how the cat behaves: the brain, input, stats, menus, Settings and onboarding stay as they are.
- No new animation engine. The app keeps its own Core Animation rig, so no Rive, Spine, Lottie or Live2D runtime. **[call]** This keeps the app dependency-free and within its energy budget.
- The keyboard isn't redrawn. The user said it "looks fine", so it stays code-drawn, along with the character bubbles and the sleep "z"s.

### Anti-goals (failure even if it "works")
- **Clip-art.** Thick outlines, sticker borders, emoji faces, or a stock "cute cat" look.
- **Tubes and blobs.** Uniform-width tube legs, floating ball paws, toe lines that read as claws.
- **A copy.** Anything resembling Bongo Cat or any other existing character.
- **Unreadable at real size.** The cat is usually 140–240 pt wide. Detail that turns to mush at 180 pt fails, no matter how good it looks at 1000 px.
- **Slower.** No regression from today's energy numbers: about 0.7% CPU asleep and 4.5% while typing.

## 3. Constraints

- **Canvas.** The cat lives in a canvas of 200 × 172 units, with y pointing down. The keyboard sits where it does today, at x 22–178 from y 113. On screen, one unit is 0.7–1.2 pt (sizes S, M and L).
- **Camera.** The cat is seen from the front and slightly above. It sits behind the keyboard, which lies flat on the desk in front of it in perspective (vertical foreshortening of 0.62). Its paws rest on the keyboard's top edge and reach onto the keys.
- **Light.** One soft key light from the top-left, so left and right parts are **not** mirror images.
- **Rendering.** Parts become Core Animation layers moved with transforms (rotate, translate, scale). There is no mesh warping (Core Animation has no public API for it), so every bend must happen at a joint between two parts.
- **Format.** SVG loads natively on this Mac (`NSImage` uses `_NSSVGImageRep`), and `rsvg-convert` is installed. Both work as renderers.
- **Rights.** The product is meant to be sold, so the illustrator must assign full commercial rights to the art and source files.
- **Privacy and offline.** Unchanged: the art ships inside the app, and nothing is downloaded.

## 4. Approaches considered

| Approach | Trade-off | Outcome |
|---|---|---|
| **1. Illustrator draws rig-ready parts; Claude rigs them in the app** | Gives a professional look and keeps today's engine, behavior and energy use. Costs an illustrator's fee and some waiting time. | **Chosen by the user.** |
| 2. The user supplies a reference they love; Claude matches it in code | Cheap and in-house, but still code-drawn art. It raises the ceiling without removing it. | Not chosen. Four code-drawn rounds had already been judged ugly. |
| 3. A Rive animator builds the character, and the app plays it | Gives the most polished motion (bones, mesh deformation, state machines). Needs a Rive animator plus the Rive runtime, which brings a dependency and an energy cost. | Not chosen. |

## 5. Art direction

### Style
The style is **natural, slightly stylized, kitten-cute.** It uses real cat anatomy and fur logic, simplified into clean shapes with soft, painterly shading. It doesn't trace a photo and it isn't a cartoon mascot. Think "an Apple product illustration of a real kitten."

- **Proportions:** kitten-like. The head is large relative to the body, the eyes are large and set slightly low, the muzzle is short, and the ears are big.
- **Lines:** no outlines. Form comes from value and soft shading. A faint rim light may separate dark fur from the dark keyboard and from a dark wallpaper.
- **Default coat "Ink":** black fur (about #1E1E21) with cool, slightly blue-violet highlights. Gold eyes (#E9D85A) with real iris depth. A dusty mauve nose and inner ears.

### Measured from reference photos (cats and kittens lying with paws forward, front view)
- **Paw width** is about **0.28–0.33 × head width**. In the canvas that means roughly **20–24 units**, so a paw covers about **two keys**, as a real cat's paw does on a laptop.
- **Paws from the front are wider than they are long:** soft, flat shapes. The front edge shows **four toe bumps**, with the middle two larger and further forward. Short creases appear **only at the front**, between the toes. The dewclaw sits higher on the inner side of the wrist and is barely visible.
- **Forearms are thick, furry columns,** about **0.85 × paw width**. Fur hides almost all of the wrist's narrowing.
- **At rest, the paws sit side by side,** almost touching, under the chin, and slightly turned in.
- **Elbows tuck back beside the chest.** From the front, the upper arm is mostly hidden, and the forearm comes forward from under the chin.

The illustrator gets these photos (Wikimedia Commons, freely licensed) as references, alongside the measurements.

### Do and don't
- **Do:** soft fur edges suggested by shape, not by fur strokes. Readable at 180 pt. Expressive eyes. Paws as charming as the face.
- **Don't:** outlines, sticker borders, texture noise, gradient-heavy "3D plastic" shading, blush on a black cat (unless it's subtle and approved), anything resembling an existing character.

## 6. What the illustrator delivers

This section is the illustrator brief. It is also saved separately as `docs/art/illustrator-brief.md`, with the template and references, so the user can send it as-is.

### 6.1 Milestones (paid per milestone; the user approves each one)
1. **Style sketches.** Three takes on the head plus one resting paw pair, within the art direction in §5. The user picks one.
2. **Key pose sheet.** The whole cat, behind the keyboard, in the template, in eight poses:
   1. Resting, paws side by side.
   2. Pressing a centre key.
   3. Reaching the far-left `Q` key.
   4. Paw lifted between taps.
   5. Asleep, chin on paws, tail tucked.
   6. Covering its eyes with both paws.
   7. Petted: happy squint, purring.
   8. Mid-yawn.

   First rough, then final. These are the acceptance reference: the app must reproduce them.
3. **Rig-ready parts.** Every part in §6.3, on the template, named and pivoted as specified.
4. **One fix round after seeing it move.** Claude renders the cat animating in the app (video plus contact sheets). The illustrator corrects anything that breaks in motion, such as joint seams, overlaps or silhouettes.
5. **Optional add-ons, priced separately:** coat markings (§6.5) and the four accessories.

### 6.2 Files and format
- **Template.** An SVG artboard of 1000 × 860 px, five times the canvas. It shows the keyboard in place, guide marks for every pivot, and empty, named layers. Claude generates it from the app's layout code.
- **Deliverable.** One layered SVG with exactly the template's layer IDs, plus the source file (Figma, Illustrator or Affinity).
- **Allowed in the SVG:** filled paths, linear and radial gradients, opacity, and clip paths. **Not allowed:** SVG filters (blur, drop shadow), embedded bitmaps, text or blend modes. Soft shadows are drawn as gradient shapes. This keeps every part rendering identically in the app.
- **Palette tokens.** Every color that changes with the coat or eye color comes from a fixed set of named swatches supplied in the template. That covers the fur (base, light, shadow, rim), iris, nose, inner ear, whiskers, mouth line, closed-eye and happy-eye lines, and toe creases. The app recolors by swapping these exact values, so those parts may use no other colors. Neutral colors that never change, such as pupils and highlights, are free. **[call]**
- **Pivots.** Every movable part has a small marker circle with ID `pivot-<part>` at its rotation point. The illustrator may move a pivot to suit the drawing; the app reads the markers and adapts its rig to them.
- **Joints.** Wherever two parts rotate against each other (shoulder, elbow, wrist, ear base, neck, tail segments), each part extends past the joint with a rounded, fur-covered end. That way no gap or seam appears through ±35° of rotation.

### 6.3 Parts list
Names are the SVG layer IDs. **`-L` is the left of the picture** (the cat's own right side) and `-R` the picture's right; the importer rejects swapped sides. *(Corrected after the final review: an earlier draft said "the cat's left", which is the opposite of the rig.)* The head, body and tail are drawn in the resting pose. The legs hang straight at full length, and every paw drawing attaches at the wrist.

- **Body:**
  - `body` is the torso behind the keyboard.
  - `chest` is the front fur between the forelegs, drawn over the upper arms.
  - `body-sleep` is the curled sleeping torso. **[call]**: if the rig can't fake a convincing curl, this alternate is the fallback.
- **Head:**
  - `head` is the head base, with cheeks and fur silhouette.
  - `muzzle` and `nose`.
  - `ear-L` and `ear-R` are each the outer and inner ear together, pivoting at the base.
  - `whiskers-L` and `whiskers-R`.
  - Two whole-head alternates, because turning one front-facing head can't show them: `head-sleep` (head lowered onto the paws: more forehead, less chin, eyes closed) and `head-yawn` (head tipped back, mouth wide). Each includes the ears and is drawn where it ends up; the app replaces the head, ears and face with it rather than moving it. **[call]**
- **Eyes**, drawn separately for each side as `eye-L-…` and `eye-R-…`:
  - `socket` is the dark eye shape.
  - `iris` uses the palette token.
  - `pupil` is drawn round. The app squeezes it horizontally into a slit.
  - `glint` is the highlight.
  - `lid-upper` is a fur-colored lid that slides down over the eye. It needs a natural edge shape, because it also tilts for the drowsy look.
  - `lid-lower` rises for the content "smile" squint.
  - `closed` is the line of a closed, sleeping eye.
  - `happy` is the "^" curve for petting.
- **Mouth:** `mouth-closed`, `mouth-open` (small meow), `mouth-yawn` (wide, with fangs and tongue), and `tongue-lick` (grooming).
- **Forelegs**, one set each for L and R:
  - `upperarm` runs from shoulder to elbow and is mostly hidden behind the chest.
  - `forearm` is drawn straight at its **full, un-foreshortened length**. The app shortens it along its length (down to about 55%) to show depth when the paw rests close to the body.
  - `paw-flat` is used for resting and pressing, toes forward.
  - `paw-curled` is the lifted paw, with the wrist flexed and toes tucked.
  - `paw-pads` shows the pink toe beans and central pad, for waving and covering the eyes.
  - `paw-groom` is the paw raised toward the mouth, side-on, for washing.
  - Paws dangling while the cat is dragged reuse `paw-curled`, rotated to hang. **[call]**
- **Tail:** `tail-1` to `tail-6` from root to tip, drawn straight, with rounded overlapping joints. The app curls it by rotating the segments.
- **Optional, §6.5:** `marks-<coat>-…` for coat markings, and `acc-<name>` for each accessory.

### 6.4 Acceptance
- **Pose sheet:** the eight key poses look right to the user at 1000 px and at a 180 pt preview.
- **In the app:** Claude's import tool validates the SVG with no missing IDs, no forbidden features and every pivot present. Then each key pose rendered in the app matches the pose sheet.
- **In motion:** no seams or gaps at any joint through the rig's full range, checked in the fix-round videos.

### 6.5 Coats, eyes and accessories
**Decided by the user: lean first, full later.**
- **The first order is Ink, Smoke and all four eye colors.** Snow, Ginger, Calico and the four accessories are left out and hidden in Settings.
- **The rest stays planned.** The user wants it kept in mind, so the template, the importer and the renderer support it from day one. The Snow token set, the optional `marks-<coat>-…` layers and the optional `acc-<name>` layers are all defined and validated when present, so each add-on is just "deliver the art, re-import".

What a palette swap can and can't do:
- **Swaps work:** all eye colors, and Smoke, a dark gray coat, come from the Ink art by palette swap, with no extra drawing.
- **Swaps don't work for Snow.** Art painted for a black cat puts light highlights on a dark base. A white cat needs dark shadows on a light base, so Snow needs its own shading pass from the illustrator.
- **Ginger and Calico need extra layers:** a stripes layer and a patches layer.
- **Missing art is hidden, not shown as broken:**
  - Until a coat's art (shading pass or markings) is delivered, that coat is hidden from Settings.
  - Until accessory art is delivered, the Accessories row is hidden.
- **Saved selections:** if a user's saved coat is hidden, the app falls back to Ink. A hidden accessory falls back to None.

## 7. The app side (what Claude builds)

Behavior and timing don't change: the brain, moods, idle actions and typing logic stay the same. **The animation layer does change** so the legs can be real legs. Today `CatAnimator.foreleg()` draws each leg as a bowed curve with no elbow and no wrist, and the two-bone IK in `CatKit/Rig/TwoBoneIK.swift` is used only by its tests. **[call]**

0. **Animation changes.**
   - **New channels:** `Pose` gains a paw state per paw (`flat`, `curled`, `pads`, `groom`) and a paw lift amount, so the lift between taps is an explicit, visible motion rather than a 50–90 ms dip baked into the target.
   - **Real joints:** forelegs are solved with real two-bone IK, from shoulder to elbow to wrist, with the paw placed after the wrist.
   - **Layout-relative targets:** paw targets in clips such as groom, wave, sleep, stretch and cover-eyes become positions relative to layout anchors (eyes, mouth, shoulders, rest paws) read from the art. Today they are hard-coded canvas points.
   - **Retuning:** pose values are retuned to match the illustrator's pose sheet.
   - **Fallback:** today's code-drawn renderer keeps working from the same `Pose` and ignores paw states. It's only a development fallback, so changes to its look don't matter.
1. **Template generator.** It writes `docs/art/catav-template.svg` from `CatLayout` and `KeyboardGeometry`: the canvas at 5×, the keyboard drawn in place, a guide for every pivot, named empty layers and the palette swatches. If the layout changes, regenerating the template keeps the illustrator in sync.
2. **Art importer (a new CLI target, like `catsnap`).** It reads the illustrator's SVG and checks it:
   - Every required layer ID and pivot is present.
   - No forbidden SVG features are used.
   - Palette tokens are used only on token parts.

   It reports every problem at once, then writes an art bundle into the app's resources. The bundle holds one SVG per part, plus a manifest of each part's bounds, pivot, stacking order and token use. The pivots it reads update the rig's layout, so the joints match the drawing.
3. **Illustrated renderer.** A second implementation of the cat-drawing part of `CatRenderer`, driven by the same `Pose`:
   - **Parts.** Each part is a `CALayer` whose image is rendered from its SVG at the panel's real pixel scale and cached per coat, eye color and size. Images re-render only when the size, scale or theme changes, never per frame.
   - **Continuous channels** map to transforms:
     - breathing, lean and squash go to the body;
     - head offset and tilt go to the head;
     - `earL` and `earR` go to the ears;
     - gaze moves the iris and pupil, and the pupil channel squeezes the pupil into a slit;
     - `eyeOpen`, `lidTilt` and `eyeSmile` move the lids;
     - whiskers, purr and tail angles drive their parts.
   - **Discrete states** cross-fade over about 80–120 ms:
     - closed or happy eyes;
     - mouth shapes;
     - paw states: flat, curled, pads, groom.
   - **Legs.** Two-bone IK (item 0) places the shoulder, elbow and wrist. `upperarm` and `forearm` lie along their bones, and the forearm shortens with depth. The paw sits at the target and squashes slightly when pressing (existing `press` channel).
   - **Shared pieces.** The keyboard, bubbles, "z"s and contact shadows stay shared with the current renderer.
4. **Placeholder art and fallback.** A simple placeholder SVG built on the template runs the whole pipeline before the real art arrives. It's used for development only and never ships. If no art bundle is present, the app falls back to today's code-drawn cat, so builds always work.
5. **Review tooling.** `catsnap` gains two things:
   - videos of every scenario, rendered with ffmpeg as MP4;
   - an "in-app pose sheet": the eight key poses rendered by the real rig, laid out like the illustrator's sheet for side-by-side comparison.

   These go to the user and the illustrator at milestone 4.
6. **Tests.**
   - Importer: catches missing IDs, bad pivots, forbidden features and token misuse.
   - Palette swap: produces the expected colors.
   - Manifest: round-trips.
   - Renderer: maps each pose channel to the expected layer transform or state.
   - Snapshot smoke tests in `catsnap`.
7. **Energy.** Check against today's numbers: about 0.7% CPU asleep and 4.5% typing, in Release. Image layers moved by transforms should cost the same or less than today's shape layers.

**Order.** **[call]** Everything in this section is built now, against the placeholder art, while the illustrator works. That includes the animation changes and the illustrated renderer. Milestone 1 then starts with the template and references in hand, the fix-round videos come from the real rig, and when the art arrives all that's left is importing it and tuning it.

## 8. Finding the illustrator (for the user)
- **Where to look:** Dribbble, Behance, Upwork or Fiverr Pro. Search for "2D character illustrator" with **"cut-out", "rigged", "Spine" or "Live2D"** experience. People who have drawn rig-ready characters already know about overlapping joints and separate parts.
- **What to send:** `docs/art/illustrator-brief.md`, the template SVG and the reference photos.
- **Quotes and contract:** get 2–3 quotes, per milestone. The contract assigns full commercial rights to the art and source files, and states that the design is original.

## 9. Left to the builder
- Render SVG parts at runtime with `NSImage`, or pre-render them with `rsvg-convert` at build time, whichever matches visually and meets the energy targets. Exact cache sizes.
- Cross-fade durations, the forearm-shortening curve and the paw squash amount, tuned against the fix-round videos.
- Where the importer writes the bundle, and the bundle's format details.
- How the illustrated renderer shares code with today's `CatRenderer` (protocol, subclass or composition).

## 10. Calls Claude made (for the user to check)
- **No new animation runtime:** the app keeps its own Core Animation rig, with no Rive, Spine or Lottie (§2).
- **Sleeping body and heads:** a `body-sleep` alternate is requested as a fallback, and `head-sleep` and `head-yawn` alternates are part of the base commission (§6.3).
- **Real-leg animation:** `Pose` gains paw states and lift, legs use real two-bone IK, and clip targets follow the art's layout (§7 item 0).
- **Expanded palette tokens:** they cover whiskers, mouth and eye lines, creases and rim, not just fur and iris (§6.2).
- **Everything before the art:** the whole app side, including the renderer, is built against placeholder art before the illustrator delivers (§7).
- **Keyboard proportions:** the keyboard stays the same size and place. The cat is drawn to fit it, with paws about two keys wide.
