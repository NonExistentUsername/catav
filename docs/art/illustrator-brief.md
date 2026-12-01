# Character brief: a small black cat that types

Thank you for considering this project. Everything you need is in this folder:

- this brief;
- `catav-template.svg`, the drawing template;
- `references/`, real-cat reference photos, with their credits in `references/CREDITS.md`.

## 1. The product

Catav is a Mac app. A small cat sits in a corner of the screen, above all other windows, behind a tiny keyboard. It presses exactly the keys the person is typing, and when they stop it behaves like a real cat: breathing, blinking, washing a paw, yawning and falling asleep. It's usually shown 140–240 points wide, roughly the size of a large app icon.

We need the cat drawn as **separate parts**, so the app can animate it with a skeleton: rotating ears, a head that tilts, legs that bend at the shoulder, elbow and wrist, paws that change shape, and a tail that curls. The animation is done in the app. You don't need to animate anything.

## 2. Art direction

**Natural, slightly stylized, kitten-cute.** Real cat anatomy and fur logic, simplified into clean shapes with soft, painterly shading. It shouldn't be a traced photo or a cartoon mascot. Think "an Apple product illustration of a real kitten".

- **Proportions:** kitten-like. The head is large compared with the body, the eyes are large and set slightly low, the muzzle is short, and the ears are big.
- **No outlines.** Form comes from value and soft shading. A faint rim light may separate the dark fur from the dark keyboard and from dark wallpapers.
- **Coat "Ink":** black fur with cool, slightly blue-violet highlights. Gold eyes with real depth in the iris. A dusty mauve nose and inner ears. Use the palette swatches in §7.

### Measured from photos of real cats and kittens (front view, lying with paws forward)

These numbers matter more than anything else in this brief. Earlier attempts failed because the paws and legs didn't look real.

- **Paw width** is about **0.28–0.33 × the head's width**. In the template, that means a paw covers about **two keys**, as a real cat's paw does on a laptop.
- **Paws seen from the front:** wider than they are long, soft and slightly flat. The front edge shows **four toe bumps**; the middle two are larger and slightly further forward. Short creases between the toes appear **only at the front edge**. The dewclaw sits higher, on the inner side of the wrist, and is barely visible.
- **Forearms:** thick, furry columns, about **0.85 × the paw's width**. Fur hides almost all of the wrist's narrowing.
- **At rest,** the paws sit side by side, almost touching, under the chin and slightly turned in.
- **Elbows** tuck back beside the chest. From the front, the upper arm is mostly hidden, and the forearm comes forward from under the chin.

See `references/`, especially `kitten-front.jpg` and `tabby-front.jpg`.

### Do
- Make the cat read clearly at 180 pt. Check your work at that size often.
- Suggest soft fur edges through the shape of the silhouette, not with individual fur strokes.
- Give it expressive eyes, and make the paws as charming as the face.

### Don't
- Outlines, sticker borders or texture noise.
- Heavy gradients that make it look like 3D plastic.
- Thin tube-like legs, ball-shaped paws, or toe lines that read as claws.
- Anything resembling an existing character (for example Bongo Cat). The design must be original.

## 3. Milestones (quoted and paid per milestone)

1. **Style sketches.** Three takes on the head, plus one pair of resting paws. We pick one.
2. **Key pose sheet.** The whole cat behind the keyboard, drawn on the template, in eight poses, first rough and then final:
   1. resting, paws side by side;
   2. pressing a key in the middle of the keyboard;
   3. reaching the far-left `Q` key;
   4. a paw lifted between taps;
   5. asleep, chin on the paws, tail tucked;
   6. covering its eyes with both paws (pads toward the viewer);
   7. being petted: happy squint, purring;
   8. mid-yawn.
3. **Rig-ready parts.** Every part in §5, drawn on the template, named and pivoted as described.
4. **One fix round.** We send you videos of your cat moving in the app. You fix anything that breaks in motion, such as joint seams, overlaps or silhouettes.

**Optional add-ons, priced separately (please quote each one):**
- **Snow (white) coat:** a shading pass for a white cat, delivered as layers named `coat-snow-…`.
- **Ginger:** tabby stripes as `marks-ginger-…` layers.
- **Calico:** patches as `marks-calico-…` layers.
- **Four accessories,** each as `acc-<name>` layers: headphones (`acc-headphones`), scarf (`acc-scarf`), bow tie (`acc-bowTie`) and glasses (`acc-glasses`).

## 4. Files and format

- **Template:** `catav-template.svg` is 1000 × 860 px. It shows the keyboard (a guide, not something to draw), an empty named layer for every part, a red marker circle for every pivot, and the palette swatches along the bottom. The cat sits behind the keyboard, seen from the front and slightly above.
- **What to deliver:**
  - **One layered SVG** that uses exactly the template's layer IDs (names). Keep the `template-…` layers as they are.
  - **Your source file** (Figma, Illustrator or Affinity).
- **Allowed:** filled paths, linear and radial gradients, opacity, and clip paths.
- **Not allowed:** SVG filters (blur, drop shadow), embedded bitmaps, text, and blend modes. Draw soft shadows as gradient shapes. This keeps every part looking the same in the app as in your file.
- **Colors:** on every fur part (body, chest, heads, ears, muzzle, legs, paws, tail, whiskers), and on the irises and eyelids, use **only the palette swatches** (§7), including inside gradients. The app recolors the cat by swapping exactly these values.
  - **Exceptions:** the pink toe pads on `paw-pads-…`, and the open mouth (inside, tongue, fangs) within `head-yawn`; the fur of `head-yawn` still uses the swatches. Pupils, eye highlights, and the separate mouth and tongue parts can use any color.
  - **Formats:** hex, `rgb()`, `rgba()` and simple CSS class styles (as Illustrator exports them) are all fine.
- **Pivots:** keep one marker circle per pivot, with the same ID. Move it to the exact joint in your drawing. The app reads these markers and builds its skeleton from them.
- **Joints:** wherever two parts rotate against each other (shoulder, elbow, wrist, ear base, neck, tail segments), let each part continue past the joint with a rounded, fur-covered end. No gap or seam should appear when a part rotates up to ±35°.
- **Alternates:** several parts are alternates of each other, such as the four paw shapes or the eye states. Draw each one in place, overlapping the others. The app shows one at a time.

## 5. Parts (layer IDs)

**`-L` is the left side of the picture** (the cat's own right side), and **`-R` is the picture's right**. The import check rejects a file with the sides swapped.

Draw the head, face, body and tail in the resting pose. **Draw the legs differently:**
- each upper arm and forearm hangs **straight down at full length** from the shoulder (as in the template);
- **every paw drawing (all four shapes) attaches at the wrist**, at the end of that straight forearm, overlapping each other.

The app bends the legs and moves the paws to the keys itself. The resting position of each paw is only marked, with `anchor-paw-rest-…`. The template lists the layers back to front.

**Tail:** `tail-1` … `tail-6`, from root to tip. Draw them straight, with rounded overlapping joints; the app curls the tail by rotating the segments.

**Body:**
- `body`: the torso, mostly hidden behind the keyboard.
- `body-sleep`: the curled, sleeping torso.
- `upperarm-L`, `upperarm-R`: shoulder to elbow, mostly hidden behind the chest.
- `chest`: the front fur, drawn over the upper arms.

**Forelegs, each side:**
- `forearm-L`, `forearm-R`: drawn straight, at their full length, from elbow to wrist. The app shortens them to show depth when the paw is close to the body.
- `paw-flat-L`, `paw-flat-R`: resting or pressing, toes forward.
- `paw-curled-L`, `paw-curled-R`: lifted between taps, wrist bent, toes tucked.
- `paw-pads-L`, `paw-pads-R`: pink toe beans and the central pad toward the viewer, used for waving and covering the eyes.
- `paw-groom-L`, `paw-groom-R`: the paw raised to the mouth, seen side-on, for washing.

**Head:**
- `ear-L`, `ear-R`: outer and inner ear together, pivoting at the base.
- `head`: the head base, with cheeks and fur silhouette.
- `head-sleep`: the whole head **including the ears**, lowered onto the paws (more forehead, less chin), with the eyes closed. Draw it **exactly where it ends up** in the sleeping pose; the app doesn't move it further. It replaces `head`, the ears and the face parts.
- `head-yawn`: the whole head **including the ears**, tipped back with the mouth wide open, drawn where it ends up. It also replaces `head`, the ears and the face parts.
- `muzzle`, `nose`.
- `whiskers-L`, `whiskers-R`.

**Eyes, each side** (`eye-L-…` and `eye-R-…`):
- `socket`: the dark eye shape. The parts below are clipped to it.
- `iris`: uses the `iris` / `irisDark` swatches.
- `pupil`: drawn **round**. The app squeezes it into a slit.
- `glint`: the highlight.
- `lid-upper`: a fur-colored lid that slides down over the eye. It also tilts for a drowsy look, so give it a natural edge shape.
- `lid-lower`: rises a little for a content "smile" squint.
- `closed`: the line of a closed, sleeping eye.
- `happy`: the "^" curve for petting.

**Mouth:**
- `mouth-closed`.
- `mouth-open`: a small meow.
- `mouth-yawn`: wide open, with fangs and tongue.
- `tongue-lick`: for grooming.

## 6. Pivots (marker IDs)

| Marker | Put it at |
|---|---|
| `pivot-body` | the base of the body, where it leans from |
| `pivot-head` | the neck, where the head tilts from |
| `pivot-ear-L`, `pivot-ear-R` | the base of each ear |
| `anchor-eye-L`, `anchor-eye-R` | the centre of each eye |
| `anchor-mouth` | the centre of the mouth |
| `pivot-shoulder-L`, `pivot-shoulder-R` | the shoulder joints (top of `upperarm`) |
| `pivot-elbow-L`, `pivot-elbow-R` | the elbows (end of `upperarm`, top of `forearm`) |
| `pivot-wrist-L`, `pivot-wrist-R` | the wrists (end of `forearm`, where every paw drawing attaches) |
| `anchor-paw-rest-L`, `anchor-paw-rest-R` | where the centre of each paw sits in the resting pose (a marker only; the paw drawings attach at the wrist) |
| `pivot-tail-1` … `pivot-tail-6` | the start of each tail segment |
| `pivot-tail-tip` | the tip of the tail |

## 7. Palette swatches

Use these exact values. They are also in the template's bottom strip.

| Swatch | Value | Used for |
|---|---|---|
| furBase | `#1E1E21` | main fur |
| furLight | `#2B2A30` | lit fur |
| furShadow | `#141417` | shadowed fur |
| furRim | `#6E6884` | faint rim light on the silhouette |
| iris | `#E9D85A` | iris |
| irisDark | `#AFA244` | iris depth or edge |
| nose | `#4A3A40` | nose |
| earInner | `#3B3036` | inside of the ears |
| whisker | `#C9C6D3` | whiskers |
| mouthLine | `#5A5A60` | the mouth line |
| eyeLine | `#8E8E93` | closed-eye and happy-eye lines |
| toeCrease | `#0B0B0D` | creases between the toes |

## 8. Acceptance

- **Pose sheet:** the eight key poses look right to us at full size and in a preview at 180 pt.
- **File check:** your SVG passes our import check. That means no missing layers or pivots, no forbidden features, and only palette colors on fur parts. You can send work in progress at any time, and we reply with the exact list of problems.
- **In the app:** each key pose rendered by the app matches your pose sheet. In the fix-round videos, no joint shows a seam or gap through its full range of motion.

## 9. Rights

The product will be sold. By delivery, you assign us **full commercial rights** to the artwork and the source files, and you confirm that the design is original and doesn't copy any existing character. The reference photos are for proportions only: please don't trace or reproduce them.
