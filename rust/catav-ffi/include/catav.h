/*
 * catav.h: the C ABI of catav-ffi, Catav's Rust core as the Mac app calls it.
 *
 * Hand-written; rust/catav-ffi/tests/header.rs keeps it in step with the Rust exports (every
 * function and struct, both ways). The contract is the phase 3a plan's "Bridge contracts".
 *
 * - Threads: a handle is used from the main thread only.
 * - Ownership: a returned `char *` is the caller's, freed with `catav_string_free`. Returned
 *   bytes stay valid until the next call on the same handle.
 * - Bad input never crashes: a NULL handle is a no-op (or returns false, NULL or a zeroed
 *   value); malformed JSON, unknown names and non-finite numbers return false or NULL and
 *   change nothing.
 * - Data: cold-path values cross as UTF-8 JSON, hot-path ones (keys, pointer, step, ops) as C
 *   values. No callbacks: the purr is `CatavFrameInfo.purring`.
 * - Privacy: typed characters are copied only inside `catav_handle_key`, and never logged.
 */

#ifndef CATAV_H
#define CATAV_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* MARK: - Types */

/* A live cat: its session, renderer and layer diff. */
typedef struct CatavCat CatavCat;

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

void catav_cat_free(CatavCat *cat);

/*
 * One displayed frame: the clock moves to `now`, the pointer is sent (`pointer` 0: not
 * tracked, 1: away, 2: at x, y in canvas units; another value or a non-finite x or y sends
 * none), the cat steps once and is drawn. A non-finite `now` steps nothing and returns the last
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
 * are positive and finite and it is at most 10 000 steps.
 */
void catav_advance(CatavCat *cat, double seconds, double fps);

/* The US key code demo typing presses for a character, or -1. */
int32_t catav_demo_key_code(uint32_t scalar);

void catav_string_free(char *s);

#endif /* CATAV_H */
