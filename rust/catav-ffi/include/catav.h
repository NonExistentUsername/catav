/*
 * catav.h: the C ABI of catav-ffi, Catav's Rust core as the Mac app calls it.
 *
 * Hand-written; rust/catav-ffi/tests/header.rs keeps it in step with the Rust exports (every
 * function and struct, both ways). The contract is the phase 3a plan's "Bridge contracts".
 *
 * - Threads: a cat is used from the main thread only; a stats book from one thread at a time.
 * - Ownership: a returned `char *` is the caller's, freed with `catav_string_free`. Returned
 *   bytes stay valid until the next call on the same handle.
 * - Bad input never crashes: a NULL handle is a no-op (or returns false, NULL or a zeroed
 *   value); malformed JSON, unknown names and non-finite or out-of-range numbers (a time beyond
 *   +-1e9 s, a width beyond 1e6 points) return false or NULL and change nothing.
 * - Data: cold-path values cross as UTF-8 JSON, hot-path ones (keys, pointer, step, ops) as C
 *   values. No callbacks: the purr is `CatavFrameInfo.purring`.
 * - Privacy: typed characters are copied only inside `catav_handle_key` and
 *   `catav_stats_record_key`, and never logged.
 */

#ifndef CATAV_H
#define CATAV_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* MARK: - Types */

/* A live cat or a Settings preview: its session, renderer and layer diff. */
typedef struct CatavCat CatavCat;

/* The person's typing statistics (a StatsBook) and typing speed (TypingMetrics). */
typedef struct CatavStats CatavStats;

/* Bytes owned by a handle, valid until the next call on it. `len` 0: none (`ptr` is NULL). */
typedef struct {
    const uint8_t *ptr;
    size_t len;
} CatavBytes;

/*
 * A keyboard event, without its characters.
 * - kind: 0 down, 1 up, 2 flagsChanged (`flags_down`: the modifier went down).
 * - modifiers: shift 1, control 2, option 4, command 8, function 16, caps lock 32.
 */
typedef struct {
    uint8_t kind;
    bool flags_down;
    uint16_t code;
    bool is_repeat;
    uint8_t modifiers;
} CatavKeyEvent;

/*
 * After a step: the current mode's frame rate (for the display link), whether the cat purrs,
 * and the session's time.
 */
typedef struct {
    float fps_min;
    float fps_max;
    float fps_preferred;
    bool purring;
    double now;
} CatavFrameInfo;

/* MARK: - Lifetime and clock */

/*
 * A live cat at time 0 with the given random seed, or NULL on bad setup. The setup is
 * {"layout":"ansi"|"iso"|"jis","theme":Theme,"config":Config,"widthPt":number}.
 */
CatavCat *catav_cat_new(const char *setup_json, uint64_t seed);

/* Frees a cat or a preview. */
void catav_cat_free(CatavCat *cat);

/*
 * One displayed frame: the clock moves to `now`, the pointer is sent (`pointer` 0: not
 * tracked, 1: away, 2: at x, y in canvas units; another value, a non-finite x or y or one beyond
 * +-1e6 sends none: the step still happens), the cat steps once and is drawn. A non-finite `now`, or one beyond +-1e9 seconds, steps nothing and returns the last
 * info. Call catav_layer_ops next.
 */
CatavFrameInfo catav_step(CatavCat *cat, double now, uint8_t pointer, double x, double y);

/* MARK: - The layer tree */

/* The ops that bring the layer tree to the last step's drawing; `len` 0 when nothing changed. */
CatavBytes catav_layer_ops(CatavCat *cat);

/* Forgets the layer tree: the next ops create every layer again, for an emptied executor. */
void catav_layer_resync(CatavCat *cat);

/* MARK: - Input */

/*
 * A key, stamped at `now`. `characters` (UTF-8, may be NULL) is what it typed, for the key
 * pop-up; text that isn't UTF-8 counts as none.
 */
void catav_handle_key(CatavCat *cat, CatavKeyEvent event, const char *characters, double now);

/*
 * A stimulus, {"type":"<name>", ...fields in camelCase}, stamped at `now`: activityReport,
 * localTime, secureInputChanged, modifiersReported, macSlept, napRequested, dragBegan,
 * dragEnded, headphonesChanged, keyboardBacklightChanged, videoPlayingChanged, batteryChanged,
 * audioActivityChanged, activityRequested (by the activity's name).
 */
bool catav_receive(CatavCat *cat, const char *stimulus_json, double now);

/* MARK: - Configuration */

/*
 * {"settings":Settings,"mirroringPaused":bool,"sleepDelay":number}; sleepDelay may be left out.
 * Settings is {"<module id>":bool, "<module>.<option>":bool|number, ...}: switchable modules
 * and declared options only, each of its type, numbers within ±1e9.
 */
bool catav_set_config(CatavCat *cat, const char *config_json);

/* {"fur","eyes","accessory","keyboard","increaseContrast"}, as CatTheme's Codable form. */
bool catav_set_theme(CatavCat *cat, const char *theme_json);

/* The key labels for the person's input source: {"<key code>":"label", ...}. */
bool catav_set_labels(CatavCat *cat, const char *labels_json);

/* 0 ANSI, 1 ISO, 2 JIS (another value is ignored): the brain's and the renderer's keyboard both. */
void catav_set_physical_layout(CatavCat *cat, uint8_t layout);

/* The view's width in points (key labels fade out on small cats); positive and finite. */
void catav_set_width(CatavCat *cat, double pt);

/* MARK: - Switches */

/* Pausing also drops the pop-ups: call catav_layer_ops right after to flush their layers. */
void catav_set_paused(CatavCat *cat, bool on);

void catav_set_show_popups(CatavCat *cat, bool on);

void catav_set_reduce_motion(CatavCat *cat, bool on);

void catav_set_bedtime(CatavCat *cat, bool on);

void catav_set_grabbable(CatavCat *cat, bool on);

/* MARK: - Read-outs and helpers */

/* The current mode's name (free it with catav_string_free). */
char *catav_cat_mode(const CatavCat *cat);

/*
 * `seconds` of the cat's time in steps of 1 / fps, each drawn (portraits). Ignored unless both
 * are positive and finite, `seconds` is at most 1e9 and it is at most 10 000 steps.
 */
void catav_advance(CatavCat *cat, double seconds, double fps);

/* The US key code demo typing presses for a character, or -1. */
int32_t catav_demo_key_code(uint32_t scalar);

void catav_string_free(char *s);

/*
 * MARK: - Previews
 *
 * A feature's Settings scene on a cat of its own, behind a CatavCat that takes every call above:
 * - catav_step moves the scene on by clamp(now - last, 0, 0.1), `last` being the `now` of the
 *   previous step (0 before the first), so the scene keeps its own clock; the pointer isn't sent;
 * - its cat senses only the scene's steps: catav_handle_key, catav_set_bedtime and
 *   catav_set_grabbable are ignored, catav_receive returns false;
 * - catav_set_config returns false: its config is the sandbox's, set through the options.
 * The preview calls on a live cat change nothing (and return false).
 */

/*
 * A preview of the scene `preview_id` of the feature `module_id` (the catalog's ids), seeded as
 * every preview is, at scene time 0; NULL for an unknown module or preview or a refused setup.
 * The setup is catav_cat_new's; its config's settings are the person's options (the sandbox
 * turns every other feature off and puts the scene's setup on top). Free it with catav_cat_free.
 */
CatavCat *catav_preview_new(const char *module_id, const char *preview_id, const char *setup_json);

/* Runs the scene's skip, its first seconds at once, unshown. Call once, before showing it. */
void catav_preview_start(CatavCat *cat);

/* The person's options (Settings) changed: the scene's cat takes them, the scene carries on. */
bool catav_preview_set_options(CatavCat *cat, const char *settings_json);

/* Whether the scene has shown everything it shows. */
bool catav_preview_is_done(const CatavCat *cat);

/*
 * MARK: - Catalog and theme (no cat needed)
 *
 * Each returns JSON the caller frees with catav_string_free, or NULL on bad input.
 */

/*
 * The standard catalog for Settings and the menu:
 * {"modules":[Module...],"statusText":{"<mode>":"..."},"sleepDelay":number}.
 * - modules: the switchable features in Settings' order, each {"id","title","summary",
 *   "switchable","enabledByDefault","settings":[Spec...],"previews":[{"id","title","when"}...]};
 * - Spec: {"storageKey","title","footnote"?,"kind","default","shownWhen"?,
 *   "shownWhenEquals"?:[name,value]}, kind {"toggle":{}} | {"choice":[[title,value]...]} |
 *   {"slider":[min,max]} | {"timeOfDay":{}} | {"location":{"latitude":key,"longitude":key}};
 * - statusText: every mode's status line (an unknown mode shows the root's, "cat");
 * - sleepDelay: Sleep's "Fall asleep after" default, in seconds.
 */
char *catav_catalog_json(void);

/* Every fur, eyes, accessory and keyboard option: {"fur":[{"raw","name"}...],"eyes",...}. */
char *catav_theme_options_json(void);

/* A Theme's swatch colors: {"fur","patchA","patchB","iris","kbBody"}, each {"r","g","b","a"}. */
char *catav_theme_palette_json(const char *theme_json);

/* MARK: - Settings (no cat needed) */

/*
 * The person's settings from a snapshot of their preferences (every catav.* UserDefaults key
 * holding a Bool or number), the pre-phase-8 keys migrated first:
 * {"settings":Settings,"writes":{key:value},"removes":[key]}. Apply the writes and removes to
 * the preferences. A number beyond ±1e9 counts as not stored.
 */
char *catav_settings_load(const char *snapshot_json);

/* What saving Settings writes to the preferences: {"writes":{key:value}}. */
char *catav_settings_save(const char *settings_json);

/* Whether it's bedtime at `minute` of the day; false on bad Settings. */
bool catav_is_bedtime(const char *settings_json, int32_t minute);

/* MARK: - Keyboard (no cat needed) */

/*
 * The keys of a layout (0 ANSI, 1 ISO, 2 JIS; another value gives NULL) and the US fallback labels:
 * {"keys":[{"code","role","symbol"}...],"usLabels":{"<code>":"label"}}. role is "character", "space",
 * "special" or "modifier:<kind>:<side>" (kind shift, control, option, command, function, capsLock;
 * side left, right); symbol is the key's fixed glyph or null.
 */
char *catav_keyboard_json(uint8_t layout);

/* MARK: - Sensors (no cat needed) */

/* Which senses Settings wants read: {"backlight","video","battery","music"} (on screen is yours). */
char *catav_senses_wanted(const char *settings_json);

/*
 * Whether a backlight reading is worth sending. old_state: 0 nothing sent yet, 1 sent no
 * reading, 2 sent `old`; `new_present`: `new` is a reading. False for another state or a reading
 * that isn't finite.
 */
bool catav_backlight_should_report(uint8_t old_state, double old, bool new_present, double new);

/*
 * Which kinds of apps play sound, from [{"bundleID","output","input"}...], leaving out `own`:
 * {"musicApp","browser","microphone"}.
 */
char *catav_audio_classify(const char *processes_json, const char *own);

/*
 * MARK: - Placement (no cat needed)
 *
 * Geometry in CoreGraphics' Codable forms: a rect [[x,y],[width,height]], a size
 * [width,height], an anchor {"displayID","corner","offset":[dx,dy]} (as stored in
 * catav.anchor), the displays' visible frames {"<display id>":rect}; numbers within ±1e9.
 */

/*
 * A placement question, {"op":..., ...the function's arguments}, answered {"result":...}:
 * - "anchor": frame, visible, displayID -> anchor;
 * - "frame": anchor, size, visibleFrames, mainID -> rect;
 * - "clamp": rect, bounds -> rect;
 * - "targetFrame": anchor?, size, visibleFrames, mainID?, preferredID? -> rect, or null when no
 *   display is attached;
 * - "defaultFrame": size, mainVisible -> rect;
 * - "isFullScreen": appWindowBounds [rect...], screenFrame -> bool.
 * NULL on bad input. Free the reply with catav_string_free.
 */
char *catav_placement(const char *request_json);

/*
 * MARK: - Stats
 *
 * Days are local Gregorian dates, year 1...9999; another is ignored (or NULL). Times are seconds
 * on one clock of the caller's.
 */

/*
 * A book from a stats file ({"days":[Day...],"version":n}, as CatKit's StatsStore or
 * catav_stats_to_json wrote it), or an empty one for NULL. NULL on bad JSON or a number in it
 * beyond ±1e9. Day is {"day":"yyyy-mm-dd","keys","activeSeconds","wpmSum","wpmCount","peakWPM"}.
 * Version 2 (what catav_stats_to_json writes): the days are Gregorian dates. Version 1 (CatKit's
 * 1.0.0): they are in the person's calendar; re-key them to Gregorian first if it isn't.
 */
CatavStats *catav_stats_new(const char *json);

void catav_stats_free(CatavStats *stats);

/*
 * A key at `at` on a day: a press that isn't an auto-repeat counts toward the day's keys and
 * active time and, if it types a character, toward the typing speed; other events are ignored.
 * `characters` (NULL or not UTF-8: none) are read in this call only, never kept.
 */
void catav_stats_record_key(CatavStats *stats, CatavKeyEvent event, const char *characters,
                            int32_t year, int32_t month, int32_t day, double at);

/* A typing-speed sample for a day; ignored unless positive and at most 1e9. */
void catav_stats_record_wpm(CatavStats *stats, double wpm, int32_t year, int32_t month, int32_t day);

/* Words per minute over the last minute of active typing at `now`; NaN when there's none yet. */
double catav_stats_wpm(const CatavStats *stats, double now);

/*
 * What the menu shows on a day: {"today":Day,"week":[Day x 7],"streak":n,"recap":Recap|null},
 * the week ending on the day, Recap {"keys","previousWeekKeys","bestDay","averageWPM"} on
 * Mondays after a week with keys. Free it with catav_string_free.
 */
char *catav_stats_report(const CatavStats *stats, int32_t year, int32_t month, int32_t day);

/* The book as a stats file, version 2 (CatKit's store loads it too). Free it with catav_string_free. */
char *catav_stats_to_json(const CatavStats *stats);

/* Empties the book; the typing speed's last minute stays. */
void catav_stats_reset(CatavStats *stats);

#endif /* CATAV_H */
