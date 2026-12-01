# Catav: headphones when you're wearing yours (short design)

*Status: approved by the user · 2026-12-01 ("Yes, continue as is"). Items marked **[call]** are Claude's.*
*The first feature on the module system (phases 7–8); the user's feature list item 2.*

## Intent

When the person plugs in or connects headphones, the cat puts headphones on too; when they disconnect, the cat takes them off. A small delight that shows the cat shares the person's moment.

## Behavior (approved)

- **When:** whenever the Mac's sound output goes to headphones **[call]**:
  - the built-in headphone jack;
  - any Bluetooth audio device (AirPods and the like);
  - a USB audio device whose name says headset, headphone(s), earphone(s), earbud(s) or AirPods.

  HDMI, DisplayPort, AirPlay, Thunderbolt, virtual devices and other USB audio don't count. A Bluetooth speaker counts too; that's a known limitation, because telling it apart would need Bluetooth permission.
- **The moment** (simple and fast, like the popcorn refill) **[call]**:
  - **Putting them on:** both paws lift to the ears, the headphones snap on with a small bounce, and the cat gives a content blink.
  - **Taking them off:** they lift up and fade.
  - If the person is typing, or the attention budget holds the gesture back, they just pop on without the paw motion.
  - A sleeping cat gets them without waking.
- **Art:** reuse the theme's existing headphones drawing exactly: the band in the accent color and the cups with the eye-color light, in the current theme's colors. They follow the head.
- **Together with theme accessories:** glasses, scarf or bow tie stay on. If the theme's accessory is already headphones, nothing visibly changes (the two drawings coincide).
- **Settings:** a "Headphones" module, on by default, which appears in Settings › Behavior automatically. No options.
- **Privacy:** only "headphones: yes or no" reaches the cat, never device names. No permission is needed.

## Approaches

| Decision | Chosen | Rejected |
|---|---|---|
| Building it | A `Headphones` module: a stimulus, a fact, a head-anchored `Prop` reusing the theme art, and a put-on gesture | Driving the theme accessory from the brain: not a module, and it would need core edits. New art: the existing drawing fits and is already in the product. |
| Detecting | CoreAudio's default output device (transport type, the built-in jack's data source, the device name), via property listeners | IOBluetooth device classes: would trigger a Bluetooth permission prompt. Polling: listeners cost nothing. |

## Engine changes (small, needed by any worn prop)

- **Props see the theme.** A `PropDrawing` gets the theme palette when it's created and whenever the theme changes. Default: no-op.
- **Props leave their own way.** `PropPose` gains `leaving: CGFloat` (0…1, set by `PropsLayer` while a prop goes away), and each drawing interprets it. The popcorn bucket maps it to today's drop behind the keyboard; headphones lift and fade. The bucket's look and motion stay unchanged.

## Design

- **Sensor (app):** a `HeadphonesSensor` listens for default-output-device and data-source changes. It sends `HeadphonesChanged(on:)` once at start, then only when the answer changes. The pure decision lives in CatKit (`HeadphonesDetection.isHeadphones(transport:dataSourceIsHeadphones:name:)`) so it can be tested.
- **Module (`CatKit/Modules/Headphones/`):**
  - the `HeadphonesChanged` stimulus;
  - the `Headphones` fact and its projection;
  - the `HeadphonesProp` (a `.head` anchor, the theme art, popping in and lifting off);
  - a `PutOnHeadphonesRule` that plays the `putOnHeadphones` gesture when headphones go on while the cat is awake (`.ambient`, so typing and the budget hold it back);
  - a motion layer that keeps the headphones hidden until the gesture's `"on"` marker when the gesture plays.
- **Tests:**
  - the detection table;
  - on/off shows and hides the prop;
  - the gesture plays when awake and idle, and not while typing or asleep;
  - the prop appears at the marker during the gesture, and at once without it;
  - the switch off hides it;
  - `stimuliCarryNoText` covers the new stimulus;
  - the golden fixtures stay unchanged;
  - the popcorn bucket's leave looks as before.

## Left to the builder

- Clip keyframes. The motion is the builder's call, checked with `catsnap`.
- The exact name list for USB devices.
- Whether the sensor reads one device or re-reads on every change.
