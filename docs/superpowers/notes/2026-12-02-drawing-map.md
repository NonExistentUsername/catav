# Phase 2 drawing map: what `catav-draw` has to reproduce

Written 2026-12-02 against `main` @ 05efa00. It is read-only research: nothing in the repo was changed.
Paths are relative to the repo root. "L" means line numbers. "verify" marks something the code can't settle without running it.

---

## 1. Inventory

### 1.1 `CatKit/Render/*`: 2,090 lines (2,007 without `CatLayout`)

| File | Lines | What it draws |
|---|---|---|
| `CatKit/Render/CatRenderer.swift` | 1076 | The whole cat and the layer tree. Rim light, body, tail, head, ears, eyes, mouth, whiskers and forelegs. Ground shadows, key pop-ups and the Zzz. Prop containers, prop lifecycle, lighting and night, and ducking masks. |
| `CatKit/Render/KeyboardLayers.swift` | 294 | Keyboard body, lip, highlight, F-strip and keycaps with labels. Key shades, underglow, pressed and lit keys, and the backlight legends. |
| `CatKit/Render/LayerKit.swift` | 250 | Layer factories (`group`, `shape`). Transforms about a point, `ellipse`, `upright` (text flip). Path builders: `taperedLimb`, `rails`, `limbEdge`, `taperedStroke`, `mitten`, `curve`. |
| `CatKit/Render/CatTheme.swift` | 213 | `FurColor`, `EyeColor`, `Accessory`, `KeyboardFinish`, `RGBA` (sRGB), `CatPalette`, `CatTheme.palette`, `CatPalette.dimmed(by:)`. |
| `CatKit/Render/AccessoryLayers.swift` | 107 | Theme accessories: headphones, glasses, scarf (masked to the body) and bow tie. |
| `CatKit/Render/HeadphonesArt.swift` | 33 | Headphones art, shared by the theme accessory and `HeadphonesDrawing`. |
| `CatKit/Render/PropLayers.swift` | 34 | `PropPart` and the `PropDrawing` protocol. |
| `CatKit/Render/CatLayout.swift` | 83 | Geometry only. Already ported as `rust/catav-core/src/layout.rs`. |

### 1.2 Drawing parts of `CatKit/View/CatView.swift` (346 lines)

Most of the file is session logic. These are the drawing-relevant parts:

- **Layer host:** L99–103 (`layer = CALayer()`, adds `renderer.rootLayer`).
- **Layout:** `layout()` and `viewDidChangeBackingProperties()` at L116–124 call `renderer.layout(bounds:scale:)` with `window?.backingScaleFactor ?? 2`.
- **Display link:** L126–143, plus `adjustFrameRate` at L271–279 (per-mode `FrameRatePreference`). The first key after a nap bumps it to 30–60 at L167–170.
- **`snapshot(scale:)` at L217–226:** an sRGB, 8-bit, `premultipliedLast` `CGContext`, then `renderer.layout(bounds:, scale:)`, `ctx.scaleBy`, and `rootLayer.render(in: ctx)`. This is what catsnap and the tests use.
- **`portrait(theme:pixels:)` at L229–237:** a 200×172 manual cat advanced 0.6 s, cropped to (56,12,88,88). Settings swatches use it (`Catav/UI/Settings/SettingsView.swift:197`).
- **`step(to:render:)` render section at L257–268:**
  - `renderer.apply(frame.pose)`;
  - pressed keys diffed into `setKey`;
  - `frame.landedKeys` becomes `renderer.pop(text, over:)` when the text is ≤ 0.3 s old.
- **Pop-up text:** `popupText` and `popupTTL = 0.3` at L30–31, recorded in `handle(_:)` at L163–166. `popupLabel(for:)` at L296–308 returns trimmed characters (first 2), else the cap's symbol, else `"esc"`.
- **Not drawing, but nondeterministic:** `runDemo` at L312–331 uses `Double.random` (system RNG) at L321.

### 1.3 `PropDrawing` classes and layer-building code in modules

The "Drawing lines" column is the span of the drawing class or classes inside the file. The rest of each file is logic that was already ported. The Rust column is where that logic lives (`rust/catav-core/src/…`).

| Prop (catalog order) | Swift file (total) | Drawing lines | Anchors | Rust logic file |
|---|---|---|---|---|
| `capsLockLight` | `CatKit/Behavior/CapsLockLight.swift` (40) | L17–40 (24) | onKeyboard | `behavior/caps_lock_light.rs` |
| `copyChip`, `pasteRipple` | `CatKit/Modules/Reactions/CopyChip.swift` (81) | L31–81 (51), two classes | leftPaw / onKeyboard | `modules/reactions/copy_chip.rs` |
| `popcornBucket` | `CatKit/Modules/Popcorn/PopcornBucket.swift` (220) | L19–220 (202) | scene + leftPaw | `modules/popcorn/popcorn_bucket.rs` (with `stage`) |
| `teaMug` | `CatKit/Modules/Popcorn/TeaMug.swift` (208) | L18–208 (191) | scene + leftPaw | `modules/popcorn/tea_mug.rs` (with `CX`, `grip`) |
| `headphones` | `CatKit/Modules/Headphones/HeadphonesProp.swift` (49) | L15–49 (35) | head | `modules/headphones/headphones_prop.rs` |
| `santaHat` | `CatKit/Modules/Christmas/SantaHat.swift` (108) | L17–108 (92) | head | `modules/christmas/santa_hat.rs` |
| `fallingSnow` | `CatKit/Modules/Christmas/FallingSnow.swift` (81) | L17–81 (65) | backdrop + foreground | `modules/christmas/falling_snow.rs` |
| `settledSnow` | `CatKit/Modules/Christmas/SettledSnow.swift` (108) | L21–108 (88) | onKeyboard + leftEar + rightEar | `modules/christmas/settled_snow.rs` |
| `garland` | `CatKit/Modules/NewYear/Garland.swift` (186) | L22–186 (165) | onKeyboard | `modules/new_year/garland.rs`, `garland_lights.rs` (the whole of `GarlandLights.swift`) |
| `holidayScarf` | `CatKit/Modules/NewYear/HolidayScarf.swift` (160) | L18–160 (143) | neck | `modules/new_year/holiday_scarf.rs` |
| `fireworks` | `CatKit/Modules/NewYear/Fireworks.swift` (242) | L23–242 (220) | backdrop + foreground | `modules/new_year/fireworks.rs`, `fireworks_schedule.rs`, `new_year_clock.rs` |
| `countdown` | `CatKit/Modules/NewYear/Countdown.swift` (40) | L21–40 (20); no layers, lighting only | — | `modules/new_year/countdown.rs` |
| `sparkler` | `CatKit/Modules/NewYear/Sparkler.swift` (122) | L40–122 (83) | rightPaw | `modules/new_year/sparkler.rs` |
| `keyboardBacklight` | `CatKit/Modules/Backlight/KeyboardBacklightProp.swift` (46) | L24–46 (23); no layers, lighting only | — | `modules/keyboard_backlight/keyboard_backlight_prop.rs` (+ `KeyboardBacklightModule::shown`) |
| `foodBowl`, `litterPuffs`, `paperClip` | `CatKit/Modules/Routines/RoutineProps.swift` (298) | `FoodBowlDrawing` L35–169 (135), `LitterPuffsDrawing` L171–226 (56), `PaperClipDrawing` L241–298 (58) | foreground / scene / scene | `modules/routines/routine_props.rs` |
| `nightLight` | `CatKit/Modules/NightEyes/NightLight.swift` (28) | L19–28 (10); no layers, `SceneLight` only | — | `modules/night_eyes/night_light.rs` (+ `NightEyesModule::DIM = 0.55`) |
| `chargingBolt` | `CatKit/Modules/Battery/ChargingBolt.swift` (54) | L21–54 (34) | scene | `modules/battery/charging_bolt.rs` |

That is 20 props and about 1,695 lines of prop drawing. Catalog order is the stacking order inside a container (§2.4). It comes from `standardModules` (`CatKit/Behavior/StandardCatalog.swift:9`) and the module `add(prop:)` order: capsLockLight, copyChip, pasteRipple, popcornBucket, teaMug, headphones, santaHat, fallingSnow, settledSnow, garland, holidayScarf, fireworks, countdown, sparkler, keyboardBacklight, foodBowl, litterPuffs, paperClip, nightLight, chargingBolt. The Rust `add_prop` calls are in the same order.

**Motion layers are not drawing and are already ported.** They change `PropPose` or the pose after `PropsLayer`:

- `SnowShakeLayer` → `christmas/snow_shake_layer.rs` (changes the `settledSnow` fill, head tilt and ears);
- `SnackMotionLayer` → `popcorn/snack_motion_layer.rs` (`drop`, `holding`);
- `HeadphonesMotionLayer` → `headphones/headphones_motion_layer.rs` (`shown`);
- `DozeBobLayer` → `dozing/doze_bob_layer.rs`;
- `MusicBobLayer` → `music/listening_modes.rs`.

**Already in Rust and usable by `catav-draw`:**

- `layout.rs` (`CatLayout`, including `keyboard_base`, `canvas_rect`, `leaned`, `depth`, `lean_angle`);
- `keyboard/keyboard_geometry.rs` (`keys`, `strip_rect`, `strip_target`, `cap`, `symbol`), `keyboard/us_key_labels.rs`, `keyboard/demo_keys.rs`;
- `animation/pose.rs` (`Pose`, `PawPose`);
- `animation/layers/props_layer.rs` (`PropPose`, `POP_IN`, `SLIDE_AWAY`, `SLIDE_DISTANCE`, `ease_out`, `overshoot`);
- `cat.rs` (`CatFrame{output, pose, pressed_keys, landed_keys}`);
- `random.rs` (SplitMix64 plus Swift's `Double.random(in:using:)`, which every seeded drawing needs);
- `geom.rs`;
- `GarlandLights::SETS` and `brightness`;
- `FireworksSchedule::night`, `LIFE`, `PALETTES`.

**Not in Rust yet:**

- `CatTheme`, `FurColor`, `EyeColor`, `Accessory`, `KeyboardFinish`, `RGBA` (+ `mix`), `CatPalette`, `dimmed(by:)`;
- `PropScene`, `PropAnchor`, `PropPart`, `KeyboardLighting`, `SceneLight`;
- color constants: `Countdown.color 0xFFE7A3`, `CapsLockLightDrawing.color 0x3BE36B`, `KeyboardLayers.glow 0xF3F7FF`, `litLabel 0x2B2210`.

`FireworksSchedule::first_after` is `pub(crate)` at `fireworks_schedule.rs:124`, so a separate crate can't call it.

---

## 2. How rendering works today

### 2.1 Pipeline

1. `CatView.step` (L242) calls `Cat.step(dt, now)`.
2. Inside it, `CatBrain.tick` returns `BrainOutput.props: [PropState]` (`{id, fill, variant}`, `CatKit/Behavior/Props.swift:12–22`), produced by each `Prop.state` and `variant`.
3. `CatAnimator.step` (`CatKit/Animation/CatAnimator.swift:40–68`) runs the layers in `LayerSpec.standard` order (`AnimationLayer.swift:108–123`, ending with `props`), then the module layers. It builds an `AnimationFrame{pose, pressedKeys, landedKeys, …}` (`AnimationLayer.swift:83–97`).
4. `PropsLayer.apply` (`CatKit/Animation/Layers/PropsLayer.swift:49–71`) turns `PropState` into `PropPose{id, fill, shown, drop, holding, leaving, clock, variant}` (L5–33):
   - `shown` uses the 0.25 s overshoot pop-in, or ease-out under Reduce Motion;
   - `leaving` runs 0…1 over 0.35 s;
   - `clock = ctx.now`, the brain's time;
   - leaving props come from a Dictionary, so their order is not stable.
5. `CatFrame.pose` goes to `renderer.apply(pose)` (`CatRenderer.swift:540–728`). Then `setKey` runs for the pressed-key diff, and `pop` for landed keys.

### 2.2 Layer tree (back to front)

Every part layer is canvas-sized (200×172), anchored at (0,0) and drawn in canvas coordinates (y down) (`LayerKit.swift:3–28`).

- `rootLayer`
  - `canvas`: transform `scale(k, −k)`, positioned at `(0, bounds.height)` (L419–437)
    1. `propsBackdrop` (anchor `.backdrop`)
    2. `shadowGroup`: `ambientShadow` and `contactShadow`. Shadow-only shape layers with a `shadowPath`, `shouldRasterize = true`. Never masked. (L141–154, L806–816)
    3. `lower` (masked by `lowerCut` while ducking)
       - `rimGradient`: a canvas-size axial gradient. Its mask is `rimMask` = `rimTail`, `rimBody`, `rimHeadGroup[rimEarL, rimEarR, rimHead]`, black strokes 2.6 wide (4.0 with Increase Contrast). (L160–188, L873–875)
       - `tailFill` (L190)
       - `bodyGroup` (per-frame transform `bt`):
         - `bodyShape`;
         - `bodyPatches` (masked to `bodyPath`);
         - `chest`;
         - `bodyVolume`: axial gradient masked by `bodyPath` (L787–804);
         - `accessories.neck`;
         - `propsNeck`.
    4. `propsScene` (anchor `.scene`)
    5. `keyboard.container` (§2.6)
    6. `propsOnKeyboard`
    7. `upper` (masked by `upperCut` while ducking)
       - `headGroup` (transform `ht`):
         - `earL[earLShape, earLInner, propsEarL]` and `earR[…]`;
         - `headShape` (fill fur, stroke `chinLine` 0.9);
         - `headPatches[A, B]` (masked by `headPath`);
         - `headVolume`;
         - `stripes`, `muzzle`;
         - `mouthOpen`, `tongue`, `fangs`;
         - two eye groups, each `[glow (shadow), content (masked to the iris ellipse)[iris, pupil, glint, glint2, lowerLid, lid, lidEdge]]`;
         - `closedEyes`, `happyEyes`;
         - `nose`, `mouthClosed`;
         - `whiskersL`, `whiskersR`;
         - `accessories.head`;
         - `propsHead`.
       - `armsGroup[container(left), container(right)]`. Each container is a `fill` gradient masked by `[limbMask, pawMask]`, an `edge` stroke masked by `edgeMask`, and `toes`. Sorted by `zPosition = paw.target.y` (L683).
       - `propsPawL`, `propsPawR`: per-frame translation = paw target − rest paw (L1008–1010).
    8. `fx`: pop-up bubbles and Zzz
    9. `propsForeground`

### 2.3 What updates when

**Every `apply(pose)`** (inside `CATransaction` with actions disabled, L540–545):

- `ducked(pose)` (L957–985) adds `duck·104` to body lift, head and paws. It sets or clears the `upper` and `lower` masks: a rect from y −200 down to the keyboard top + 1.5 + 8·(1 − smoothstep). The path is rewritten only when it changes.
- `applyProps` (L1005–1046).
- Body transform:
  - `scale(1 + .012·breath + .06·squash, 1 + .022·breath − .18·squash)` about `bodyBase`;
  - rotation `leanAngle` about `bodyBase`;
  - translation `(lean·.25, lift)`;
  - the same transform is copied to `rimBody`.
- Tail polygon from `taperedStroke`, set on `tailFill` and `rimTail`.
- Head rotation and offset, copied to `rimHeadGroup`. Ear rotations and translations, copied to the rim ears. Whisker rotations.
- Eyes:
  - group scale;
  - pupil, glint and glint2 paths;
  - lid, lid-edge and lower-lid paths;
  - lid tilt rotation;
  - `lidEdge` opacity 0.45 or 1;
  - lower lid hidden below 0.02, eye group hidden below 0.1;
  - `happyEyes` and eye group opacity;
  - `closedEyes` hidden.
- Mouth: open path via `addArc(tangent1End:…)`, tongue and fangs, hidden flags.
- Arms, per paw (L675–725):
  - `zPosition`;
  - limb path (`taperedLimb`);
  - paw path: an ellipse, or `mitten` (built with `union`) when raised;
  - gradient colors, start and end points (unit space = point / canvas size);
  - edge path (`limbEdge`, or `limb.union(mitten)` when raised), stroke color and width;
  - `edgeMask` rect;
  - toe path.
- `updateZzz` (L731–738).

**On change only:**

- `layout(bounds:scale:)` (bounds or backing scale);
- `applyPalette` (theme change, or night crossing a 1/32 step). This recolors everything, and `accessories.apply` **rebuilds** the accessory layers (`AccessoryLayers.swift:18–28`);
- `setGeometry`: keyboard rebuilt, all prop drawings dropped and remade next frame (L449–457);
- `setLabels`;
- `setKey`: per pressed-key change, from the `CatView` diff.

**Keyboard lighting:** computed every frame. `KeyboardLayers.setLighting` (L96–110) touches layers only when the level changes by more than 0.001 or the lit set changes. Legends are recolored only on 1/16 steps (L102–103).

**Static:** ground shadows, `bodyPath` and `headPath` shapes, stripes, muzzle, nose, closed-eye arcs, whisker paths, keyboard paths and colors.

### 2.4 `PropDrawing` lifecycle

The protocol is in `CatKit/Render/PropLayers.swift:17–34`:

- `parts: [PropPart{anchor, layer}]`;
- `apply(PropPose)`;
- `retheme(CatTheme)`, default no-op;
- `lighting: KeyboardLighting?` and `sceneLight: SceneLight?`, read after `apply`.

`makeDrawing(PropScene)` is on `Prop` (`Props.swift:95`). `PropScene{layout, geometry, keyboard = layout.keyboardBase(geometry)}` provides `keyRect(code)` (L46–62).

In `CatRenderer.applyProps` (L1005–1046):

1. **First sight of an id in `pose.props`:** `catalog.props[order].makeDrawing(PropScene(...))`, then `retheme(theme)`, then `setContentsScale`. Each part is inserted into its anchor container in **catalog order**, via a `catavPropOrder` key on the layer (L1048–1059). That is why the Santa hat stays over headphones put on later. Drawings are cached in `propDrawings` and **never destroyed** except by `setGeometry`.
2. **Every frame:** for each prop in `pose.props`, its parts are un-hidden and `drawing.apply(p)` runs. Drawings not in `pose.props` have their parts hidden, and the drawing and its state are kept.
3. **Keyboard:**
   - `backlight = max` over props of `lighting.backlight`;
   - lit keys are merged in `pose.props` order, later winning;
   - result goes to `keyboard.setLighting`.
4. **Scene light:** `setNight(max over props of sceneLight.night)`, quantized to 1/32 (L859–865).
5. **Neck:** if any shown prop has a `.neck` part, the theme's `accessories.neck` is hidden (L1043–1045).
6. **`setTheme`:** calls `retheme` on every cached drawing (L439–447). The theme-dependent drawings are:
   - `HeadphonesDrawing`, which rebuilds its layers and draws nothing when the theme already wears headphones;
   - `CopyChip`/`PasteRipple` (iris color);
   - `CountdownDrawing` (`kbKey`).

### 2.5 Night dimming and keyboard lighting

- **Night.** `NightLightDrawing.apply` sets `SceneLight(night: 0.55·fill·fade)` (`NightLight.swift:24–27`). `setNight` quantizes it to 1/32 and calls `palette = theme.palette.dimmed(by: q)`, then `applyPalette`.
  - `dimmed` (`CatTheme.swift:74–91`) mixes fur, face, keyboard, accessory, rim, lid-edge and volume colors toward black by `n`, keeping alpha.
  - Not dimmed: iris, pupil, glint, lidLine, keyDown/keyDownLabel, popupFill/Text, zzz, shadow, and every prop's own fixed colors.
  - The eye glow's layer opacity is `min(1, night/0.55)` (L908).
- **Keyboard.** `KeyboardLayers.paint` (L258–281) applies: pressed beats lit beats normal.
  - **Pressed:** fill and stroke `keyDown` (iris), label `keyDownLabel`, a key-shaped shadow in `keyDown` at 0.7, and the key translated down 0.7 (L125–127).
  - **Lit:** fill and stroke in the lit color, label `litLabel`, shadow in the lit color at 0.8.
  - **Normal:** `kbKey`/`kbKeyEdge`. The legend color is `mix(kbLabel, glow, legendStep)`; with light keycaps (luminance ≥ 0.5, Silver) the step is 0.
  - **Underglow:** shown when the backlight is above 0, opacity `0.3·level·(0.35 for light keys, else 1)` (L100–101, L242, L248).
  - **Release:** a key going up gets a 0.22 s ease-out `fillColor` `CABasicAnimation` (L116–121).

### 2.6 Keyboard tree and data

`KeyboardLayers.swift:59–64, 135–197` sets `container[lip, body, highlight, strip (opacity .55), underglow, keyShades, 13 strip slots, then per key in geometry.keys order: shape, label]`.

- **Body:** `body` is the rounded rect `keyboardBase` (corners 5.5×5), fill `kbBody`, stroke `kbEdge` 0.6. `lip` is the same rect offset +2.2.
- **Highlight:** a 0.6 line at the top + 0.7, white α 0.7 (light body) or 0.10.
- **Keycaps:** each is the cap rect inset (0.55, 0.45), rounded (1.7×1.5), stroke 0.35, with a `shadowPath` (radius 2.2).
- **Key shades:** one path of 0.5 lines at each cap's `maxY − 0.25`, black α 0.2, drawn **under** the keycaps.
- **Underglow:** one path of caps outset 0.7 with rounded corners 1.2, so neighbours overlap. Fill and shadow `glow`.
- **Labels:** `CATextLayer`, from `labels[code]` ?? `cap.symbol` ?? `USKeyLabels`. Font: `NSFont.systemFont`, 4.6 pt semibold for one letter or digit, else 3.4 pt (semibold for one character, medium for longer). Frame `(rect.minX, rect.midY − size·0.62, rect.width, size·1.3)`, centered and flipped upright (L199–210).
- **Label opacity by view width** (`CatRenderer.swift:435`): 0 below 160, 0.55 below 220, else 1. A pressed key's label is always 1.

### 2.7 Theme

`CatTheme{fur(5), eyes(4), accessory(none/headphones/scarf/bowTie/glasses), keyboard(spaceGray/silver/midnight), increaseContrast}` (`CatTheme.swift:115–129`). The palette is resolved in `CatTheme.palette` (L135–212).

**Increase Contrast** multiplies rim alpha by 2.2 and widens the rim stroke from 2.6 to 4.0. Calico gets patches, Ginger gets muzzle and stripes. Accessory colors are at L204–210.

**Accessories:**

- **Head** (inside `headGroup`, above the whiskers):
  - headphones: `HeadphonesArt.swift:7–32`. Band stroked 5.0 accent with 3.6 main on top; cups are rounded rects rotated ±0.25; iris dots;
  - glasses: `AccessoryLayers.swift:34–50`. Frame stroke 1.3; lens fill white α 0.07.
- **Neck** (inside `bodyGroup`):
  - scarf: L52–88. The group is masked by `bodyPath ∪ bodyPath.copy(strokingWithWidth: 1.6)`;
  - bow tie: L90–106.

### 2.8 Scale and sizes

- **Layout transform.** `layout(bounds:scale:)` sets `k = bounds.width / 200`, `canvas.position = (0, bounds.height)`, `canvas.transform = scale(k, −k)` and `contentsScale = scale·k` on every layer, including masks and the rasterized shadow group (L419–437).
  - The pop-up font is `max(9.5, 9/k)` canvas units, i.e. ≥ 9 pt on screen (L482).
- **App sizes:** `Catav/App/AppSettings.swift:5–17` gives widths 140 / 180 / 240 pt. Heights are `(w·172/200).rounded()`: 120 / 155 / 206.
- **Other views:**
  - Settings preview stage: 320 × 275.2 pt (`Catav/UI/Settings/BehaviorPreviewStage.swift:35`);
  - `CatPreview`: proposal width, default 240;
  - energy probe: Large.
- **catsnap:**
  - bounds are `size × size·172/200`, not rounded (`catsnap/main.swift:52`, `:117`);
  - `snapshot(scale: 2)` makes a `floor(W·2) × floor(H·2)` px bitmap;
  - the cat is **bottom-aligned**, and the top `frac(2H)` px is cut off. Canvas y maps to pixel row `2·k·y − frac(2H)`: −0.8 px at size 140 and 240, −0.6 at 180 and 480, −0.4 at 320, −0.2 at 360 (the default).
  - The Rust rasterizer must apply the same fractional offset and the same size truncation.

---

## 3. Core Animation and Core Graphics features used

Everything is a `CAShapeLayer`, a `CALayer` group, a `CAGradientLayer` (axial only) or a `CATextLayer`.

**Not used anywhere in `CatKit`** (grep): `CAEmitterLayer`, `CAReplicatorLayer`, `strokeStart`/`strokeEnd`, `compositingFilter`, `filters`, `backgroundFilters`, blend modes, `cornerRadius`/`masksToBounds`, `m34`/perspective, `allowsEdgeAntialiasing`, `fillRule` (so always non-zero), `isGeometryFlipped`, radial or conic gradients.

The only other uses of these are outside the cat:

- `catsnap/Icon.swift` uses a `CGGradient` radial for the app icon;
- `Catav/UI/MenuBarIcon.swift:25` uses `.destinationOut` for the menu bar glyph;
- SwiftUI `RoundedRectangle` appears in `Catav/UI`.

| Feature | Where | How often | What a tiny-skia version needs |
|---|---|---|---|
| **Shadow with `shadowPath`** (blurred, offset 0 except the pop-up) | ground `contactShadow` (r 1.5, α .35) and `ambientShadow` (r 6, α .18) at `CatRenderer.swift:806–816`, static; every keycap at `KeyboardLayers.swift:168–171` (r 2.2, α 0 / .7 / .8); underglow at `KeyboardLayers.swift:54–58, 189–194` (r 1.4, α .9, ~64 overlapping rects in one path); caps light at `CapsLockLight.swift:29–33` (r 2.4, α .55); chip at `CopyChip.swift:42–45` (r 1.8, α .7); pop-up at `CatRenderer.swift:503–507` (r 2, α .3, offset (0,1)) | Ground: once per geometry or scale. Keys: only pressed or lit ones are visible. Others: per frame while shown. | tiny-skia has **no blur**. Fill the path in a scratch pixmap or mask, apply a Gaussian (or 3× box) blur by hand, tint and composite **under** the layer's content, and multiply by the layer's opacity. The sigma-per-radius mapping under `render(in:)` must be fitted (§8). Shadow-only layers (ground) have no fill, so only the blur is drawn. |
| **Shadow without `shadowPath`** (from the content's alpha) | eye glow at `CatRenderer.swift:341–345` (fill iris α .35, r 3.2, α .95, layer opacity = night/0.55); charging bolt at `ChargingBolt.swift:41–44` (fill + 0.35 stroke, r 2, α .8); rocket heads at `Fireworks.swift:86–90` (r 1.6, α .9) | per frame while visible | Same, but blur the **rendered alpha** of the layer (fill and stroke) instead of a path. |
| **`CAGradientLayer` (axial)** | Renderer: `rimGradient` L182–187 (canvas-size, (0.15,0)→(0.85,1)); `bodyVolume`/`headVolume` L787–804 (sub-rect frames, vertical, 4 stops); arm fills L375–378 and L715–717 (2 stops, per-frame endpoints). Props: Santa hat ×3 (`SantaHat.swift:50–53, 87–90, 100–103`); settled snow ×3 (`SettledSnow.swift:42–45, 58–61`); holiday scarf sheen (`HolidayScarf.swift:124–128`); popcorn wall shade (`PopcornBucket.swift:138–144`) and one light per kernel (L207–217, 31 kernels); tea mug shade ×2 (`TeaMug.swift:133–137`); food bowl sheen (`RoutineProps.swift:71–75`) | 5 in the renderer, 48 in props | `LinearGradient` with `SpreadMode::Pad`. Start and end are in the layer's **unit space** mapped to its bounds, so build the shader in unit space with a `scale(w,h)`+`translate(frame)` transform (§8). Stops come from `locations`, or are evenly spaced. Colors are sRGB, possibly with alpha, and interpolation must be unpremultiplied (§8). |
| **Gradient as a mask** | tea-mug steam wisps: `holder.mask = fade` (`TeaMug.swift:154–158`, ×6) | per frame (paths change) | `Mask::from_pixmap(…, MaskType::Alpha)` of a rendered gradient, or the alpha folded into the stroke's shader. |
| **`mask` (shape or group)** | Renderer: `rimMask` (a group of *stroked*, transformed paths) L161–187; `bodyPatches`, `headPatches`, volume masks; eye `content` masks ×2 L333–335; arm `maskGroup` (2 fills) and `edgeMask` ×2 L379–390, per frame; `upper`/`lower` cuts while ducking L978–983. Scarf group (`AccessoryLayers.swift:83–86`). Props: Santa hat ×3, settled snow ×3, holiday scarf ×4 (tail bands ×2, sheen, whole group), popcorn wall + 31 kernels, tea mug body ×2, food bowl band + sheen | ~13 in the renderer, ~50 in props | `tiny_skia::Mask` built by filling or stroking paths, with transforms. Stroke masks need the path stroked first (`Path::stroke`). For **nested** masks (eye content inside `upper` while ducking), use an offscreen pixmap per masked group, or intersect masks. Check that repeated `Mask::fill_path` accumulates like src-over. |
| **Group opacity** (opacity on a layer with sublayers, or with fill + stroke, or with a shadow) | eye group (1 − content), `happyEyes`, `lidEdge` .45, `glint2` .6, key labels (0 / .55 / 1), `strip` .55, underglow, eye glow. Props: Santa hat, headphones, scarf, sparkler, garland group, fireworks sky/front/slot groups, snow parts, litter group, paper clip, food bowl, chip, bolt, caps dot, tea `wallShade`, wisps, bulb halos and cores | most props during pop-in and leave; the eyes every frame | An offscreen layer, then `draw_pixmap` at opacity, wherever the subtree has overlapping primitives. Single primitives can use paint alpha. Whether `render(in:)` composites groups this way is in §8 (verify). |
| **`lineDashPattern`** | fireworks rockets `[0.6, 0.9]` w 0.5 (`Fireworks.swift:85`); garland twist `[0.5, 0.7]` w 0.3 (`Garland.swift:59`) | per frame (rockets), static (garland) | `StrokeDash::new(vec, 0.0)` in canvas units, then transform. Caps are round (LayerKit default). |
| **Round caps and joins** | every `LayerKit.shape` (`LayerKit.swift:19–20`) | everywhere | `LineCap::Round`, `LineJoin::Round`. Masks made with raw `CAShapeLayer()` are never stroked. |
| **`CGPath.union`** (boolean operation) | `headPath = ellipse ∪ tufts` (`CatRenderer.swift:115`), static but **stroked** (`chinLine` 0.9) and stroked in the rim mask; `LayerKit.mitten` (L239) and `limb.union(mitten)` (L699), **per frame** for a raised paw, stroked; scarf masks `bodyPath ∪ stroke(1.6)` (`AccessoryLayers.swift:85`, `HolidayScarf.swift:144`) | 1 static + 2 per frame when raised + 2 static masks | tiny-skia has no boolean operations. Masks can be fill + stroke into one mask. Stroked unions need real outlines: a polygon-boolean crate on flattened paths, or the outline exported from Swift. The mirrored tufts wind opposite to the ellipse on one side, so filling the raw concatenation with non-zero would leave a hole. |
| **`copy(strokingWithWidth:)`** | the two scarf masks above | static | `Path::stroke` into the mask. |
| **`addArc(tangent1End:tangent2End:radius:)`** (arct) | open mouth, `CatRenderer.swift:650–655` | per frame while yawning | No arct in tiny-skia's `PathBuilder`. Compute the tangent points and emit the arc as cubics. |
| **`addArc(center:radius:start:end:clockwise:transform:)`** | food bowl rim highlight (`RoutineProps.swift:78–80`), non-uniform scale transform | static | Arc to cubics, then transform. |
| **Ellipses and rounded rects** (`CGPath(ellipseIn:)`, `addEllipse`, `CGPath(roundedRect:cornerWidth:cornerHeight:)` with unequal radii, `addRoundedRect`) | everywhere: eyes, pupils, flakes, kernels, bulbs, keycaps (1.7×1.5), keyboard (5.5×5) | everywhere | Use CG's 4-cubic construction (κ≈0.5523) with **the same direction** as CG. Many paths are unions of same-direction ellipses or rects under non-zero fill (flakes, kernels, pom-pom, underglow, sockets). tiny-skia's `push_oval` uses conic→quad and its own direction. Elliptical rounded-rect corners are needed. |
| **`CATransform3D`** (only z-rotation, scale, translate) | everywhere, built with `CATransform3DConcat` (`LayerKit.swift:37–51`). The canvas flip is `scale(k, −k, 1)`. Ear caps use a degenerate `scale(0.0001)` to hide (`SettledSnow.swift:84`) | per frame | `tiny_skia::Transform` (affine). Mind the concat order: `CATransform3DConcat(a, b)` applies a, then b. |
| **`zPosition`** | arm containers sorted by `paw.target.y` (`CatRenderer.swift:683`) | per frame | Sort the two arms. Whether `render(in:)` honours `zPosition` is in §8 (verify). |
| **`shouldRasterize`** | `shadowGroup` (`CatRenderer.swift:151, 433`) | static | Cache a bitmap per (geometry, scale). This matches the spec's static cache. |
| **`contentsScale`** | set recursively (`LayerKit.swift:57–62`; `CatRenderer.swift:429–433, 445, 456, 517, 836, 934–935, 979–980, 1019`) | on layout | Not needed: render at device pixels with transform `k·scale`. |
| **`CATextLayer`** | key labels (SF via `NSFont.systemFont`, 4.6 semibold or 3.4 medium/semibold canvas units, `KeyboardLayers.swift:172–178, 199–210`); pop-up label (SF Rounded bold, ≥ 9.5 units, centered, `CatRenderer.swift:482–515`); Zzz (SF Rounded semibold 6/8/10, L825–836). `LayerKit.upright` flips each one upright (L67–72) | ~64 labels static; pop-ups and Zzz transient | fontdue or ab_glyph. On this Mac `/System/Library/Fonts/SFNS.ttf` (variable, 7.9 MB) and `SFNSRounded.ttf` exist. Weight needs variable-font axes: fontdue has none, ab_glyph has `VariableFont` in recent versions (verify). Excluded from the parity check. |
| **Explicit `CAAnimation`s** (animated by CA, not per frame) | pop-up: `CAAnimationGroup` 0.77 s, transform keyframes `[s .6 dy 6, 1.07/−.5, 1/0, 1/0, .98/−2]` at `[0,.2,.32,.74,1]` and opacity `[0,1,1,1,0]` at `[0,.12,.32,.74,1]`; the previous bubble yields with a 0.12 s fade, removed at 0.13 s (`CatRenderer.swift:471–481, 521–537`); Zzz: 2.6 s easeOut, transform flip∘scale .7 → flip∘scale 1.15 + translate (9, −20), opacity `[0,1,0]` at `[0,.25,1]` (L839–854); key release `fillColor` 0.22 s easeOut (`KeyboardLayers.swift:116–121`) | per key landing, per 1.35 s asleep, per key up | These have to become per-frame state driven by the frame clock: spawn time, age, keyframe interpolation and easing curves. **The model values are opacity 0 for bubbles and Z's**, so `render(in:)` (catsnap) never shows them, and shows released keys at their final color at once. |
| **Implicit animations** | disabled: `LayerKit.noActions` (L30–35) plus `CATransaction.setDisableActions(true)` in `apply`, `applyPalette`, `layout`, `setKey`. Exceptions: `retheme` from `setTheme` runs outside a disabled transaction (`CopyChip` `shadowColor` and `HeadphonesDrawing` adding sublayers may animate implicitly for 0.25 s on screen; not in snapshots) | theme change only | None (drop). |
| **`CAShapeLayer` fill + stroke in one layer** | head (`chinLine`), keycaps, bolt, flakes, garland bulbs and sockets, scarf knot, bow tie, food bowl body, confetti pieces | many | Fill, then stroke, as one group (matters under opacity < 1). |

---

## 4. State that lives in drawings, not in the core

| Where | State | Behavior |
|---|---|---|
| `KeyboardBacklightDrawing` (`KeyboardBacklightProp.swift:28–45`) | `level`, `lastClock` | Exponential ease toward `shown(fill)`, half-life 0.3 s, `dt = clock − lastClock`. It snaps to the target within 0.002. The first `apply` starts at the target. Output: `backlight = level·clamp(shown)·(1 − leaving)`. **Integrated only over rendered frames.** |
| `SettledSnowDrawing` (`SettledSnow.swift:34–35, 70–88`) | `firstClock`, `drawnAmount` | The drift grows over 1,200 s from the **first rendered frame** the prop appeared in, not from the brain's `activeSince`. It is redrawn when the amount moves more than 0.002. It survives the prop leaving and returning, and is lost on `setGeometry` (deferred item in `docs/superpowers/2026-12-02-branch-notes.md:76`). In the `christmas.shake` preview (skip 590 s, `ChristmasPreviews.swift`) the drift therefore starts near 0 after the skip. Ear caps are stateless (`scale = fill`). |
| `FireworksDrawing` (`Fireworks.swift:76–77, 114–157`) | `seed`, `night` (schedule cache); 6 `Slot`s with `burst`, `angles`, `reach`; visibility and opacity caches | Each frame: free the slots whose bursts ended, then give each newly active burst the **first free slot** (bursts beyond 6 are dropped). Slot index sets z-order between simultaneous bursts. So the picture depends on frame history: deterministic for a given frame sequence, not a pure function of `clock`. Angles and reach come from `SplitMix64(seed: burst.seed)`. Confetti (46 pieces, `SplitMix64(2031)`) is static data. |
| `GarlandDrawing` (`Garland.swift:33, 42, 92–118`) | `variant` (recolor cache); per-bulb `shown` | A bulb's opacity is updated only when its brightness moves more than **0.02** from what is shown (hysteresis), so the drawn value depends on history by up to 0.02. Glow, core and dimmer (×0.55) opacities follow `shown`. Bulb tilt comes from `SplitMix64(2030)` at construction. |
| `SparklerDrawing` (`Sparkler.swift:48, 89–121`) | `frame = Int(clock·16)` | New sparks when `frame` changes, from `SplitMix64(UInt64(bitPattern: f) &+ 2032)`. A pure function of `clock`. |
| `FoodBowlDrawing` (`RoutineProps.swift:47, 90–96`) | `shownFill` | The mound is redrawn only when `fill` moves more than 0.01 (hysteresis). The mound is `SplitMix64(77)` with `Int(10 + 16·amount)` kibbles, so its shape depends on the last redrawn fill. Hops are a pure function of fill. |
| `LitterPuffsDrawing` | none | Pure: `SplitMix64(i + 41)` per scratch. |
| `FallingSnowDrawing` (`FallingSnow.swift:39–53`) | flakes (static) | 34 flakes from `SplitMix64(2026)` (position, size) and `SplitMix64(2027)` (speed, phase); positions are a pure function of `clock`. |
| `CountdownDrawing`, `CopyChipDrawing`, `PasteRippleDrawing`, `HeadphonesDrawing` | theme from `retheme` | `kbKey` (countdown ramp base), iris color, the headphones look (none if the theme wears headphones). |
| `KeyboardLayers` | `down`, `lit`, `backlight`, `legendStep` (1/16), `labelOpacity`, `colors` cache | Legends are quantized to 1/16 of the backlight; underglow opacity follows the exact level. |
| `CatRenderer` | `night` (1/32 steps); `propDrawings`; `lastZ` and `zIndex` (Zzz spawn every 1.35 s of **`CACurrentMediaTime()`**, sizes cycle 6/8/10, L733–736 and L825–827); `lastBubble`; mask attach state | Zzz timing is wall-clock, not brain-clock. |

**General rule:** drawing state advances only when `apply` runs. `CatView.skip` renders only its last step (`CatView.swift:201–214`, `step(render: i == n)`), and `advance` renders every step.

**Garland recursion.** `GarlandLights.brightness` in Combination mode (`GarlandLights.swift:52–54`) computes `sub = 1 + Int(floor(t/30)) % 7`. Swift's `%` keeps the dividend's sign, so for t < 0 with `floor(t/30) % 7 ≠ 0`, `sub ≤ 0` falls back into `default` with the same t and **recurses forever**. The Rust port has the same code (`rust/catav-core/src/modules/new_year/garland_lights.rs:125–129`, Rust `%` also truncates).

- Prop clocks are ≥ 0 in practice: manual clocks start at 0, a seeded live clock starts at 0, and an unseeded live clock uses `CACurrentMediaTime()`.
- The phase-1 memory note asks phase 2 to use `rem_euclid`.
- Bit-for-bit parity is unaffected for t ≥ 0, where `%` and `rem_euclid` agree.

**Other deferred drawing items** (`docs/superpowers/2026-12-02-branch-notes.md:75–81`):

- the release animation isn't retargeted when a key is lit;
- scarf ↔ neck prop is a hard cut;
- leaving props' lit-color winner depends on Dictionary order;
- F-strip keys can't be lit;
- `PropScene.keyRect` is the un-inset cap, about 0.5 larger than drawn.

---

## 5. catsnap

### 5.1 Where it is and how it renders

- **Files:** `catsnap/main.swift` (244), `catsnap/Scenarios.swift` (195), `catsnap/Icon.swift` (166, the app icon, drawn directly with CG and not the cat). It is a separate target in `project.yml:73–95`.
- **Run:** `make snap SCENARIO=<name> [SNAPOUT=build/snaps] [SNAPARGS="--size 240 --theme ginger:green:scarf:silver --video --trace --bg light"]` (Makefile L81–84). It builds a Debug catsnap and runs `catsnap --scenario … --out …`.
- **Render path:** `CatView(geometry: .make(.ansi), theme:, config:, clock: .manual)` with frame `size × size·172/200` (default size **360**). Then `v.advance(by:, fps:)` and `v.snapshot(scale: 2)`, which is **`CALayer.render(in:)`** into an sRGB, 8-bit, premultipliedLast `CGContext` (`CatView.swift:217–226`). It is not the window server's compositor.
  - The scale is fixed at 2. Only `--size` varies.
  - `--theme fur:eyes:accessory:keyboard`; Increase Contrast isn't settable.
- **Determinism:** manual clock from 0. Seed 42 for scenarios (`CatView.swift:97`), 7 for previews (`PreviewPlayer.swift:10`). No demo text. The nondeterministic parts (Zzz wall-clock spawn, pop-up and release CA animations) are **invisible in `render(in:)` output**: the model opacity is 0, and the release shows its final color.
  - Confirmed visually: the existing `build/snaps/preview-sleep.fallAsleep-sheet.png` shows asleep frames with no Z's.
  - So catsnap frames are a deterministic function of (scenario, size, theme).

### 5.2 Scenarios (`catsnap/Scenarios.swift:59–181`)

Each is a list of events at times, capture times and an fps:

| Scenario | Captures, fps, config and theme |
|---|---|
| `idle` | 0.5…6 step 0.5 |
| `typing` | "hello world" from 0.5, every 0.15; captures 0.5…2.0 step 0.1 |
| `shortcut` | ⌘C; 0.4…1.5 |
| `enter` | — |
| `deleteSpree` | — |
| `fallAsleep` | 12 captures 5…131, 30 fps |
| `wake` | key at 125.5, 30 fps |
| `petting` | — |
| `secure` | — |
| `breakNudge` | `breakReminder = 3` |
| `popcorn`, `popcornRefill`, `popcornEnd` | 30 fps |
| `headphones` | — |
| `headphonesThemed` | theme accessory headphones |
| `tea`, `teaRefill` | Dec 15 |
| `christmas` | Dec 24, 0.3…6 |
| `christmasShake` | `when = 2`, captures 599.5…600.65 |
| `newYearFireworks` | seed 1231's first burst |
| `newYearFinale` | 23:59:48 |
| `newYearMidnight` | 23:59:46 |
| `newYearGarland` | colors 0, chase |
| `newYearGarlandWarm` | colors 1, twinkle |
| `holidaySeason` | both seasons, Dec 22 |
| `routineEat`, `routineWash`, `routineLitter` | — |
| `backlight` | Custom 1.0 |
| `backlightLow` | Custom 0.25 |
| `dozing` | `after = 60` |

That is 31 named scenarios. There are also three special forms:

- **`action:<activity>`:** 12 captures over the activity's duration + 0.4. The activities are wave, holdSparkler, eatPopcorn, refillPopcorn, sipTea, refillTea, stretch, earTwitch, groom, sitShift, lookAround, yawn, tailCurl, slowBlink, eatMeal, wash, batPaperClip and litterTrip.
- **`gallery`:** 14 themes (5 furs, 4 accessories, 3 eye colors, 2 keyboards on ginger), keys f and j. It writes **only** `gallery-sheet.png`, with no per-frame PNGs.
- **`icon`:** not the cat.

### 5.3 `preview:<module>.<id>` (`main.swift:106–135`)

- `PreviewPlayer(…, options: ModuleSettings(), theme:, geometry: .make(.ansi), clock: .manual)`, then `player.start()` (runs `skip`).
- 12 frames at `skip + length·i/11`, advanced at 30 fps.
- It prints how many of the preview's `shows` targets it reached.

There are 42 preview scenes:

| Module | Preview ids |
|---|---|
| `idleLife` | stretch, yawn, groom, slowBlink, lookAround, earTwitch, tailCurl, sitShift |
| `breakReminders` | nudge |
| `christmas` | hatAndSnow, shake (skip 590) |
| `keyboardBacklight` | glow |
| `battery` | low, flat, pluggedIn |
| `music` | music, headphones |
| `petting` | stroke |
| `dozing` | nodOff, caught |
| `sleep` | fallAsleep, wake |
| `popcorn` | popcorn, tea |
| `headphones` | putOn |
| `welcomeBack` | back |
| `nightEyes` | nightfall, night |
| `reactions` | zone, deleteSpree, enterTap, copyPaste, save, heldKey, capsLock |
| `routines` | eat, wash, paperClip, litter |
| `newYear` | garland, fireworks, midnight |

Frame 1 is the last frame rendered by `skip`, since `d = 0` and there is no advance. The Rust `PreviewPlayer::skip` (`rust/catav-core/src/behavior/preview_player.rs:140`) doesn't return that frame; the phase-1 memory note flags this.

### 5.4 Output

- `<out>/<scenario>-NN.png`: one per capture. The `:` in names becomes `-`. Straight-alpha PNG via ImageIO from the premultiplied context, on a transparent background.
- `<name>-sheet.png`: a contact sheet over a gradient (`--bg`) with SF Mono labels. Not suitable for diffing.
- `--video`: an MP4 via ffmpeg.
- `build/snaps/` already holds 772 files from earlier runs, at sizes 140, 240 and 480.

### 5.5 Comparing Rust against catsnap

Reference PNGs exist for every named scenario, every `action:` scenario and every preview, at any `--size`, scale 2. A Rust harness has to reproduce three things:

1. **CatView's stepping exactly.**
   - `advance` splits a duration into `1/fps` steps with `manualTime += d`, and `dt = min(max(t − last, 0), 0.1)`;
   - events apply between advances, as in `main.swift:90–97`;
   - `handle(_:)` also fills pop-up text;
   - `skip` steps at 0.1 s.

   Phase 1's golden traces cover the poses bit for bit, but not this view-level glue (the memory note proposes a core "session" layer).
2. **Drawing state that advances only on rendered frames** (§4).
3. **The fractional pixel offset and size truncation** (§2.8).

Text to exclude: key labels, at known per-key frames. Pop-ups and Zzz never appear in catsnap. At width < 160 labels are hidden, except on pressed keys.

---

## 6. Energy probe and benchmarks

### 6.1 Energy probe

- **Code:** `Catav/Debug/EnergyProbe.swift` (75), launched by `-CatavEnergyProbe <preset>` (`Catav/App/AppDelegate.swift:33`). `make energy` is at Makefile L46–52.
- **Setup:** a Release build. A real `CatPanel` at **Large** (240×206), bottom-left, showing a live `CatView` (`.ink`, ANSI, `tracksPointer = false`, local time Dec 28).
- **Measurement:** 10 s warm-up, then 30 s. It prints `ENERGY <preset> catav X% windowserver Y%`, using `getrusage` for the app and `ps` for WindowServer.
- **Presets:** `idle`, `idle-christmas`, `asleep`, `asleep-christmas`, `idle-newyear-waves`, `idle-backlight`. Each runs twice; `PRESETS=` picks a subset.

### 6.2 Benchmarks

- **`make bench`** (Makefile L34–44) runs a Release `build-for-testing` with `CATAV_BENCH=1`.
- **`CatKitTests/RendererBenchmark.swift`** (80):
  - `CatRenderer.apply` time per frame over 600 precomputed poses (30 fps, best of 5), idle with and without Christmas. Budget: Christmas adds < 333 µs.
  - New Year finale (garland chase, slow fade, waves; countdown; bursts; confetti) against New Year off. Same budget.
  - It measures CPU-side layer updates only, not compositing.
- **`CatKitTests/ScaleBenchmark.swift`** (101): brain and animator only, no rendering. Standard catalog against 500 extra modes, transitions and rules on the `zone` golden scenario; budget < 100 µs per frame.

### 6.3 Numbers

**README** (`README.md:6, 147–148`):

- Headline: about 0.7 % CPU asleep, about 1.4 % idle, under 5 % typing (default size).
- `make energy` (MacBook Pro M4, Large):
  - idle 2.0 % → 2.2 % with Christmas;
  - asleep 0.8 % → 1.0 %;
  - New Year waves + scarf: idle 1.7 % → 2.3 %;
  - backlight at full: 1.7 % → 1.9 %;
  - WindowServer around 45 %, too noisy.
- `make bench`: renderer 17.8 µs per frame, 21.6 with Christmas (+3.9); New Year busiest +34 to +44 µs.

**Latest local logs** (git-ignored):

- `build/bench.log`, 2 Dec 13:37:
  - renderer idle 15.7, Christmas 19.7 (+3.9);
  - New Year chase +33.2, slow fade +41.7, waves +44.6;
  - brain: standard 5.89, app-config 6.14, scaled 55.65 µs.
- `build/energy.out` and `energy2.out`:
  - idle 2.04 / 2.06;
  - idle-christmas 2.18 / 2.25;
  - asleep 0.78 / 0.88;
  - asleep-christmas 0.94 / 1.01;
  - idle 1.71 / 1.77;
  - idle-newyear-waves 2.18 / 2.42;
  - idle-backlight 1.90 / 1.91.

**The spec states the energy gate two ways:**

- §4 (Large, app CPU): idle 2.0 %, asleep 0.8 %, idle with Christmas 2.2 %, each + 0.5 pp;
- §6: idle 1.4 % + 0.5 pp, asleep 0.7 % + 0.5 pp (the default-size headline).

**Frame rates** (`CatKit/Behavior/Modes/Strategies.swift:120–122`):

- `sleeping` 8–12 (10): asleep;
- `calm` 20–60 (30): the default, video, music, New Year's Eve;
- `active` 30–60 (60): typing, dragged, covering eyes, petting, dozing.

The display link starts at 15–60 with 60 preferred (`CatView.swift:138`).

---

## 7. Pop-ups and other view-level visuals

- **Key pop-up** (`CatRenderer.pop`, L469–538):
  - **Trigger:** a key-down records `popupLabel` text (`CatView.swift:163–166, 296–308`); the bubble pops only when a paw *lands* on that key within 0.3 s (`CatView.swift:263–267`).
  - **Shape:** a `CAShapeLayer` in `fx`, anchor (0.5, 1) at `(key.midX, key.minY − 4)`, using `keyboard.frame(of:)`, which also covers F-strip slots. Height `h = font·1.45`, width `max(h, textWidth + 10)` (measured with `NSString.size`). The path is a rounded rect with radius h/2 plus a tail triangle, half-width 2.6 and 2.4 tall.
  - **Colors:** fill `popupFill` (iris), not dimmed at night. Shadow α 0.3, r 2, offset (0, 1).
  - **Label:** a `CATextLayer`, SF Rounded bold, `popupText` color, centered.
  - **Lifetime:** 0.77 s, animated by CA. A new bubble makes the previous one fade in 0.12 s; it is removed at 0.13 s. The test hook is `activePopupCount` (L17).
- **Zzz** (L727, L731–738, L824–855):
  - shown while `pose.zzz`, which `ZzzLayer` sets after the mode's `Zzz.after` delay;
  - spawns every 1.35 s of wall time at `(126 + headOffset.dx, 42 + 0.6·headOffset.dy)`, in a 12-wide frame;
  - sizes cycle 6/8/10; SF Rounded semibold; color `palette.zzz` (white α .75, or 0x8E8E93 on Snow, Calico and Silver);
  - 2.6 s CA animation, removed on completion.
- **Focus / zone:** no visual of its own. `inZone` only changes the typing pose (`TypingMode.swift:26`: ears, pupils, whiskers, lid tilt, eye open).
- **Status text:** not drawn on the canvas. It is the mode's `StatusText` trait, shown in the menu bar popover (`Catav/UI/MenuBarView.swift:50`, `Catav/UI/DesignSystem.swift:66`).
- **Outside the cat:**
  - the panel is transparent, borderless and shadowless (`Catav/Window/CatPanel.swift:7–9`), with AppKit alpha and frame animations on show and hide (`CatWindowController.swift:45–87`);
  - the Settings stage and preview backdrop are a SwiftUI gradient plus a rounded clip (`Catav/UI/CatPreview.swift:33–51`);
  - the menu bar glyph is an `NSBezierPath` template image (`MenuBarIcon.swift`).

---

## 8. Risks for pixel matching

1. **The reference is `CALayer.render(in:)`, not on-screen Core Animation.**
   - catsnap captures the model tree, through CA's software CG path.
   - Masks and shadows *do* render. The existing snaps show masked eyes, the rim light and the night eye glow.
   - CA animations don't render, which is why bubbles, Z's and release fades are absent.
   - What to match in phase 2 is therefore the CG-based look. On-screen CA (Metal) shadows and antialiasing may differ slightly, and after phase 3 the screen will show the Rust look.
2. **Shadows: the largest risk.** There are 10 shadow users (§3). tiny-skia has no blur.
   - How `render(in:)` maps `shadowRadius` to a blur kernel is undocumented. It goes through `CGContextSetShadowWithColor`, whose blur and offset are in base, device space, unaffected by the CTM.
   - The same is true of whether the radius is scaled by the canvas transform `k` and the snapshot scale.
   - **Suggested test:** fit sigma (and its scale dependence) on the isolated static ground shadows and on a lit key at two sizes before porting the others.
   - Shadows from content alpha (eye glow, bolt, rocket heads) need an offscreen alpha pass.
   - The keycap shadows' z-order matters: each key's glow is drawn above earlier keys and under later ones.
   - **Settled by Task 4** (`catav-draw/tests/shadows.rs`, oracle cases in `tests/data/cg/shadow/`):
     - `render(in:)` **ignores `shadowPath`**: the shadow always comes from the layer's drawn content (fill and stroke). A layer that draws nothing casts nothing, so the ground shadows (`contactShadow`, `ambientShadow`) are **absent from every catsnap image**. The parity renderers emit `Shadow { path: None, .. }`; on screen Core Animation uses the path (phase 3 decides).
     - The blur is a Gaussian **sampled at whole pixels, cut at ±2σ**, rows then columns, with **σ = ⌈2·radius·k⌉ / 2 px** (`raster::blur::sigma_for(radius, 2k)`): fitted on 14 edge profiles (radii 1.4–6 at k 0.7 and 1.2), each within a level everywhere. Reproduced exactly, not with three box blurs.
     - Blur and offset live in the context's base space: `k` reaches them, catsnap's ×2 doesn't (probes at 2 and 4 px per point gave the same pixels). The offset is **rounded to whole pixels**: the pop-up's (0, 1) is 1 px down at Small and Large.
     - A layer's **own opacity applies to its shadow and its content one after the other** (the shadow shows through a half-transparent layer, also with fill + stroke); an ancestor's opacity composites both first. Core Graphics also casts from content past the bitmap's edges.
3. **Gradient geometry.**
   - `startPoint`/`endPoint` are unit coordinates of the layer's bounds. Most gradient layers are canvas-size (200×172, not square), and several are diagonal: rim, arms, Santa hat ×2, kernels.
   - If CA, like CG with a CTM `scale(w,h)`, evaluates the gradient in unit space, the isolines are not perpendicular to the on-canvas axis. Verify, and build tiny-skia shaders in unit space with a non-uniform `scale(w,h)` transform.
   - The volume gradients have sub-rect frames (`CatRenderer.swift:197, 267`), so the transform includes the frame origin.
4. **Gradient interpolation and color.**
   - Stops such as white α .22 → white α 0 → black α 0 → dark α .42 (Santa hat, popcorn, tea, food bowl) and fur volume (white α .05 → clear → clear → black α .16) assume CG's unpremultiplied interpolation in sRGB.
   - tiny-skia interpolates unpremultiplied, then premultiplies (verify).
   - CG may dither gradients; tiny-skia doesn't. Expect ±1 levels on faint overlays.
   - `CGColor(gray:)` colors are in a generic gray (γ 2.2) space, not sRGB: `fangs` 0.95, keyboard highlight, key shades, lens, volume mid-stops. They differ by ≤ 1 level from sRGB gray, except 0 and 1, which are exact.
   - **Settled by Task 3** (`catav-draw/tests/primitives.rs`, oracle `tests/data/cg_refs.swift`):
     - `CGColor(gray:)` is CG's Generic Gray, **γ 1.8** (linear toe below 1/32), not γ 2.2: 0.5 stores 146, 0.95 stores 245. `RGBA::gray` follows it.
     - `CAGradientLayer` blends its stops in **Generic RGB** (γ 1.8, Apple primaries, gamut-clipped), not sRGB; alpha blends linearly, unpremultiplied. Mid-gradient colors move up to ~12 levels from an sRGB blend, and pure sRGB red renders (254, 38, 0). `RGBA::gradient_mix` reproduces it; the rasterizer feeds tiny-skia 8 sub-stops per span.
     - Gradients are evaluated in the layer's unit space (non-square frames tilt the isolines). No visible dithering.
5. **Path boolean unions** (`headPath`, raised paw `mitten` and `limb ∪ mitten`, per frame). There is no tiny-skia equivalent.
   - The head outline is stroked (chin line) and used in the rim mask.
   - A flattened-polygon union will differ slightly from CG's output, whose curve fidelity is unknown (verify by dumping `CGPath` elements).
   - **Settled by Task 3:** CG's union keeps the operands' cubics, split at the crossings. `path::union_outline` fills all parts (rewound alike) as one non-zero path and strokes the outline cut from the parts' own curves (pieces inside another part dropped; round caps make the joins). Masked strokes (A outside B) failed the metric at the tuft corners.
6. **Group opacity and masking semantics.**
   - CA composites a layer's subtree, its fill + stroke, and its shadow before applying opacity and mask.
   - Whether `render(in:)` honours group opacity (`allowsGroupOpacity`) for groups like the eye group, which fades at `1 − content` with overlapping iris, pupil and lids, is unverified. A render of a mid-squint frame would settle it.
   - Nested masks (eyes inside `upper` while ducking; kernel masks inside the masked wall group) need offscreens or intersected masks.
   - **Settled by Task 3:** `render(in:)` **honours group opacity**: a group's subtree, and a shape's fill + stroke, are composited before the opacity applies (`allowsGroupOpacity` defaults to true in catsnap's process). Nested masks work.
7. **`zPosition` arm ordering under `render(in:)`** is unverified. Compare a frame with the left paw lower than the right.
   - **Settled by Task 3:** `render(in:)` **ignores `zPosition`**: siblings draw in sublayer order. The Rust renderer emits the arms in sublayer order and never sorts by z (the on-screen order differs; phase 3 decides whether to follow the screen).
8. **Thin strokes and hairlines.** Many strokes are 0.2–0.35 canvas units:
   - confetti edge 0.2, sockets 0.2, glints 0.25, bulb bodies 0.25, snowflakes 0.28;
   - knit 0.3, twist 0.3, far flakes 0.3, keycap edge 0.35, bolt 0.35;
   - At Small (k = 0.7, ×2 = 1.4 px per unit) these are 0.28–0.5 px.
   - tiny-skia switches sub-pixel strokes to alpha-scaled hairlines; CG renders thin geometry with coverage. Expect the largest per-pixel deltas here, and at dash ends.
   - **Settled (Task 8's model, Task 11's additions; `raster/stroke.rs`, oracle cases `stroke_thin_*`, `stroke_hairline_*` and `stroke_long_polylines` in `catav-draw/tests/data/cg_refs.swift`):** the rasterizer always strokes to an outline and fills it (hairlines matched CG worse). CG draws a stroke at most 1 device pixel wide (1.000 px is thin, 1.001 px isn't; solid or dashed) as **1 px at the width's share of the color**:
     - segments are **butt-ended**, whatever `lineCap` says, **except a lone axis-aligned segment** (a path that is one straight segment along a pixel row or column), which gets **square caps at its true width**;
     - where segments meet, their coverage **adds up** into continuous coverage (end-add); where they **cross**, it takes the **larger plus a quarter of the smaller**; curves are drawn in **two halves** that overlap at the split;
     - only under a transform that **scales x and y alike** (rotated or not). Under any other, even 5e-8 apart, CG strokes the **true outline** with the layer's round caps and joins. The holiday scarf, scaled with the cat's breath, is one (`stroke_thin_nonuniform`).
     - The model is empirical: sharp sub-pixel corners still differ. The paper clip at rest at 140 pt is at 33.00, a known deviation listed in `catav-snap/tests/known_deviations.txt`.
   - **Long polylines (Task 11):** a path that is one subpath of 256 or more straight segments, closed or not, is stroked **in runs of 127 segments**, each with its own caps and dash and composited on its own. A translucent line is darker where two runs meet. The garland's shadow shows it at points 127 and 254. A curve or a second subpath and the path is stroked whole (`stroke::runs`).
9. **Antialiasing.** CG (analytic coverage) and tiny-skia (supersampled coverage) differ by a few levels on edges, and curve flattening tolerances differ. A perceptual or edge-tolerant metric is needed, as the spec says.
   - **Settled by Task 11:** tiny-skia's 4 × 4 grid puts an edge on a quarter pixel, up to 32 levels off where an opaque edge meets the clear. A wide stroke whose edge runs nearly along the pixel grid failed at 180 and 320 pt (the headphones' band, a confetti streamer).
     - Strokes wider than 2 px are now covered exactly along 16 lines per pixel row (`raster/coverage.rs`, oracle case `stroke_wide_edges`); thinner ones were already on a 16 × 16 grid.
     - Fills keep tiny-skia's grid, and every frame passes with it at 140, 180, 240 and 320 pt.
10. **Sub-pixel placement.**
    - catsnap's fractional top crop (§2.8) and non-integer `k` (0.7, 0.9, 1.2, 1.8) mean nothing is pixel-aligned.
    - The Rust transform must be `scale(2k)` then translate `−frac(2H)` rows, with `floor` sizes.
    - Ellipse and rounded-rect construction (cubics, start point, direction) should copy CG's to avoid sub-pixel shape drift and non-zero winding holes.
11. **Premultiplication and PNG.**
    - The snapshot context is premultiplied, 8-bit, sRGB. ImageIO un-premultiplies on PNG write; tiny-skia `Pixmap` is premultiplied RGBA8 and also demultiplies on encode.
    - Compare premultiplied values, or composite both over the same opaque backgrounds, to avoid noise in low-alpha pixels (rim light α .06–.32, volume α .05, glows).
12. **History-dependent drawings** (§4): fireworks slots, garland 0.02 and food-bowl 0.01 hysteresis, backlight smoothing and drift `firstClock`, all advancing only on rendered frames.
    - A stateless Rust renderer would differ, slightly or (for fireworks slots) in burst z-order.
    - Keep the same per-frame state machine, fed the same frame sequence as catsnap (every `advance` step, only the last `skip` step).
13. **Text.** Excluded from the check, but the labels sit on the keycaps, so their per-key frames must be masked out at sizes ≥ 160, and on pressed keys at any size.
    - SF is variable (`SFNS.ttf`), so weights (semibold, medium, bold) need axis support.
    - CoreText's optical-size choice at 3.4–4.6 pt is not reproducible with fontdue.
    - **Settled by Task 4** (`catav-draw/tests/text.rs`, `tests/data/cg/text_metrics.txt`): `ttf-parser` (with `gvar-alloc`: SF has more variation tuples than its default stack limit) reproduces CoreText's advances within 0.008 units over 112 glyphs: `wght` from CoreText's per-font weight table (semibold 590 in SF, 590.8 in SF Rounded), SF's `opsz` = size held to 17 … 96, the `trak` table's tracking at the point size (82/2048 em at ≤ 6 pt), and GPOS `kern` pairs. ⇥ falls back to `.LucidaGrandeUI-Bold` (regular below medium). `CATextLayer` puts the baseline `ascent` below its top, but draws as if it were `round(h·s)` px tall: the text moves down by `round(h·s) − h·s` px (`raster::text::backing_shift`), plus a ±0.2 px wobble with the frame's sub-pixel position. Labels land within 0.06 units of `render(in:)`.
14. **Things that cannot be reproduced exactly without features tiny-skia lacks:**
    - Gaussian shadow blur (hand-written blur needed);
    - path booleans (an external crate, or precomputed outlines);
    - arct and arc construction (hand-written);
    - text (a separate rasterizer).

    Nothing found relies on CA filters, blend modes, emitters, replicators, 3D perspective or `strokeStart`/`strokeEnd`.

---

### Swift tests that read drawing internals

These need Rust counterparts or replacement in phase 2:

- **Renderer and snapshots:**
  - `RendererTests` (snapshot pixel stats, theme recolor);
  - `DuckTests:22–64` (`upperMask`, keyboard shadow not masked, cut scale, Santa hat hidden at full duck).
- **Keyboard and lighting:**
  - `KeyboardLightingTests:31–65` (lit keys, legends, `legendRepaints` steps);
  - `BacklightTests:39, 57, 82` (smoothing);
  - `CapsLockTests:42`;
  - `NightTests:48`.
- **Props:**
  - `ChristmasTests:66–165` (hat over headphones, flakes, drift growth, fade);
  - `HeadphonesTests:111, 118`;
  - `NewYearTests:106, 133, 201` (garland route, scarf replaces bow tie, countdown);
  - `PropsTests:164–262` (drawings see the keyboard, neck replacement, variant, retheme, bucket leave, hide/show, anchors);
  - `TeaTests:98` (steam).
- **Pop-ups:** `ReviewFixTests:115, 136` (no pop-ups while paused or mirroring paused).
