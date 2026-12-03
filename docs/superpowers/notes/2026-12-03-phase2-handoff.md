# Phase 2 handoff: drawing in Rust (2026-12-03)

Phase 2 (`docs/superpowers/plans/2026-12-02-rust-drawing.md`) ported every Swift drawing into `rust/catav-draw`, with `rust/catav-snap` as catsnap's twin. This note keeps what the execution learned. The per-task scratch workspace was deleted at merge.

## Where it ended

- **Parity** (`make snap-parity`), every catsnap scenario, action and preview against the unmodified Swift catsnap:
  - 140 pt: 1053 / 1061 pass, plus the 8 paper-clip-at-rest frames accepted as known deviations (worst block 33.00 against the limit of 32; `rust/catav-snap/tests/known_deviations.txt`);
  - 240 pt: 1061 / 1061.
  - The 14 gallery themes pass at 140 / 180 / 240 / 320.
- **Regression hashes** (`rust/catav-snap/tests/snap_hashes.txt`) freeze every frame at 140, macOS only.
- **Render cost** (`docs/superpowers/notes/2026-12-02-render-cost.md`), app config at 240:
  - idle 1.45 ms, typing 1.86 ms, against the plan's 0.35 / 0.60 ms targets, which are missed;
  - that is 4.3 % of a core at 30 fps idle and about 11 % at 60 fps typing.
- **Review sheets for a person:** `make snap-review` writes `build/parity/review/`. Start with `overview.png`.

## Core Graphics findings

These are binding for any backend that must match today's look. Each one is pinned by a case in `rust/catav-draw/tests/data/cg_refs.swift`.

- Task 3 findings (binding for later tasks): `render(in:)` honours group opacity (subtree, and fill+stroke, composited before opacity) and IGNORES `zPosition` (sublayer order). Ruling: in parity mode (`ca_animations: false`) draw in sublayer order; on screen (`ca_animations: true`) sort the arm containers by zPosition like on-screen CA. `RGBA::gray` = CG generic gray γ1.8. CAGradientLayer blends in Generic RGB with gamut clipping. Dashed strokes ≤ 1 device px get butt caps. API names: `NodeId(&'static str, u32)`; path builders and `union_outline` return `Option`; `MutablePath::add_arc_tangent`; `ParityResult { passes, worst_block, worst_at, mean }` in `catav_draw::parity`; the `Fonts` trait lives in `raster`.
- Task 4 findings + ruling (binding): `render(in:)` IGNORES `shadowPath` (shadows come only from drawn content, so shadow-only layers like the ground shadows are absent from catsnap) and applies a layer's OWN opacity to its shadow and its content separately (only an ancestor's opacity groups both). Ruling: `RenderOptions { on_screen: bool, text: bool }` (replaces the plan's `ca_animations` everywhere): `on_screen: false` = parity/catsnap = render(in:) semantics (shadows emitted with `path: None`, arms in sublayer order, no CA animations); `on_screen: true` = the live app = on-screen CA (shadowPath shadows incl. ground shadows and keycap glows, arms sorted by zPosition, pop-ups/Zzz/release fades). Renderers emit both forms from one code path switched by `on_screen`. Shadow blur: `blur::sigma_for(r, ds) = ceil(r·ds)/2` px, CG's Gaussian sampled at whole px cut at ±2σ; offsets rounded to whole base px. `Fonts::line_width` exists.
- Map corrections (Task 4): map §3's shadow row ("Shadow-only layers (ground)… only the blur is drawn") and §8.6's first bullet ("CA composites … and its shadow before applying opacity") are SUPERSEDED by the Task 4 findings above: under render(in:) shadow-only layers cast nothing and a layer's own opacity applies to shadow and content separately.
- Thin-stroke finding (binding; Task 8 supersedes Task 7's version, map §8.8 and the Task 3 note): CG draws SOLID strokes ≤ 1 device px wide as 1 px at the width's share of the color. Segments are butt-ended EXCEPT a lone axis-aligned segment, which gets square caps at its true width; where segments meet they add up into continuous coverage (end-add), crossings take max + ¼·min, and curves are drawn in halves. Pinned by the CG oracle cases stroke_thin_* in rust/catav-draw/tests/data/cg_refs.swift (stroke_thin_props_{small,large} from Task 8). The model is empirical: sharp sub-pixel corners still differ (paper clip @140 at 33.00 — accepted known deviation).
- Task 11 findings (binding; each pinned by a CG reference case in rust/catav-draw/tests/data/cg_refs.swift):
  - CG strokes polylines of ≥ 256 straight segments in runs of 127 (the garland's shadow); the rasterizer does the same (also on screen — whether on-screen CA does is a phase 3 check).
  - Strokes wider than 2 device px get exact area coverage, not tiny-skia's quarter-pixel edges (headphones band, confetti streamer); render cost unchanged.
  - The thin-stroke model (≤ 1 device px) applies only when the transform scales x and y alike (tolerance 1e-6, f32 transforms; CG's cut-off ≈ 1e-8); otherwise strokes are filled as true outlines (holiday scarf flakes).

## Carries into phase 3: the Mac on Rust

- **Energy.** Rendering alone exceeds the spec §4 energy gate at idle, asleep and with Christmas. Decide between dirty rects and the Core Animation backend (the spec §4 fallback) before the gate. `catav-ffi` must build catav-draw and tiny-skia at opt-level 3; under fat LTO the final crate's level wins.
- **Stepping contract.** To draw, step the session once per displayed frame and call `Renderer::apply` right after that step. `CatSession::advance`'s frames are for tests and traces.
- **Pause.** Call `Renderer::clear_popups()` alongside `CatSession::set_paused(true)`.
- **If frames ever carry their own time** (the better fix for the stepping contract), update the batch half of `a_release_fade_starts_at_the_step_the_key_went_up`, which pins today's misuse result.
- **Fonts.** Construct the renderer with its fonts. `set_fonts` defaults to `NoText`, which makes bubbles square, and raster gets its `&dyn Fonts` separately.
- **Keyboard geometry has two owners:** `Renderer::set_geometry` and the session's `Cat`. Sync them in `apply` or assert.
- **NodeIds aren't unique.** Wrapper groups share their child's id: `into_group`, `Union::node`, `rimFill`, `bulbBody#ix`, `garlandShadow`. The raster cache keys on path + id + occurrence. A CALayer backend must do the same or make the ids unique.
- **`is_static` means "reuse needs an equal subtree".** It does not mean "rasterize once": keyCaps and bulbs change.
- **One `Cache` per view.**
- **Session clock.** `CatSession::now()` is stale between live ticks and while paused. Add a clock hook. Also: CatTheme Codable for settings; FrameRatePreference / StatusText on the frame; the FFI validates ids through the catalog; SettingsStorage snapshot-in, writes-out.
- **FFI hardening:**
  - `Paint::linear` indexes `locations[i]`, so use `.get`;
  - `CatSession::skip` must reject non-finite seconds;
  - `POPUP_LIFETIME` and `POPUP_DURATION` are defined twice.
- **Pop-up text keeps 2 chars, not 2 graphemes.** That's a visible difference for keys that type several scalars.
- **On-screen behaviour to check by eye** (parity can't see it):
  - shadow radius and offset at backing scale (the code assumes render(in:)'s base space);
  - text `backing_shift` under scaled groups;
  - whether Swift's 0.12 s bubble yield fade ever shows (CATransaction's completion block may remove the bubble at once);
  - the Zzz easeOut warping children's time;
  - the release-fade sRGB lerp;
  - the bubble shadow offset sign;
  - polyline runs of 127 on screen.
- **Labels.** The Renderer has no `set_labels` (CatView.labels). `keyboard_layers.rs`'s letter/digit test differs from Swift's `CharacterSet.letters ∪ decimalDigits` for Carbon labels such as AZERTY "²".
- **Before the Swift cleanup:**
  - move the golden fixtures from `CatKitTests/BehaviorGolden/Fixtures` into `rust/`;
  - `rust/catav-snap/tests/harness.rs` reads `catsnap/Scenarios.swift` and `CatKit/Render/CatTheme.swift`, so replace those reads with checked-in lists.
- **Memory.** Measure the app's real memory: fonts on the heap (about 12.8 MB), spare layers, scratch.

## Carries into phase 4: Windows and Linux

- JIS "英数" / "かな" labels draw `.notdef`; there's no CJK fallback font yet.
- The bundled fallback font and the Windows and Linux font loaders.
- `iso_and_jis_draw_every_cap` covers only parity mode with no text. Add on-screen and real-font JIS coverage.
- CPU cost matters here too: there is no Core Animation fallback on these platforms.

## Carries into phase 5: packaging and CI

- `tests/text.rs` and `tests/shadows.rs` expect the Mac fonts. Gate them to macOS, skip them when `MacFonts::load()` is `None`, and pin the SF revision for `text_metrics.txt`.
- `cargo deny` will flag `png`'s duplicate `miniz_oxide` (0.8.9 / 0.9.1). It's a dev tool only, so allowlist it.
- Whether the regression hashes are identical on x86 and arm64 Macs.

## Rulings made during execution

- Task 3: Ruling: union outline — masked strokes failed parity (head 64.5); the analytic curve-cutting outline (cut each part at crossings, drop buried pieces, stroke the rest, round caps) passes (23.5) with no new dependency — accept it instead of the plan's polygon-boolean fallback — cost if wrong: hand-written geometry may misbehave at tangencies in the per-frame raised-paw union (Task 6 must test raised paws across their range).
- Task 3: Ruling: zPosition — parity (`ca_animations: false`, i.e. render(in:)) draws arms in sublayer order; on screen (`ca_animations: true`) the renderer sorts the arms by zPosition as on-screen CA does — keeps parity exact and the live look unchanged — cost if wrong: the two modes differ in arm overlap order on frames where paws cross.
- Task 3: Ruling: parity text exclusion drops pixels whose square overlaps the 1-px-grown text rect (not only pixels fully inside) — a partly-covered pixel is text-affected; this is the metric's intent, not a loosening — cost if wrong: ≤1 extra pixel per side of each text rect goes unchecked.
- Task 4: Ruling: one switch for "on-screen Core Animation" vs "render(in:)": `RenderOptions { on_screen: bool, text: bool }` replaces the plan's `ca_animations`. on_screen=false (parity, catsnap): shadows emitted with `path: None` (content alpha), arms in sublayer order, no CA animations. on_screen=true (the app after phase 3): shadowPath shadows (ground shadows, keycap glows as today on screen), arms sorted by zPosition, pop-ups/Zzz/release fades — keeps parity exact and keeps the live look (users see ground shadows today) — cost if wrong: on-screen-only paths are verified by eye (Task 11 review sheets, phase 3 hands-on), not by parity.
- Task 5: Ruling: catav-snap's stride uses f64::mul_add under a scoped clippy allow — Swift's floating-point stride computes start.addingProduct(i, step) (FMA), confirmed by a Swift probe and pinned by a bit-pattern test; the clippy ban protects ported engine arithmetic, not this — cost if wrong: none (test pins Swift's bits).
- Task 5: Ruling: catsnap's main.swift is split into snap.rs + main.rs + lib.rs (tests need the library) — a justified deviation from porting rule 1 — cost: none.
- Task 7: Ruling: Task 7's gate excludes the 24 frames that show nightLight (Task 8's art by plan) — Task 8's full-run gate covers them — cost: none.
- Task 7: Ruling: accept the thin-stroke rasterizer change beyond the props — measured against a new CG reference, required for sparkler/confetti parity, and it brought prop-free frames closer — cost if wrong: per-frame cost of finer coverage on every thin stroke (Task 10 measures it).
- Task 8: Ruling: accept the 8 paper-clip-at-rest frames @140 as a known deviation — the zoomed Swift|Rust crop is visually identical, one 2×2 block 1 level over the limit at a sub-pixel corner the implementer measured and cut from 38.5 to 33 without loosening anything — cost if wrong: an invisible single-pixel difference on a paper clip at Small.
- Task 9: Ruling: the brief's `opts.ca_animations` reads `opts.on_screen` (Task 4 ruling) — cost: none.
- Task 9: Ruling: TextRun's Debug redacts its string (manual impl), and PopupTrack drops a bubble's text when the bubble ends — pop-up text now reaches the display list, and the privacy constraint says typed text is never logged — cost if wrong: Debug of key labels shows <redacted> too (harmless).
- Task 10: Ruling: scope is the brief's targets, not just the cache — measured cost is ~30 ms/frame at 240 (~85× the idle target), which a static-subtree cache alone cannot close; Task 10 profiles first, then removes the measured hot spots (per-stroke/per-piece/per-mask allocations, canvas-sized buffers for small paths and masked gradients, per-frame deep clones of static trees, repeated glyph outlining), then adds the cache — cost if wrong: a larger Task 10 diff.
- Task 10: Ruling: safety net — every optimization except the cache keeps rasterized output byte-identical to BASE (renders snapshotted at BASE, compared file by file); the cache may change rounding only: parity pass counts unchanged (1053/1061 @140 with exactly the 8 accepted paper-clip frames; 1061/1061 @240) and worst-block shifts reported — cost if wrong: none (stricter than the gate).
- Task 10: Ruling: the benchmark's headline numbers use the live app's config (RenderOptions { on_screen: true, text: true } with MacFonts), with parity mode as a secondary line — the energy gate is about the app, not catsnap — cost if wrong: none.
- Task 10: Ruling: no GPU or dirty-rect backend in Task 10; if targets are missed after the hot spots and cache, report the numbers and the next levers in render-cost.md (dirty rects, CA backend on the Mac per spec §4's fallback) — phase 3 decides — cost if wrong: phase 3 starts with a known gap.
- Task 10: Ruling: Task 10 reviewer minor 2 (no on-screen warm-vs-fresh cache check; parity covers only on_screen:false) moves into Task 11's gate as a test — phase 3 ships on_screen:true, and that path has no other automated comparison — cost if wrong: one small test.
- Task 10: Ruling: Task 10 reviewer minor 1 (display_list.rs is_static doc says "never changes", but keyCaps/bulbs change; the real contract — content compared, an unshadowed static may change its own opacity — lives only in cache.rs) goes into Task 11's doc pass — phase 3's CA backend reads is_static — cost if wrong: none.
- Task 11: Ruling: the brief's `ca_animations: true` review frames read `on_screen: true` (Task 4 ruling) — cost: none.
- Task 11: Ruling: a new 180/320 failure is fixed in the renderer (add the CG reference case first, per the Task 8 carry); if one remains after investigation, report DONE_WITH_CONCERNS with zoom crops — only the controller adds known deviations — cost if wrong: one more round.
- Final: Ruling: the fix wave takes Important 1 plus minors 1 (PORTING RendererBenchmark reason), 2 (PORTING 1e-4 note), 9 (render-cost.md typing row — 60 fps typing = 11.2 % — and the full memory figure), 12 (Cache is one per view, doc), 14 (fx() order doc), 15 (CatSession skips capturing pop-up text when show_popups is false) — doc/contract lines phase 3 builds on, and 15 is the binding privacy rule (no typed text held when pop-ups are off, the Windows/Linux default) at no visible cost — cost if wrong: a slightly larger fix wave.
- Pre-flight R1: Task 5 creates `renderer.rs` with Task 6's `Renderer` signatures returning an empty list; Task 6 fills it in — cost: none.
- Pre-flight R2: shared test helpers (`tests/support/mod.rs`) may carry `#![allow(dead_code)]` — cost: none.
