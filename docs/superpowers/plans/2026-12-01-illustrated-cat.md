# Illustrated Cat Art Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make Catav ready to animate a human illustrator's rig-ready SVG cat. That means:
- the illustrator package: brief, template and references;
- an importer;
- real-leg animation;
- an illustrated renderer;
- review videos and a pose sheet.

Everything is proven end-to-end on generated placeholder art.

**Architecture:** One source of truth, `ArtSpec` (part IDs, pivots, palette tokens), drives the template generator, the importer and the renderer.
- **Importer (`catart import`):** turns the illustrator's single layered SVG into a bundle: per-part SVGs plus `manifest.json` with frames and pivots in canvas units.
- **Animation:** `CatAnimator` gains real two-bone forelegs, paw states, a visible paw lift and layout-relative clip targets, emitted through `Pose`.
- **Renderer:** `IllustratedCat` maps `Pose` onto image layers (transforms only, images cached per theme and scale). `CatRenderer` hosts it in place of its code-drawn cat. The keyboard, bubbles, "z"s and shadows stay shared.
- **Fallback:** if there's no art bundle, the code-drawn cat is used, so builds always work.

**Tech Stack:** Swift 6 (strict concurrency), AppKit, Core Animation, `NSImage` SVG rendering (`_NSSVGImageRep`), Foundation `XMLParser`, Swift Testing, XcodeGen, ffmpeg (dev tool only, already installed).

**Spec:** `docs/superpowers/specs/2026-12-01-illustrated-cat-design.md` (it extends `docs/superpowers/specs/2026-12-01-typing-cat-design.md`).

## Global Constraints

- **Toolchain and platform:** macOS 26.0 deployment target. Swift 6.0 with `SWIFT_STRICT_CONCURRENCY: complete`. Run `make gen` after any `project.yml` change.
- **Dependencies:** no new package dependencies, no Rive/Spine/Lottie/Live2D runtime. ffmpeg may be used only by dev tooling (`catsnap`), never by the app.
- **Privacy:** no network access. Art ships inside the app. Nothing typed is stored or logged (unchanged).
- **Canvas:** 200 × 172 units, y down. The keyboard stays at x 22–178 from y 113 (`CatLayout.keyAreaOrigin`/`keyAreaWidth`), with perspective 0.62.
- **Template:** an artboard of **1000 × 860 px**, i.e. `templateScale = 5`.
- **Allowed in illustrator SVG:** paths, linear and radial gradients, opacity, clip paths. **Forbidden:** `filter` elements or attributes (blur, drop shadow), `image`, `text`, `foreignObject`, and blend modes (`mix-blend-mode`).
- **Palette tokens:** fur base, light, shadow and rim; iris; nose; inner ear; whiskers; mouth line; closed and happy eye lines; toe creases. Each has a distinct hex value.
- **Default art scope ("lean first"):** Ink, Smoke and all four eye colors. Snow, Ginger, Calico and the accessories stay hidden until their art exists. A hidden saved coat falls back to Ink; a hidden accessory falls back to None.
- **Energy (Release):** no regression from ~0.7% CPU asleep and ~4.5% typing fast.
- **Tests:** run with `make test`, Swift Testing in `CatKitTests/`. Output ends with `** TEST SUCCEEDED **` or `** TEST FAILED **`.
- **Git:** local commits only, never push. The branch is `feature/catav`.

## Review Focus

1. **Exported SVG quirks.** Figma, Illustrator and Affinity nest groups and put `transform` on parents. Pivots and part bounds must come out right anyway, because they are measured by rendering, not by reading raw attributes. Pinned in Task 3 (`pivotUnderTransformedGroup`).
2. **Gradients defined once in `<defs>` and used by several parts.** Each per-part SVG must still render its gradient. Pinned in Task 3 (`partKeepsSharedGradient`).
3. **Changing size (S/M/L), display scale (1× ↔ 2× screens) or theme at runtime.** Part images re-render at the new pixel scale and colors, and are never stretched or blurry. Pinned in Task 6 (`rescaleRerendersImages`, `themeSwapRecolors`).
4. **Art without the optional or alternate parts** (no `marks-*`, no `acc-*`, no `head-yawn`). The renderer degrades gracefully: it uses `head` with the closed or open mouth parts, hides the accessory and never draws a blank cat. Pinned in Task 6 (`missingAlternatesFallBack`).
5. **A saved theme pointing at a coat or accessory the art doesn't have** (for example Snow saved before Snow art existed). It falls back to Ink/None and Settings never shows it. Pinned in Task 7 (`hiddenCoatFallsBackToInk`).

---

## File structure

| File | Responsibility |
|---|---|
| `CatKit/Art/ArtSpec.swift` | Part IDs, pivot IDs, forbidden features, coat requirements, template scale |
| `CatKit/Art/ArtPalette.swift` | `PaletteToken`, token values per coat and eye color, SVG recoloring |
| `CatKit/Art/SVGRasterizer.swift` | SVG string → `CGImage` at a pixel size; alpha bounds and centroid |
| `CatKit/Art/ArtTemplate.swift` | Generates the illustrator template SVG from `CatLayout` and `KeyboardGeometry` |
| `CatKit/Art/PlaceholderArt.swift` | Generates a complete placeholder art SVG that satisfies `ArtSpec` |
| `CatKit/Art/ArtImporter.swift` | Validates the illustrator SVG; builds `ArtManifest` plus per-part SVGs; writes and reads the bundle |
| `CatKit/Art/ArtManifest.swift` | Codable manifest; `CatLayout(art:)` |
| `CatKit/Rig/ForelegSolver.swift` | `ForelegRig`, `ForelegSolution`, the foreshortening two-bone solve |
| `CatKit/Animation/Pose.swift` | `PawState`, new `PawPose` fields, `sleepBlend`, `yawn` |
| `CatKit/Animation/Clips.swift` | `Clip.make(_:layout:)` with layout-relative targets, `.yawn` channel |
| `CatKit/Animation/CatAnimator.swift` | Uses `ForelegSolver`, paw states, visible lift, layout-relative mood paws |
| `CatKit/Render/Illustrated/ArtLibrary.swift` | Loads a bundle; renders and caches part images per theme and scale |
| `CatKit/Render/Illustrated/IllustratedCat.swift` | Layer tree from the manifest; `apply(_ pose:)` |
| `CatKit/Render/CatRenderer.swift` | Hosts `IllustratedCat` when art exists; keeps its own bow-leg math for the fallback |
| `CatKit/View/CatView.swift` | `art:` parameter passed through to the renderer |
| `catart/main.swift` | CLI: `template`, `placeholder`, `import` |
| `catsnap/*` | `--art`, `--video`, `posesheet` scenario |
| `Catav/App/*`, `Catav/UI/*` | Load the bundle; hide unavailable coats and accessories; fallback |
| `docs/art/illustrator-brief.md`, `docs/art/references/*`, `docs/art/catav-template.svg` | Package sent to the illustrator |

---

### Task 1: ArtSpec and palette tokens

**Files:**
- Create: `CatKit/Art/ArtSpec.swift`, `CatKit/Art/ArtPalette.swift`
- Test: `CatKitTests/ArtSpecTests.swift`

**Interfaces:**
- **Produces:**
  - `public enum ArtSpec` with members:
    - `static let templateScale: CGFloat = 5`
    - `static let requiredParts: [String]`
    - `static let optionalPartPrefixes: [String] = ["marks-", "acc-", "coat-"]`
    - `static let pivots: [String]`
    - `static let forbiddenElements: Set<String> = ["filter", "image", "text", "foreignObject"]`
    - `static let forbiddenAttributes: Set<String> = ["filter", "mix-blend-mode"]`
    - `static let coatRequirements: [FurColor: [String]]`
  - `public enum PaletteToken: String, CaseIterable, Sendable`
  - `RGBA.hex: String`: uppercase `#RRGGBB`, added in `CatKit/Render/CatTheme.swift`.
  - `public enum ArtPalette` with:
    - `static let canonical: [PaletteToken: RGBA]`
    - `static func values(coat: FurColor, eyes: EyeColor) -> [PaletteToken: RGBA]`
    - `static func recolor(_ svg: String, to values: [PaletteToken: RGBA]) -> String`

- [ ] **Step 1: Write the failing tests.**

```swift
@Suite struct ArtSpecTests {
    @Test func requiredPartsCoverTheSpecsPartsList() {
        for id in ["body", "chest", "body-sleep", "head", "head-sleep", "head-yawn", "muzzle", "nose", "ear-L", "ear-R",
                   "whiskers-L", "whiskers-R", "mouth-closed", "mouth-open", "mouth-yawn", "tongue-lick",
                   "tail-1", "tail-6"] { #expect(ArtSpec.requiredParts.contains(id)) }
        for side in ["L", "R"] {
            for e in ["socket", "iris", "pupil", "glint", "lid-upper", "lid-lower", "closed", "happy"] {
                #expect(ArtSpec.requiredParts.contains("eye-\(side)-\(e)"))
            }
            for l in ["upperarm", "forearm", "paw-flat", "paw-curled", "paw-pads", "paw-groom"] {
                #expect(ArtSpec.requiredParts.contains("\(l)-\(side)"))
            }
        }
        #expect(Set(ArtSpec.requiredParts).count == ArtSpec.requiredParts.count)
    }
    @Test func pivotsCoverEveryJoint() {
        for p in ["pivot-body", "pivot-head", "pivot-ear-L", "pivot-ear-R", "anchor-eye-L", "anchor-eye-R", "anchor-mouth",
                  "pivot-shoulder-L", "pivot-elbow-L", "pivot-wrist-L", "anchor-paw-rest-L",
                  "pivot-shoulder-R", "pivot-elbow-R", "pivot-wrist-R", "anchor-paw-rest-R",
                  "pivot-tail-1", "pivot-tail-6", "pivot-tail-tip"] { #expect(ArtSpec.pivots.contains(p)) }
    }
    @Test func tokensAreDistinct() {
        let hexes = PaletteToken.allCases.map { ArtPalette.canonical[$0]!.hex }
        #expect(Set(hexes).count == hexes.count)
    }
    @Test func recolorSwapsExactTokenValuesOnly() {
        let svg = #"<path fill="\#(ArtPalette.canonical[.furBase]!.hex)" stroke="#123456"/>"#
        let out = ArtPalette.recolor(svg, to: [.furBase: RGBA(0xABCDEF)])
        #expect(out.contains("#ABCDEF") && out.contains("#123456"))
    }
    @Test func eyeColorChangesOnlyIris() {
        let gold = ArtPalette.values(coat: .ink, eyes: .gold), blue = ArtPalette.values(coat: .ink, eyes: .blue)
        for t in PaletteToken.allCases where t != .iris && t != .irisDark { #expect(gold[t] == blue[t]) }
        #expect(gold[.iris] != blue[.iris])
    }
    @Test func snowGingerCalicoNeedExtraArt() {
        #expect(ArtSpec.coatRequirements[.ink] == nil && ArtSpec.coatRequirements[.smoke] == nil)
        #expect(ArtSpec.coatRequirements[.snow] == ["coat-snow"])
        #expect(ArtSpec.coatRequirements[.ginger] == ["marks-ginger"])
        #expect(ArtSpec.coatRequirements[.calico] == ["marks-calico"])
    }
}
```

- [ ] **Step 2: Run the tests and confirm they fail.**

  Run `make test`. Expected: `** TEST BUILD FAILED **`, because `ArtSpec` is not defined.
- [ ] **Step 3: Implement `ArtSpec` and `ArtPalette`.**
  - **Token cases:** `furBase, furLight, furShadow, furRim, iris, irisDark, nose, earInner, whisker, mouthLine, eyeLine, toeCrease`.
  - **Canonical Ink values:** furBase #1E1E21, furLight #2B2A30, furShadow #141417, furRim #6E6884, iris #E9D85A, irisDark #B8942A, nose #4A3A40, earInner #3B3036, whisker #C9C6D3, mouthLine #5A5A60, eyeLine #8E8E93, toeCrease #0B0B0D.
  - **Other coats:** Smoke, Snow, Ginger and Calico fur tokens are taken from today's `CatTheme` palettes for those coats. They are defined now, so each future add-on only needs its art. Snow also flips `whisker`, `mouthLine`, `eyeLine`, `toeCrease` and `furRim` to their dark Snow values, as `CatTheme` does today.
  - **Iris per eye color:** today's values. `irisDark` is the iris darkened 25%.
  - **Hex format:** `RGBA.hex` is uppercase `#RRGGBB`.
  - **`recolor` matching:** case-insensitive on `#rrggbb` inside `fill=`, `stroke=`, `stop-color=` and `style` attributes.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: `** TEST SUCCEEDED **`.
- [ ] **Step 5: Commit.**

  `git add CatKit/Art CatKitTests/ArtSpecTests.swift && git commit -m "feat(art): ArtSpec part/pivot list and palette tokens"`

---

### Task 2: SVG rasterizer, template and placeholder art, and the `catart` CLI

**Files:**
- Create: `CatKit/Art/SVGRasterizer.swift`, `CatKit/Art/ArtTemplate.swift`, `CatKit/Art/PlaceholderArt.swift`, `catart/main.swift`
- Modify: `project.yml`, adding a `catart` tool target (copy the `catsnap` target block, `sources: [catart]`) and scheme
- Test: `CatKitTests/ArtTemplateTests.swift`

**Interfaces:**
- **Consumes:** `ArtSpec`, `ArtPalette` (Task 1).
- **Produces:**
  - `public enum SVGRasterizer`:
    - `static func image(svg: String, pixelSize: CGSize) -> CGImage?`
    - `static func alphaBounds(_ image: CGImage, threshold: UInt8 = 8) -> CGRect?` (pixel rect)
    - `static func alphaCentroid(_ image: CGImage) -> CGPoint?`
  - `public enum ArtTemplate`: `static func svg(layout: CatLayout, geometry: KeyboardGeometry) -> String`
  - `public enum PlaceholderArt`: `static func svg(layout: CatLayout, geometry: KeyboardGeometry) -> String`
  - CLI commands:
    - `catart template --out <file>`
    - `catart placeholder --out <file>`
    - `catart import <svg> --out <dir>`, wired in Task 3.

- [ ] **Step 1: Write the failing tests.**

```swift
@MainActor @Suite struct ArtTemplateTests {
    let layout = CatLayout.standard, geo = KeyboardGeometry.make(.ansi)
    @Test func templateHasArtboardEveryLayerPivotAndSwatch() throws {
        let svg = ArtTemplate.svg(layout: layout, geometry: geo)
        #expect(svg.contains(#"width="1000""#) && svg.contains(#"height="860""#) && svg.contains(#"viewBox="0 0 1000 860""#))
        for id in ArtSpec.requiredParts + ArtSpec.pivots { #expect(svg.contains(#"id="\#(id)""#)) }
        for t in PaletteToken.allCases { #expect(svg.contains(ArtPalette.canonical[t]!.hex)) }
        #expect(svg.components(separatedBy: #"class="template-key""#).count - 1 == geo.keys.count)
        _ = try XMLDocument(xmlString: svg) // well-formed
    }
    @Test func placeholderRendersAndPivotsSitWhereTheLayoutSays() throws {
        let svg = PlaceholderArt.svg(layout: layout, geometry: geo)
        let img = try #require(SVGRasterizer.image(svg: svg, pixelSize: CGSize(width: 1000, height: 860)))
        #expect(SVGRasterizer.alphaBounds(img) != nil)
        for id in ArtSpec.requiredParts { #expect(svg.contains(#"id="\#(id)""#)) }
        #expect(svg.contains(#"id="pivot-shoulder-L""#))
    }
    @Test func rasterizerFindsBoundsAndCentroid() throws {
        let svg = #"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><circle cx="30" cy="70" r="5" fill="#000"/></svg>"#
        let img = try #require(SVGRasterizer.image(svg: svg, pixelSize: CGSize(width: 100, height: 100)))
        let c = try #require(SVGRasterizer.alphaCentroid(img))
        #expect(abs(c.x - 30) < 0.6 && abs(c.y - 70) < 0.6) // y-down pixel space
    }
}
```

- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ArtTemplate` is undefined).
- [ ] **Step 3: Implement `SVGRasterizer`.**

  Load the image with `NSImage(data:)`, then draw it into an sRGB premultiplied `CGContext` of `pixelSize`. Bounds and centroid are computed in y-down pixel coordinates, so row 0 is the top.
- [ ] **Step 4: Implement `ArtTemplate.svg`.** All coordinates are canvas units × 5.
  1. A locked `<g id="template-guides">` holding the canvas frame.
  2. The keyboard: one `rect class="template-key"` per `geometry.keys` entry, positioned with `layout.canvasRect(keyRect:geometry:)`, plus the keyboard base from `layout.keyboardBase(_:)`.
  3. One empty `<g id="…">` per `requiredParts` entry, in the stacking order below.
  4. One `<circle id="…" r="6" fill="#FF2D55">` per pivot, at today's layout positions:
     - shoulders and rest paws: from `CatLayout`;
     - elbows: shoulder + (∓6, 9);
     - wrists: rest paw + (0, −5);
     - `anchor-mouth`: `layout.mouth`;
     - eyes: `layout.eyeL/R`;
     - ears: `layout.earPivotL/R`;
     - `pivot-head`: `layout.headPivot`;
     - `pivot-body`: `layout.bodyBase`;
     - tail pivots: spaced `tailSegmentLength` apart from `tailBase`, heading up and right.
  5. A `<g id="template-palette">`: one labelled 40×40 swatch per token, outside the canvas on the right (x ≥ 1000 is fine; the importer ignores `template-*`).

  **Stacking order (back to front):**
  1. `tail-1`…`tail-6`
  2. `body`, `body-sleep`
  3. keyboard guide
  4. `upperarm-L/R`, `forearm-L/R`, every `paw-*`
  5. `chest`
  6. `head`, `head-sleep`, `head-yawn`, `ear-L/R`, `muzzle`, the eye parts, `nose`, the mouth parts, `whiskers-L/R`
- [ ] **Step 5: Implement `PlaceholderArt.svg`.**

  It's the template with each part group filled by a simple shape in token colors, at the layout positions:
  - **Bones:** `forearm-L` is a straight 15-unit-wide rounded rect from the elbow to the wrist, long enough that its length is `ForelegRig.standard.forearm` (Task 4). `upperarm` is drawn the same way.
  - **Paw states:** four distinct ellipse shapes, so tests can tell them apart.
  - **`head-sleep` and `head-yawn`:** offset copies of the head.
  - **Shared gradient:** `head`, `body` and `chest` fill with one `<radialGradient id="furVolume">` in `<defs>`, with stops `furLight` → `furBase` → `furShadow`. This exercises the shared-gradient path.
  - **Pivots:** keep the template's pivot circles.

  It's a dev fixture only, never added to the app target.
- [ ] **Step 6: Implement the `catart` CLI.**

  Write `catart/main.swift` with the `template` and `placeholder` subcommands, writing to `--out`. Add the target to `project.yml`, run `make gen`, and add a Makefile target:
  - `art-template` runs `catart template --out docs/art/catav-template.svg`.
- [ ] **Step 7: Run the tests and confirm they pass.**

  Run `make test`, then `make art-template && head -c 300 docs/art/catav-template.svg`. Expected: `** TEST SUCCEEDED **`, and the file starts with `<svg` showing width 1000.
- [ ] **Step 8: Commit.**

  `git add CatKit/Art catart project.yml Makefile CatKitTests/ArtTemplateTests.swift docs/art/catav-template.svg && git commit -m "feat(art): template + placeholder generators, SVG rasterizer, catart CLI"`

---

### Task 3: Art importer and manifest

**Files:**
- Create: `CatKit/Art/ArtImporter.swift`, `CatKit/Art/ArtManifest.swift`
- Modify: `catart/main.swift` (the `import` subcommand); `Makefile` (an `art-placeholder` target imports the placeholder into `build/art-placeholder/`, which git ignores)
- Test: `CatKitTests/ArtImporterTests.swift`

**Interfaces:**
- **Consumes:** `ArtSpec`, `ArtPalette`, `SVGRasterizer`, `PlaceholderArt` (Tasks 1–2).
- **Produces:**

  `public struct ArtManifest: Codable, Sendable, Equatable`, with all stored properties `var`:
  - `version: Int` (= 1)
  - `parts: [ArtPart]`
  - `pivots: [String: CGPoint]` (canvas units)
  - `public func has(_ id: String) -> Bool`

  `public struct ArtPart: Codable, Sendable, Equatable` with:
  - `id: String`
  - `frame: CGRect` (canvas units)
  - `z: Int`

  `public enum ArtProblem: Sendable, Equatable, CustomStringConvertible`, with cases:
  - `.missingPart(String)`
  - `.missingPivot(String)`
  - `.forbidden(element: String, inPart: String?)`
  - `.offPalette(color: String, part: String)`
  - `.unknownID(String, suggestion: String?)`

  `public enum ArtImporter`:
  - `static func run(svg: String) -> (manifest: ArtManifest?, partSVGs: [String: String], problems: [ArtProblem])`
  - `static func write(manifest: ArtManifest, partSVGs: [String: String], to dir: URL) throws`, writing `manifest.json` and `parts/<id>.svg`
  - `static func read(from dir: URL) throws -> (ArtManifest, [String: String])`

  `extension CatLayout { public init(art: ArtManifest) }` sets:
  - shoulders, rest paws, eyes, mouth, ear pivots, head pivot, body base and tail base, from the pivots;
  - `foreleg` lengths, from the shoulder→elbow distance and the drawn forearm's elbow→wrist distance (Task 4's `ForelegRig`).

- [ ] **Step 1: Write the failing tests.**

```swift
@MainActor @Suite struct ArtImporterTests {
    let layout = CatLayout.standard, geo = KeyboardGeometry.make(.ansi)
    var placeholder: String { PlaceholderArt.svg(layout: layout, geometry: geo) }

    @Test func placeholderImportsCleanly() throws {
        let r = ArtImporter.run(svg: placeholder)
        #expect(r.problems.isEmpty)
        let m = try #require(r.manifest)
        for id in ArtSpec.requiredParts { #expect(m.has(id) && r.partSVGs[id] != nil) }
        #expect(m.pivots["pivot-shoulder-L"]!.distance(to: layout.shoulderL) < 0.5)
    }
    @Test func reportsEveryProblemAtOnce() {
        var svg = placeholder.replacingOccurrences(of: #"id="ear-L""#, with: #"id="Ear L""#)
        svg = svg.replacingOccurrences(of: #"id="pivot-elbow-R""#, with: #"id="x-elbow""#)
        svg = svg.replacingOccurrences(of: "</svg>", with: #"<filter id="f"><feGaussianBlur stdDeviation="2"/></filter></svg>"#)
        let p = ArtImporter.run(svg: svg).problems
        #expect(p.contains(.missingPart("ear-L")) && p.contains(.missingPivot("pivot-elbow-R")))
        #expect(p.contains { if case .forbidden(element: "filter", _) = $0 { true } else { false } })
        #expect(p.contains(.unknownID("Ear L", suggestion: "ear-L")))
    }
    @Test func pivotUnderTransformedGroup() throws {   // Review Focus 1
        var svg = placeholder
        let r = try #require(svg.range(of: #"<circle id="pivot-head"[^>]*/>"#, options: .regularExpression))
        svg.replaceSubrange(r, with: #"<g transform="translate(50 0)">"# + svg[r] + "</g>")
        let m = try #require(ArtImporter.run(svg: svg).manifest)
        #expect(abs(m.pivots["pivot-head"]!.x - (layout.headPivot.x + 10)) < 0.5) // 50 px / 5
    }
    @Test func partKeepsSharedGradient() throws {      // Review Focus 2
        let r = ArtImporter.run(svg: placeholder)
        let part = try #require(r.partSVGs["head"])
        #expect(part.contains("<defs") && part.contains("url(#"))
        #expect(SVGRasterizer.image(svg: part, pixelSize: CGSize(width: 200, height: 200)).flatMap { SVGRasterizer.alphaBounds($0) } != nil)
    }
    @Test func offPaletteColorOnFurIsRejected() {
        let svg = placeholder.replacingOccurrences(of: ArtPalette.canonical[.furBase]!.hex, with: "#202024", options: [], range: nil)
        #expect(ArtImporter.run(svg: svg).problems.contains { if case .offPalette = $0 { true } else { false } })
    }
    @Test func bundleRoundTrips() throws {
        let r = ArtImporter.run(svg: placeholder)
        let dir = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try ArtImporter.write(manifest: r.manifest!, partSVGs: r.partSVGs, to: dir)
        let (m, parts) = try ArtImporter.read(from: dir)
        #expect(m == r.manifest! && parts.count == r.partSVGs.count)
    }
}
```

- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ArtImporter` is undefined).
- [ ] **Step 3: Implement `ArtImporter.run`.**
  1. Parse with `XMLDocument`, collecting all `id`s.
  2. **Unknown IDs:** for each ID not in `requiredParts`, `pivots`, `template-*`, `optionalPartPrefixes` or `<defs>` children, report `unknownID`. Suggest the required ID whose lowercased form, with spaces replaced by `-`, matches.
  3. **Forbidden features:** check element names and attributes against `ArtSpec`, including `style` declarations.
  4. **Off-palette colors:** every color used in a fur part (`body*`, `chest`, `head*`, `ear-*`, `muzzle`, `upperarm-*`, `forearm-*`, `paw-*`, `tail-*`, `whiskers-*`) must be a token hex. Otherwise report `offPalette`. The exception is inside `paw-pads-*`, where pad pink is allowed.
  5. **Measure each part and pivot** by rendering: take a copy of the full document, set every other part and pivot to `display="none"` and hide `template-*`. Render at 1000×860, then:
     - parts: `alphaBounds` ÷ 5 = frame;
     - pivots: `alphaCentroid` ÷ 5 = point.
  6. **Per-part SVG:** the same "others hidden" document with `viewBox` set to the frame, in template pixels. It keeps every `<defs>`.
  7. **`z`:** document order.
- [ ] **Step 4: Implement `write`, `read`, `CatLayout(art:)` and `catart import`.**
  - **`catart import`:** prints each problem on its own line and exits with status 1 if there are any. Otherwise it writes the bundle.
  - **`art-placeholder` Makefile target:** `catart placeholder --out build/art-placeholder.svg && catart import build/art-placeholder.svg --out build/art-placeholder`.
- [ ] **Step 5: Run the tests and confirm they pass.**

  Run `make test && make art-placeholder && ls build/art-placeholder/parts | wc -l`. Expected: `** TEST SUCCEEDED **`, and the count equals `ArtSpec.requiredParts.count`.
- [ ] **Step 6: Commit.**

  `git add CatKit/Art catart Makefile CatKitTests/ArtImporterTests.swift && git commit -m "feat(art): importer validates illustrator SVG and writes the art bundle"`

---

### Task 4: Real forelegs, paw states, visible lift, layout-relative clips

**Files:**
- Create: `CatKit/Rig/ForelegSolver.swift`
- Modify: `CatKit/Animation/Pose.swift`, `CatKit/Animation/Clips.swift`, `CatKit/Animation/CatAnimator.swift`, `CatKit/Render/CatLayout.swift`, `CatKit/Render/CatRenderer.swift` (the fallback keeps its bow look)
- Test: `CatKitTests/ForelegTests.swift`; update `CatKitTests/AnimatorTests.swift` where it asserts `elbow` semantics

**Interfaces:**
- **Consumes:** `TwoBoneIK.solve` (existing), `CatLayout`.
- **Produces:**
  - `public struct ForelegRig: Sendable, Equatable` with fields:
    - `upper: CGFloat`
    - `forearm: CGFloat`
    - `wristToPaw: CGFloat`
    - `minForeshorten: CGFloat = 0.55`
    - `maxStretch: CGFloat = 1.12`
    - `static let standard = ForelegRig(upper: 14, forearm: 30, wristToPaw: 5)`
  - `CatLayout.foreleg: ForelegRig = .standard`
  - `public struct ForelegSolution: Sendable, Equatable` with `elbow`, `wrist`, `paw: CGPoint` and `forearmScale: CGFloat`
  - `public enum ForelegSolver`: `static func solve(shoulder: CGPoint, paw: CGPoint, side: Paw, rig: ForelegRig) -> ForelegSolution`
  - `public enum PawState: String, Sendable, Equatable, CaseIterable { case flat, curled, pads, groom }`
  - `PawPose` gains:
    - `wrist: CGPoint`
    - `state: PawState = .flat`
    - `lift: CGFloat = 0` (0…1)

    `elbow` is now the real elbow.
  - `Pose` gains scalar channels `sleepBlend` and `yawn` (0…1), both added to `scalarChannels`.
  - `PoseChannel.yawn`.
  - `Clip.make(_ id: ClipID, layout: CatLayout = .standard) -> Clip`.

- [ ] **Step 1: Write the failing tests.**

```swift
@Suite struct ForelegTests {
    let rig = ForelegRig.standard, sh = CGPoint(x: 84, y: 102)
    @Test func pawIsReachedAndWristSitsBehindIt() {
        let s = ForelegSolver.solve(shoulder: sh, paw: CGPoint(x: 70, y: 135), side: .left, rig: rig)
        #expect(s.paw.distance(to: CGPoint(x: 70, y: 135)) < 0.01)
        #expect(abs(s.wrist.distance(to: s.paw) - rig.wristToPaw) < 0.01)
    }
    @Test func forearmForeshortensNearTheBodyAndExtendsWhenReaching() {
        let rest = ForelegSolver.solve(shoulder: sh, paw: CGPoint(x: 89, y: 110.5), side: .left, rig: rig)
        let far = ForelegSolver.solve(shoulder: sh, paw: CGPoint(x: 40, y: 140), side: .left, rig: rig)
        #expect(rest.forearmScale >= 0.55 && rest.forearmScale < 0.7)
        #expect(far.forearmScale > 0.95 && far.forearmScale <= 1)
    }
    @Test func elbowBendsOutward() {
        let l = ForelegSolver.solve(shoulder: sh, paw: CGPoint(x: 86, y: 120), side: .left, rig: rig)
        let r = ForelegSolver.solve(shoulder: CGPoint(x: 116, y: 102), paw: CGPoint(x: 114, y: 120), side: .right, rig: rig)
        #expect(l.elbow.x < min(sh.x, l.wrist.x) && r.elbow.x > max(116, r.wrist.x))
    }
    @Test func clipsMatchTodayOnStandardLayoutAndFollowAMovedFace() {
        let std = Clip.make(.idle(.groom), layout: .standard).sample(at: 0.95)
        #expect(std.pawR!.distance(to: CGPoint(x: 104, y: 83.5)) < 0.001) // today's golden value
        var moved = CatLayout.standard; moved.mouth = moved.mouth + CGPoint(x: 6, y: 4)
        let m = Clip.make(.idle(.groom), layout: moved).sample(at: 0.95)
        #expect(m.pawR!.distance(to: CGPoint(x: 110, y: 87.5)) < 0.001)
    }
}

// in AnimatorTests (uses its existing `output(_:commands:action:)`, `qTarget()`, `layout`, `geometry`, `dt`):
@Test func pawLiftsCurledBetweenTapsAndLandsFlat() {
    var a = CatAnimator(layout: layout, geometry: geometry); var t = 0.0
    func run(_ o: BrainOutput, until end: Double) -> Pose {
        var p = a.pose; while t < end - 1e-9 { t += dt; p = a.step(o, dt: dt, now: t) }; return p
    }
    _ = run(output(.idle), until: 0.5)
    t += dt; _ = a.step(output(.typing, commands: [.press(.left, target: qTarget(), hold: false, isReturn: false, code: .q)]), dt: dt, now: t)
    var p = run(output(.typing), until: t + 0.09)
    #expect(p.pawL.state == .flat && p.pawL.press > 0.5)     // just landed: flat, pressing
    p = run(output(.typing), until: t + 0.25)
    #expect(p.pawL.state == .curled && p.pawL.lift > 0.5)    // hovering between taps
    p = run(output(.idle), until: t + 1.5)
    #expect(p.pawL.state == .flat && p.pawL.lift < 0.05)     // typing stopped: settles
}
@Test func moodsAndClipsSetPawStates() {
    func settle(_ o: BrainOutput, _ secs: Double) -> Pose {
        var a = CatAnimator(layout: layout, geometry: geometry); var p = a.pose; var t = 0.0
        while t < secs { t += dt; p = a.step(o, dt: dt, now: t) }; return p
    }
    func play(_ action: IdleAction, sampleAt s: Double) -> Pose {
        var a = CatAnimator(layout: layout, geometry: geometry)
        var p = a.step(output(.idle, action: action), dt: dt, now: dt); var t = dt
        while t < s { t += dt; p = a.step(output(.idle), dt: dt, now: t) }; return p
    }
    let cover = settle(output(.coveringEyes), 1)
    #expect(cover.pawL.state == .pads && cover.pawR.state == .pads)
    let dragged = settle(output(.dragged), 1)
    #expect(dragged.pawL.state == .curled && dragged.pawR.state == .curled)
    #expect(settle(output(.asleep), 3).sleepBlend > 0.9)
    #expect(play(.wave, sampleAt: 0.4).pawR.state == .pads)
    #expect(play(.groom, sampleAt: 1.0).pawR.state == .groom)
    #expect(play(.yawn, sampleAt: 1.3).yawn > 0.8)            // yawn clip is wide from 1.0 to 1.6 s
}
```

- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ForelegRig` and `PawState` are undefined).
- [ ] **Step 3: Implement `ForelegSolver.solve`.** Algorithm:
  1. `wrist = paw − normalize(paw − shoulder) · wristToPaw`.
  2. `d = |wrist − shoulder|`.
  3. `forearmScale = clamp((d − upper) / forearm, minForeshorten, 1)`.
  4. `lower = forearm · forearmScale`.
  5. `TwoBoneIK.solve(shoulder:, target: wrist, upper:, lower:, bendOutward: side == .left ? .left : .right, maxStretch:)`. If the result stretched, scale `wrist` and `paw` along the line.
- [ ] **Step 4: Update `Pose`, `Clips` and `CatAnimator`.**
  - **`Clip.make(_:layout:)`.** Every hard-coded paw point becomes `anchor + offset`, where the offset is today's point minus the anchor in `.standard`. Anchors:
    - knead and stretch: `restPawL/R`;
    - groom: `mouth`;
    - wave: `eyeR` (today's hi (139, 66) = `eyeR` + (26, 3)).

    Add `.yawn: 1` to the yawn clip's two "wide" keys (1.0 s and 1.6 s), and 0 elsewhere.
  - **Mood paw points in `basePose()`:** these are the asleep and dragged points. Make them anchor-relative the same way: rest paws for asleep, shoulders for dragged.
  - **Sleep blend:** `sleepBlend = 1` while asleep.
  - **Visible lift:** add `hoverUntil` and `liftSpring` (half-life 0.06) to `Arm`.
    - 0.06 s after a landing, while `typingUntil` hasn't passed, the target lift is 1. The paw position is the key point raised 6 units, and the state is `.curled`.
    - When the next press starts, the lift goes to 0 and the paw strikes. Keep the existing ≤90 ms move duration.
    - When typing ends, the lift goes to 0 and the state returns to `.flat`.
  - **States from moods and clips:**
    - coveringEyes → `.pads` on both paws;
    - dragged → `.curled` on both paws;
    - active `.idle(.wave)` with paw weight > 0.5 → right paw `.pads`;
    - active `.idle(.groom)` with weight > 0.5 → right paw `.groom`.
  - **Solving:** replace `foreleg()` with `ForelegSolver`, filling `elbow`, `wrist` and `paw`.
  - **Fallback renderer:** move the old bow-control math into `CatRenderer` as a `private static func bowControl(shoulder:paw:side:) -> CGPoint` and use it instead of `PawPose.elbow`, so the code-drawn fallback looks unchanged.
- [ ] **Step 5: Run the tests and confirm they pass.**

  Run `make test`. Expected: `** TEST SUCCEEDED **`, with all previous tests still green; update any that asserted the old `elbow` meaning.
- [ ] **Step 6: Check the fallback visually.**

  Run `make snap SCENARIO=typing SNAPOUT=build/t4`, then open `build/t4/typing-sheet.png`. Expected: it looks like today's sheet. The fallback is unchanged.
- [ ] **Step 7: Commit.**

  `git add CatKit CatKitTests && git commit -m "feat(rig): two-bone forelegs with foreshortening, paw states, visible lift, layout-relative clips"`

---

### Task 5: ArtLibrary (loading, recoloring, image cache)

**Files:**
- Create: `CatKit/Render/Illustrated/ArtLibrary.swift`
- Test: `CatKitTests/ArtLibraryTests.swift`

**Interfaces:**
- **Consumes:**
  - `ArtImporter.read(from:)`
  - `ArtManifest`
  - `ArtPalette.values(coat:eyes:)` and `ArtPalette.recolor`
  - `SVGRasterizer.image`
  - `ArtSpec.coatRequirements`
- **Produces:** `@MainActor public final class ArtLibrary` with:
  - `public init(directory: URL) throws`
  - `public init(manifest: ArtManifest, partSVGs: [String: String])`
  - `public let manifest: ArtManifest`
  - `public var availableCoats: [FurColor]`, in `FurColor.allCases` order, filtered by `coatRequirements` and the parts present
  - `public var availableAccessories: [Accessory]`: `.none` plus each `acc-<rawValue>` present
  - `public func image(part: String, theme: CatTheme, pixelsPerUnit: CGFloat) -> CGImage?`: cached by (part, coat, eyes, pixelsPerUnit rounded to 0.25)
  - `public var cacheCount: Int` (for tests)

- [ ] **Step 1: Write the failing tests.**

```swift
@MainActor @Suite struct ArtLibraryTests {
    func lib() -> ArtLibrary {
        let r = ArtImporter.run(svg: PlaceholderArt.svg(layout: .standard, geometry: .make(.ansi)))
        return ArtLibrary(manifest: r.manifest!, partSVGs: r.partSVGs)
    }
    @Test func leanScopeCoatsAndAccessories() {
        #expect(lib().availableCoats == [.ink, .smoke])
        #expect(lib().availableAccessories == [.none])
    }
    @Test func imageSizeFollowsPixelsPerUnit() throws {
        let l = lib(), f = l.manifest.parts.first { $0.id == "head" }!.frame
        let img = try #require(l.image(part: "head", theme: .ink, pixelsPerUnit: 2))
        #expect(abs(CGFloat(img.width) - f.width * 2) <= 1)
    }
    @Test func cacheHitsAndThemeMisses() {
        let l = lib()
        _ = l.image(part: "head", theme: .ink, pixelsPerUnit: 2); _ = l.image(part: "head", theme: .ink, pixelsPerUnit: 2)
        #expect(l.cacheCount == 1)
        _ = l.image(part: "head", theme: CatTheme(fur: .smoke), pixelsPerUnit: 2)
        #expect(l.cacheCount == 2)
    }
}
```

- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ArtLibrary` is undefined).
- [ ] **Step 3: Implement `ArtLibrary`.** For each part: recolor the part SVG, then rasterize it at `frame.size × pixelsPerUnit` (rounded up). No eviction is needed: there are fewer than 70 parts, and themes × scales stay small. Clear the cache when the theme changes.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: `** TEST SUCCEEDED **`.
- [ ] **Step 5: Commit.**

  `git add CatKit/Render/Illustrated CatKitTests/ArtLibraryTests.swift && git commit -m "feat(art): ArtLibrary loads, recolors and caches part images"`

---

### Task 6: IllustratedCat renderer, hosted by CatRenderer

**Files:**
- Create: `CatKit/Render/Illustrated/IllustratedCat.swift`
- Modify:
  - `CatKit/Render/CatRenderer.swift`: an `art: ArtLibrary?` init parameter. With art present, the code-drawn cat layers (body, head, arms, tail, rim, accessories) are not added; `IllustratedCat.container` is inserted between the shadows and the keyboard, and the paws are added above the keyboard. `layout(bounds:scale:)`, `setTheme` and `apply` forward to it.
  - `CatKit/View/CatView.swift`: an `art: ArtLibrary? = nil` init parameter, passed through. Uses `CatLayout(art:)` when art exists.
- Test: `CatKitTests/IllustratedCatTests.swift`

**Interfaces:**
- **Consumes:** `ArtLibrary` (Task 5); `Pose`, `PawPose.state/lift/wrist/elbow`, `sleepBlend`, `yawn` (Task 4); `CatLayout(art:)` (Task 3).
- **Produces:** `@MainActor public final class IllustratedCat` with:
  - `public init(library: ArtLibrary, layout: CatLayout)`
  - `public let container: CALayer`
  - `public let pawContainer: CALayer`: paws and forearms, layered above the keyboard
  - `public func setTheme(_ t: CatTheme)`
  - `public func setPixelsPerUnit(_ k: CGFloat)`
  - `public func apply(_ pose: Pose)`
  - `public func layer(_ part: String) -> CALayer?`: for tests

- [ ] **Step 1: Write the failing tests.**

```swift
@MainActor @Suite struct IllustratedCatTests {
    func make() -> IllustratedCat {
        let r = ArtImporter.run(svg: PlaceholderArt.svg(layout: .standard, geometry: .make(.ansi)))
        let lib = ArtLibrary(manifest: r.manifest!, partSVGs: r.partSVGs)
        let c = IllustratedCat(library: lib, layout: CatLayout(art: r.manifest!)); c.setPixelsPerUnit(2); return c
    }
    @Test func closedEyesSwapIn() {
        let c = make(); var p = Pose(); p.eyeOpen = 0; c.apply(p)
        #expect(c.layer("eye-L-closed")!.opacity > 0.99 && c.layer("eye-L-iris")!.isHidden)
    }
    @Test func pawStateShowsExactlyOnePawPart() {
        let c = make(); var p = Pose(); p.pawL.state = .curled; c.apply(p)
        let shown = ["paw-flat-L", "paw-curled-L", "paw-pads-L", "paw-groom-L"].filter { !c.layer($0)!.isHidden && c.layer($0)!.opacity > 0.5 }
        #expect(shown == ["paw-curled-L"])
    }
    @Test func forearmSpansElbowToWrist() {
        let c = make(); var p = Pose()
        p.pawL.elbow = CGPoint(x: 74, y: 112); p.pawL.wrist = CGPoint(x: 70, y: 132); c.apply(p)
        let l = c.layer("forearm-L")!
        // the layer's mapped pivot points (proximal, distal) land on elbow and wrist within 0.05 units
        #expect(c.mappedPivots("forearm-L").0.distance(to: p.pawL.elbow) < 0.05)
        #expect(c.mappedPivots("forearm-L").1.distance(to: p.pawL.wrist) < 0.05)
        _ = l
    }
    @Test func sleepBlendCrossfadesHeadAndBody() {
        let c = make(); var p = Pose(); p.sleepBlend = 1; c.apply(p)
        #expect(c.layer("head-sleep")!.opacity > 0.99 && c.layer("head")!.opacity < 0.01)
        #expect(c.layer("body-sleep")!.opacity > 0.99)
    }
    @Test func rescaleRerendersImages() {        // Review Focus 3
        let c = make(); let w1 = (c.layer("head")!.contents as! CGImage).width
        c.setPixelsPerUnit(4); #expect((c.layer("head")!.contents as! CGImage).width >= w1 * 2 - 1)
    }
    @Test func themeSwapRecolors() {              // Review Focus 3
        let c = make(); let a = c.layer("head")!.contents as! CGImage
        c.setTheme(CatTheme(fur: .smoke)); let b = c.layer("head")!.contents as! CGImage
        #expect(a !== b)
    }
    @Test func missingAlternatesFallBack() {      // Review Focus 4
        var r = ArtImporter.run(svg: PlaceholderArt.svg(layout: .standard, geometry: .make(.ansi)))
        r.manifest!.parts.removeAll { $0.id == "head-yawn" || $0.id == "head-sleep" }
        let c = IllustratedCat(library: ArtLibrary(manifest: r.manifest!, partSVGs: r.partSVGs), layout: CatLayout(art: r.manifest!))
        var p = Pose(); p.yawn = 1; p.sleepBlend = 1; c.apply(p)
        #expect(c.layer("head")!.opacity > 0.99 && c.layer("mouth-yawn")!.opacity > 0.5)
    }
}
```

`IllustratedCat` also exposes `func mappedPivots(_ part: String) -> (CGPoint, CGPoint)` for tests. It returns the part's proximal and distal pivots after its current transform, in canvas units.

- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`IllustratedCat` is undefined).
- [ ] **Step 3: Implement `IllustratedCat`.** Each part is a `CALayer` with `frame = manifest frame`, `contents` from `ArtLibrary`, and `anchorPoint` at its proximal pivot. Mapping:
  - **Group hierarchy:**
    - the **body group** rotates by `layout.leanAngle(bodyLean)` about `pivot-body`, with breath and squash scale;
    - the **head group** translates by `headOffset` and rotates by `headTilt` about `pivot-head`;
    - the **ears** rotate by `earL/R` about their pivots;
    - the **whiskers** rotate by `whiskers · 0.25` rad.
  - **Eyes:**
    - iris and pupil translate by `gaze · (2.2, 1.6)` units;
    - pupil `scaleX = 0.25 + 0.75 · pupil`;
    - `lid-upper` translates down by `(1 − min(eyeOpen, 1)) · eyeHeight` and rotates by `±lidTilt`;
    - `lid-lower` translates up by `eyeSmile · eyeHeight · 0.45`.
  - **Eye swaps:**
    - `closed` opacity = `1 − smoothstep(0.05, 0.25, eyeOpen)`, with the open-eye parts fading oppositely;
    - `happy` opacity = `smoothstep(0.5, 0.8, eyeSmile)`, with the open eye hidden when `happy` is above 0.99.
  - **Mouth:**
    - `mouth-open` shows when `0.15 < mouthOpen`;
    - `mouth-yawn` cross-fades by `yawn`;
    - `tongue-lick` cross-fades by `tongue`.
  - **Head and body alternates:**
    - `head-sleep` and `body-sleep` cross-fade by `sleepBlend`;
    - `head-yawn` cross-fades by `yawn`;
    - if a part is missing, the base part stays at opacity 1.
  - **Forearm:** rotated and scaled along its axis so its drawn elbow→wrist pivots map exactly onto `pawX.elbow` → `pawX.wrist`. Same for `upperarm`, shoulder→elbow.
  - **Paw part for the current state:**
    - placed with its wrist pivot on `pawX.wrist`;
    - rotated by `0.35 ×` the forearm's rotation away from its drawn angle;
    - `scale = pawScale · layout.depth(atY:) · (1 − 0.06 · press)`;
    - lifted by `lift · 6` units;
    - the other paw states are hidden, with a cross-fade when the state changes.
  - **Tail:** segments chain by `tailAngles`, each segment anchored at its pivot.
  - **Accessories:** `acc-*` layers are shown only when `theme.accessory` matches and the part exists.
  - **Discrete swaps:** fade via `CABasicAnimation` on opacity, 0.1 s. Disable implicit actions for transforms.
- [ ] **Step 4: Host `IllustratedCat` in `CatRenderer` and `CatView`.** Then add a renderer test, `RendererTests.illustratedRendersNonEmpty`. It makes a `CatView(…, art: lib)`, calls `snapshot`, and expects an opaque fraction > 0.1 and dark-fur pixels present.
- [ ] **Step 5: Run the tests and confirm they pass.** Run `make test`. Expected: `** TEST SUCCEEDED **`.
- [ ] **Step 6: Commit.**

  `git add CatKit CatKitTests && git commit -m "feat(render): IllustratedCat maps Pose onto illustrated parts; CatRenderer hosts it"`

---

### Task 7: App integration and hiding missing art

**Files:**
- Modify:
  - `Catav/App/AppModel.swift`: load `ArtLibrary(directory: Bundle.main.url(forResource: "CatArt", withExtension: nil)!)` when that URL exists, otherwise `nil`. Expose `art`.
  - `Catav/Window/CatWindowController.swift`, `Catav/UI/CatPreview.swift`, `Catav/UI/Settings/SettingsView.swift`, `Catav/UI/Onboarding/OnboardingView.swift`: pass `art` through, and show only `availableCoats` and `availableAccessories`. Hide the accessory row when only `.none` is available.
  - `CatKit/Render/CatTheme.swift`: add `public func resolved(coats: [FurColor], accessories: [Accessory]) -> CatTheme`.
  - `project.yml`: add the `Catav/Resources/CatArt` folder reference as a resource, only if the folder exists (the XcodeGen `optional: true` source).
- Test: `CatKitTests/ArtLibraryTests.swift` (add)

**Interfaces:**
- **Consumes:** `ArtLibrary.availableCoats/availableAccessories` (Task 5), `CatView(…, art:)` (Task 6).
- **Produces:** `CatTheme.resolved(coats:accessories:)`.

- [ ] **Step 1: Write the failing test.**

```swift
@Test func hiddenCoatFallsBackToInk() {          // Review Focus 5
    let saved = CatTheme(fur: .snow, eyes: .blue, accessory: .scarf, keyboard: .silver)
    let r = saved.resolved(coats: [.ink, .smoke], accessories: [.none])
    #expect(r.fur == .ink && r.accessory == .none && r.eyes == .blue && r.keyboard == .silver)
    #expect(CatTheme(fur: .smoke).resolved(coats: [.ink, .smoke], accessories: [.none]).fur == .smoke)
}
```

- [ ] **Step 2: Run the test and confirm it fails.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`resolved` is undefined).
- [ ] **Step 3: Implement `resolved` and the app wiring.**
  - Apply `resolved` wherever `AppSettings.theme` is read for rendering.
  - The stored setting is **not** overwritten. If the art for a coat arrives later, the user's choice comes back.
- [ ] **Step 4: Run the tests and confirm they pass.**

  Run `make test && make build`. Expected: `** TEST SUCCEEDED **`, then `BUILD SUCCEEDED`.
- [ ] **Step 5: Check the app with placeholder art.**
  1. Run `cp -R build/art-placeholder Catav/Resources/CatArt && make gen && make run ARGS="-CatavDemo typing"`. Let it run for 5 s, then `make stop`.
  2. Remove the copy with `rm -rf Catav/Resources/CatArt && make gen`, because placeholder art never ships.

  Expected:
  - the app launches without crashing;
  - `make snap` with `--art build/art-placeholder` (Task 8) shows the placeholder cat typing;
  - `git status` shows no `Catav/Resources/CatArt`.
- [ ] **Step 6: Commit.**

  `git add Catav CatKit project.yml CatKitTests && git commit -m "feat(app): load illustrated art when bundled; hide coats/accessories without art"`

---

### Task 8: Review tooling (videos and in-app pose sheet)

**Files:**
- Modify: `catsnap/main.swift`, `catsnap/Scenarios.swift`, `Makefile`

**Interfaces:**
- **Consumes:** `CatView(…, art:)`, `ArtLibrary(directory:)`.
- **Produces:**
  - `catsnap --art <dir>`: renders with illustrated art.
  - `--video`: also writes `<scenario>.mp4` at 30 fps. Frames come from `advance(by: 1/30)`, encoded by `ffmpeg -y -framerate 30 -i %04d.png -pix_fmt yuv420p`.
  - `--scenario posesheet`: a 4×2 grid of the eight key poses with labels:
    1. Resting
    2. Pressing G
    3. Reaching Q
    4. Paw lifted
    5. Asleep
    6. Covering eyes
    7. Petted
    8. Mid-yawn
  - `make review ART=<dir>`: runs `posesheet` plus `--video` for typing, fallAsleep, wake, petting, secure, wave, groom, yawn and stretch into `build/review/`.

- [ ] **Step 1: Implement `--art`, `--video` and `posesheet`.**

  Each key pose is reached by driving the existing scenario events to a fixed time:
  - Resting: idle at 0.5 s.
  - Pressing G: a press on `.g` at 0.05 s, sampled at the landing (+0.07 s).
  - Reaching Q: a press on `.q`, sampled at the landing.
  - Paw lifted: a press on `.d`, sampled at +0.22 s.
  - Asleep: the sleep scenario at 125 s.
  - Covering eyes: the secure scenario at 1.5 s.
  - Petted: the petting scenario at 3 s.
  - Mid-yawn: the yawn action at its peak.
- [ ] **Step 2: Verify the outputs.**

  Run `make art-placeholder && make review ART=build/art-placeholder && ls build/review`. Then `ffprobe -v error -show_entries stream=width,height,nb_frames build/review/typing.mp4`.

  Expected:
  - `posesheet.png` and nine `.mp4` files exist;
  - ffprobe prints a width and height and more than 30 frames.

  Open `posesheet.png` and check that the eight placeholder poses are distinct: the paw states and the closed, happy and yawn heads all show.
- [ ] **Step 3: Commit.**

  `git add catsnap Makefile && git commit -m "feat(tools): catsnap --art/--video and an in-app pose sheet for art review"`

---

### Task 9: Illustrator package

**Files:**
- Create:
  - `docs/art/illustrator-brief.md`
  - `docs/art/references/` (the two front-view photos used in brainstorming, plus 2–4 more)
  - `docs/art/references/CREDITS.md`
- Regenerate: `docs/art/catav-template.svg` (`make art-template`)

**Interfaces:**
- **Consumes:** the spec's §5 (art direction) and §6 (deliverables), `ArtSpec` (exact IDs), and `ArtPalette.canonical` (exact swatches).

- [ ] **Step 1: Write `docs/art/illustrator-brief.md`.** Write it for an outside illustrator who has never seen the project, in plain English with no internal names. Sections:
  1. The product, in two sentences.
  2. Art direction: §5 of the spec, including the measured proportions and the do and don't lists.
  3. Milestones 1–4 and the optional add-ons (Snow shading pass, Ginger stripes, Calico patches, the four accessories), each priced separately.
  4. Files and format: the rules from §6.2.
  5. The parts list: every ID from `ArtSpec.requiredParts`, grouped as in §6.3, each with a one-line description.
  6. Pivots: every ID from `ArtSpec.pivots`, with what it marks.
  7. The palette swatches, with their hex values.
  8. Acceptance (§6.4).
  9. Rights: full commercial assignment of the art and source files, and the design must be original.
  10. How to self-check: "run `catart import` or send the file; we reply with any problems."
- [ ] **Step 2: Gather the references.**
  1. Copy `build/refs/lying/24.jpg` and `build/refs/lying/18.jpg` into `docs/art/references/`.
  2. Fetch 2–4 more free-licensed front-view photos of lying cats or kittens. Use the Wikimedia Commons category "Lying cats (front feet forward)", via `Special:FilePath?width=1200`.
  3. For each photo, record the title, author, license and file-page URL in `CREDITS.md`. Get them from the Commons API with `prop=imageinfo&iiprop=extmetadata`.
- [ ] **Step 3: Self-check the package.**
  - Every ID in the brief must match `ArtSpec`. Check with `grep -o '\`[a-z0-9-]*-[LR]\?\`' docs/art/illustrator-brief.md` against `ArtSpec`, by eye.
  - The template must open in a browser, which you can check with Playwright at `http://127.0.0.1:<port>/docs/art/catav-template.svg`.
- [ ] **Step 4: Commit.**

  `git add docs/art && git commit -m "docs(art): illustrator brief, template and reference photos"`

---

### Task 10: Energy check and wrap-up

**Files:**
- Modify: `README.md`, adding an "Art pipeline" section with `make art-template`, `catart import <svg> --out Catav/Resources/CatArt`, `make review ART=…`, and the fact that placeholder art never ships.

- [ ] **Step 1: Measure energy with placeholder art in a Release build.**
  1. Temporarily copy `build/art-placeholder` to `Catav/Resources/CatArt` and run `make install`.
  2. Run `open ~/Applications/Catav.app --args -CatavDemo typing` and sample CPU for 20 s with `top -l 20 -pid $(pgrep -x Catav) -stats cpu | tail -15`.
  3. Repeat with `-CatavDemo sleep`.
  4. Quit, remove `Catav/Resources/CatArt`, then run `make gen && make install` to restore the shipping build.

  Expected: the typing average is ≤ 5% and the sleep average is ≤ 1%. If either is over, profile the `apply` path (the likely cause is re-setting `contents` each frame) and fix it before continuing.
- [ ] **Step 2: Run the full suite.** Run `make test`. Expected: `** TEST SUCCEEDED **`.
- [ ] **Step 3: Commit.**

  `git add README.md && git commit -m "docs: art pipeline in README"`
