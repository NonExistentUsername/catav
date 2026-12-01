# Catav: cat behavior as a state tree with strategies (design)

*Status: approved by the user · 2026-12-01*
*Extends [2026-12-01-typing-cat-design.md](2026-12-01-typing-cat-design.md). Items marked **[call]** are Claude's decisions. The rest the user chose.*

## 1. What and why

The user asked for the cat's behavior to be "a flexible tree of states with defined transitions", using the strategy pattern, so it's flexible and extensible. Of the two scopes offered, they chose the larger one: each state owns all of its behavior, not just the decision logic.

**Today:** the cat has eight moods: typing, idle, drowsy, asleep, petting, coveringEyes, breakNudge and dragged. What each mood means is spread over five places:
1. **`CatBrain.computeMood`:** one priority chain decides the mood. `tick()` special-cases what happens on entering or leaving a mood: wake reactions, releasing held keys on sleep, and when idle actions may start. `gaze(for:)` and `purring` switch on the mood.
2. **`CatAnimator`:** `basePose()` (pose and free paw positions), `moodChanged()` (clips started or cleared on entry), and procedural life tied to the mood (breathing, sighs, ear flicks, blinks, the purr whisker tremble, kneading, "z"s, spring speeds, tail sway, ears perking when ⌥ is held).
3. **`CatView.adjustFrameRate`:** frame rate per mood.
4. **`CatMood.statusText`** (app): the menu's status line.

Adding or changing a behavior today means editing all of them.

**Success:** a new behavior means:
- one new state definition, containing its rules and strategies;
- one new transition entry;
- a place in the tree;
- no `switch` on mood anywhere else.

The cat behaves **exactly** as before.

## 2. Goals, non-goals, anti-goals

**Goals**
1. **A tree of states.** Leaves are today's eight moods; branch nodes group them, and children inherit their parents' strategies.
2. **Defined transitions.** An ordered transition table where each entry says from which states, to which state, and under what condition. It replaces `computeMood` and the scattered enter/exit special cases.
3. **Strategies.** Each concern is a small protocol with concrete strategies. Every state is composed from them, and a state that doesn't set one inherits its parent's. The concerns are:
   - pose;
   - life profile (breathing, blinks, sleep details);
   - gaze;
   - idle-action policy;
   - entry and exit effects (brain and animation);
   - frame rate;
   - status text.
4. **Identical behavior.** Same `BrainOutput` and same `Pose` for the same inputs, including every random sequence (seeded).

**Non-goals**
- No new moods, behaviors or tuning.
- No user-visible change.
- No changes to input handling, paw planning, typing metrics, stroke detection, the idle scheduler's weights, clips or the renderer.
- No data-driven or JSON-configured states. Plain Swift types are easier to read, and the compiler checks them.

**Anti-goals**
- **Harder to follow than today.** It must be easy to see "what does the cat do when asleep". All of a state's behavior is in one definition file, and the transition table reads top to bottom.
- **Any behavior drift,** however small.
- **Any per-frame cost increase.** Strategies are value types or static instances, with no allocation per tick. The energy budget is unchanged (about 0.7% CPU asleep and 4.5% typing).

## 3. Constraints
- Swift 6 strict concurrency: every strategy and tree type is `Sendable`. The brain stays a plain class and the animator a value type; their public APIs stay as they are, except for the `CatMood` change in §5.1 and an optional `tree:` parameter (default `.standard`) on `CatBrain`, `CatAnimator` and `CatView`. **[call]**
- **Baseline:** the earlier dead-code cleanup is committed on its own first, and the "before" fixtures are recorded on that commit.
- Behavior must be preserved bit for bit. That includes order-dependent side effects in today's chain:
  - the break-reminder timers only update when the chain reaches them;
  - the nap request is cleared only when the cat isn't being dragged;
  - forcing an action while asleep wakes the cat to idle, except for `wave`.
- Deterministic tests with seeded random number generators, as today.

## 4. Approaches considered
| Approach | Trade-off | Outcome |
|---|---|---|
| 1. State tree for decision logic only (brain) | Small, but a new state still touches six places | Offered; **not chosen** by the user |
| 2. State tree where each state owns its whole behavior via strategies (brain, animator, view, menu) | Bigger, and touches four layers; gives one-place extensibility | **Chosen by the user** |
| 3. Data-driven tables or JSON states | Most configurable, but harder to read and type-check, and overkill for eight states | Not chosen **[call]** |

**Within 2, how transitions are defined [call]:** one **ordered transition table**, where each entry has `from` (a set of tree nodes, or "any"), `to` and a guard.
- **Why:** today's semantics are a global priority order, and the table reproduces it exactly while reading top to bottom.
- **Rejected:** per-state outgoing transitions (the textbook UML style) would duplicate most rules in every state.

## 5. Design

### 5.1 Identity
`CatMood` changes from an `enum` to a small `struct CatMood: Hashable, Sendable, CustomStringConvertible`, a string ID. Today's cases become static constants (`.typing`, `.asleep`, …), so code like `mood == .asleep` keeps working. A new state adds its constant in its own file. Branch nodes have IDs too (`.awake`, `.attending`, `.resting`). **[call]**

### 5.2 The tree
```
cat (root)
├─ held          → leaf .dragged
├─ asleep        → leaf .asleep            (includes Nap Now)
└─ awake
   ├─ attending  → leaves .coveringEyes, .petting, .breakNudge
   ├─ typing     → leaf .typing
   └─ resting    → leaves .idle, .drowsy
```
- **What the tree gives:**
  - **Inheritance:** each strategy is resolved from the leaf up to the root.
  - **Membership queries:** `isIn(.awake)`.
  - **Grouping for reading:** related states sit together.
- **Leaves are what the brain outputs** (`BrainOutput.mood`), exactly as today.
- **Inherited examples:**
  - `resting` owns "start idle actions on schedule";
  - `awake` owns "ears perk when ⌥ is held";
  - the root owns the defaults (neutral pose, normal breathing, blinks on, 30 fps).

### 5.3 Transitions
- **One ordered table,** evaluated each tick from the top. The first entry whose `from` includes the current state and whose guard holds wins. It mirrors today's chain exactly:
  1. any → `.dragged` when dragged
  2. `.asleep` → `.asleep` when the sleep condition holds (stay asleep)
  3. any → `.coveringEyes` when Secure Input is on and the keyboard was used in the last 3 s
  4. any → `.petting` while a stroke lingers
  5. any → `.breakNudge` when the break reminder is due (a stateful guard; see §3)
  6. any → `.typing` when a key came in the last 1.5 s
  7. any → `.asleep` when the sleep condition holds
  8. any → `.drowsy` when idle ≥ drowsy delay
  9. any → `.idle`
- **Guards** are small strategy types implementing `TransitionGuard`, with `mutating holds(in: inout BrainFacts, at:)`. They read and, where today's code does, update the **facts**: the brain's state, such as last key, last input, nap request, break timers, Secure Input, drag and petting window.
- **The nap-clearing side effect and the break timers** live in dedicated fact components, updated exactly where today's code updates them.
- **Forced actions** (onboarding wave, debug) stay a brain command. The asleep state's exit rule implements "a forced non-wave action wakes the cat to idle". **[call]**

### 5.4 Strategies per state (protocols, with concrete types)
| Concern | Protocol | Brain or animator | Today's code it replaces |
|---|---|---|---|
| Enter and exit effects | `StateLifecycle` (`didEnter`, `willExit`, `whileActive`) | Brain | Wake reactions, releasing holds on sleep, cancelling the current action |
| Idle actions | `IdleActionPolicy`: `spontaneous(sleepy:)`, `suppressed(pushBack:)`, `paused` | Brain | Idle/drowsy scheduling and the "push next action out by 4 s" rule |
| Gaze | `GazePolicy`: `keyboard`, `pointer`, `user`, `none` | Brain | `gaze(for:)` |
| Flags | `purrs`, `showsFocus` | Brain | `purring`, and `inZone && typing` |
| Pose | `PoseStrategy` (`basePose(layout:now:inZone:) -> (Pose, [Paw: CGPoint])`) | Animator | `basePose()` |
| Life profile | `LifeProfile` (struct): breathing multiplier and period, blinks allowed, sleep sighs and ear flicks, spring half-lives, tail sway, whisker tremble, knead after N s, "z"s after N s, grab anticipation allowed | Animator | Mood checks inside `step()` |
| Animation on enter and exit | `AnimationLifecycle`: clips to start or clear | Animator | `moodChanged()` |
| Frame rate | `FrameRateClass`: `sleeping`, `calm`, `active` | View | `adjustFrameRate` |
| Status text | `statusText: String` | Menu | `CatMood.statusText` |

- **Where definitions live:** each leaf has one definition file in `CatKit/Behavior/States/`, so all of a state's behavior is in one place. Branch definitions hold the shared defaults.
- **One registry:** `CatBehaviorTree.standard` holds the nodes and the transition table. The brain runs the transitions; the animator, view and menu look up the current leaf's resolved strategies. The brain, animator and view accept an injected tree (default `.standard`), which is how the "add a state" test plugs in a test-only state. **[call]**

### 5.5 Behavior-preservation safety net
1. **Lock in today's behavior first.** Before refactoring, add characterization tests ("golden master") that drive the current `CatBrain` and `CatAnimator` through scripted scenarios with fixed seeds:
   - typing bursts and the in-the-zone state;
   - delete sprees and Return;
   - drowsy → asleep → woken by a key, and woken by the pointer;
   - Nap Now with mouse movement;
   - petting;
   - Secure Input;
   - the break reminder from start to end;
   - dragging and landing;
   - the forced wave and a forced action while asleep;
   - bedtime;
   - reactions off;
   - typing along paused;
   - `anticipatingGrab`;
   - Reduce Motion.

   Every tick's `BrainOutput` and `Pose` is recorded to fixture files.
2. **Compare after the refactor.** The refactored code must reproduce the fixtures, with poses compared to within 1e-9.
3. **Existing tests:** all 131 stay green.
4. **New tests:**
   - transition-table order;
   - strategy inheritance resolution;
   - `isIn`;
   - each strategy in isolation;
   - an "add a state" test that registers a test-only leaf with its own transition and checks it's selected and its strategies used, with no other code changed. This is the extensibility proof.

## 6. Left to the builder
- Exact type and file names beyond those above; whether strategies are enums or protocol-plus-struct (as long as adding one needs no `switch` edits elsewhere).
- Fixture format (JSON in the test bundle) and the scenario list's exact timing.
- How the animator caches the resolved strategies for the current leaf (look them up on state change, not per frame).

## 7. Calls Claude made (for the user to check)
- **The ordered transition table:** it mirrors today's priority order, chosen over per-state outgoing transitions (§4).
- **`CatMood` as a string ID** with static constants (§5.1). This lets a new state live in its own file, at the cost of the compiler's exhaustive-`switch` check. That check matters less once the `switch` statements are gone.
- **One registry** shared by the brain, animator, view and menu, and injectable for tests (§5.4).
- **Golden-master fixtures** recorded from today's code before any refactoring (§5.5).
- **Forced non-wave action while asleep** wakes the cat via the asleep state's exit rule (§5.3).
