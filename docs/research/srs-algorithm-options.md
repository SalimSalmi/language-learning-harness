# SRS algorithm options (#5)

Question: FSRS (`fsrs` crate) vs SM-2 — maturity, Rust support, what each needs persisted (append-only review log). How do existing apps treat implicit review signals?

Researched 2026-12-16.

## Recommendation

Use **FSRS via the `fsrs` crate (7.x, default FSRS-7 parameters)**. Treat the append-only review log as the source of truth and the card's memory state / due date as a derived, rebuildable cache. In v1, only explicit flash-card grades (Again/Hard/Good/Easy = 1–4) feed the scheduler. Implicit signals (evaluator sees correct use, dictionary lookups) go into the log tagged with their source but are filtered out of scheduling. That is the same filter Anki applies to non-graded entries. Skip the optimizer in v1: default parameters are good, and the optimizer needs several hundred reviews.

## FSRS (`fsrs` crate)

- **Maturity**
  - Latest version 7.0.0, published 2026-11-10. It is BSD-3-Clause and has had about 545k downloads ([crates.io API](https://crates.io/api/v1/crates/fsrs)).
  - It is maintained by the Open Spaced Repetition org ([repo](https://github.com/open-spaced-repetition/fsrs-rs)).
  - Anki's own Rust core depends on it: `[workspace.dependencies.fsrs] version = "6.6.2"` in [ankitects/anki Cargo.toml](https://github.com/ankitects/anki/blob/main/Cargo.toml). Anki uses it in `rslib/src/scheduler/answering/mod.rs`.
- **Dependencies**
  - Pure Rust: `ndarray`, `rayon`, `rand`, `serde`, `snafu`, `wide`, `itertools`, `bytemuck`. `chrono` is only a dev-dependency ([Cargo.toml](https://github.com/open-spaced-repetition/fsrs-rs/blob/main/Cargo.toml)).
  - The README says it "has no Burn dependency" any more.
- **Accuracy**
  - Measured on the srs-benchmark (about 10k Anki users, about 727M reviews), excluding same-day reviews:

    | Model | Log loss | RMSE(bins) |
    |---|---|---|
    | FSRS-7 | 0.3401 | 0.0634 |
    | FSRS-6 | 0.3460 | 0.0653 |
    | FSRS-7 with default params (no optimisation) | 0.3620 | 0.0910 |
    | Duolingo HLR | 0.4694 | 0.1275 |

  - Source: [srs-benchmark README](https://github.com/open-spaced-repetition/srs-benchmark). SM-2 is not in the current results table.
  - Anki's manual says FSRS can "help you remember more material in the same amount of time" compared with legacy SM-2 ([Anki deck options](https://docs.ankiweb.net/deck-options.html)).
- **Model (FSRS-7)**
  - Memory state is long-term stability, short-term stability and difficulty (1–10).
  - It has 34 parameters, and it is "designed to work with fractional interval lengths", which means same-day reviews are modelled ([FSRS algorithm wiki](https://github.com/open-spaced-repetition/awesome-fsrs/wiki/The-Algorithm)).
  - `FSRS::default()` / `FSRS::new(&[])` gives FSRS-7. Passing 21 parameters gives FSRS-6 (`src/model.rs`).
- **API you'd use** (`src/inference.rs`, `src/dataset.rs`):
  - `FSRS::next_states(Option<MemoryState>, desired_retention, days_elapsed: u32) -> NextStates` returns `.again/.hard/.good/.easy`, each with a `memory` and an `interval`. `next_states_with_elapsed_days` takes `f32` days.
  - `FSRS::memory_state(FSRSItem { reviews: Vec<FSRSReview> }, None) -> MemoryState` replays a full history. This is the log-replay path.
  - `FSRSReview { rating: u32 /* 1-4 */, delta_t: f32 /* days, fractional ok; 0 for first review */ }`.
  - `MemoryState { stability, difficulty, stability_fast }` derives `Serialize` but not `Deserialize`, so store its three floats as plain columns.
  - `FSRS::current_retrievability(state, days_elapsed)` gives P(recall) now. This is useful for a "words known" stat.
  - `compute_parameters(...)` is the optional per-user optimizer. Anki's docs list "less than a few hundred" reviews as a reason FSRS may underperform.
  - `memory_state_from_sm2(ease, interval, retention)` can be used for migration. We don't need it.
- **What FSRS needs persisted**
  - Per review: card id, rating 1–4 and timestamp. `delta_t` is derived from consecutive timestamps.
  - Per Target language: desired retention (default 0.9). The 34 parameters are only needed if we ever optimise.
  - All of this fits an append-only log. Stability, difficulty and due date can be recomputed with `memory_state(...)`, so a cached copy on the card is a projection, not truth.

## SM-2

- **Algorithm** (Woźniak, 1987 implementation, published 1990; [SuperMemo SM-2](https://super-memory.org/english/ol/sm2.htm)):
  - Intervals: `I(1)=1, I(2)=6, I(n)=I(n-1)*EF`.
  - Ease factor update: `EF' = EF + (0.1 - (5-q)*(0.08 + (5-q)*0.02))`, with a floor of 1.3.
  - Grades run from 0 to 5. A grade below 3 restarts repetitions without changing EF.
  - The 0–5 scale doesn't map 1:1 to Again/Hard/Good/Easy. Anki uses its own modified SM-2.
- **Rust support**
  - No established crate. The best match on crates.io, `srs-sm2` 0.1.1, has about 280 downloads.
  - The algorithm is about 20 lines, so it would be hand-rolled.
- **What SM-2 needs persisted**
  - Per review: card id, grade and timestamp.
  - Derived state: EF, repetition count and interval. These can also be replayed from the log.
- **Verdict**
  - It works with an append-only log too, but Anki's manual positions FSRS as the better scheduler. SM-2 is no longer in the benchmark table, so there is no current head-to-head number.
  - Its main advantage, simplicity, matters less because a maintained crate exists for FSRS.

## Append-only log shape (both algorithms)

Anki's `RevlogEntry` ([rslib/src/revlog/mod.rs](https://github.com/ankitects/anki/blob/main/rslib/src/revlog/mod.rs)) is a working precedent. It has these fields:

- `id` (ms timestamp)
- `cid`
- `button_chosen` (0 = manual)
- `interval`, `last_interval`
- `ease_factor`
- `taken_millis`
- `review_kind` (Learning, Review, Relearning, Filtered, Manual, Rescheduled)

Anki recomputes FSRS memory state from this log. `reviews_for_fsrs` in [rslib/src/scheduler/fsrs/params.rs](https://github.com/ankitects/anki/blob/main/rslib/src/scheduler/fsrs/params.rs) handles this:

- It drops entries without a user rating and "cramming" entries: `has_rating_and_affects_scheduling()` returns `has_rating() && !is_cramming()`.
- It truncates at resets.
- It computes `delta_t` between the remaining entries.

Suggested minimal event for us:

- `id` (UUID, for future sync)
- `card_id`
- `reviewed_at` (UTC ms)
- `rating` (1–4, nullable)
- `source` (`flashcard` | `conversation` | `lookup` | …)

The scheduler filters to `source = flashcard`.

## Implicit review signals in existing apps

- **Anki**
  - Only explicit button presses count.
  - Manual reschedules, "set due date", resets and filtered-deck cramming are logged but excluded from FSRS (see `reviews_for_fsrs` above).
  - Nothing outside a review session updates a card.
- **Duolingo (HLR)**
  - There are no 4-point ratings. Every appearance of a lexeme in any lesson exercise counts as a practice event, with binary correct/incorrect.
  - The data fields are `history_seen`, `history_correct`, `session_seen`, `session_correct`, and `p_recall` = "proportion of exercises from this lesson/practice where the word/lexeme was correctly recalled".
  - Sources: [halflife-regression repo](https://github.com/duolingo/halflife-regression); Settles & Meeder, ACL 2016, [P16-1174](https://aclanthology.org/P16-1174/).
  - This is the closest precedent for "word used in conversation counts as a review", but it is a different model (HLR), not FSRS ratings.
- **LingQ**
  - Words have statuses 1–4 plus Known. Known words are "never due for SRS review".
  - Status is upgraded "as you review the word in Vocabulary Review or when reading Lessons", which is mostly a manual action by the learner.
  - Source: [LingQ help: statuses](https://lingq-support.groovehq.com/help/can-you-explain-a-lingqs-status).
- **Dictionary lookup of a known card treated as a lapse**: no primary source found where an app does this. It would be our own design choice.

## Implications for v1

1. Add `fsrs = "7"`. Call `next_states` on each grade. Cache `stability`, `difficulty`, `stability_fast` and `due` on the card as a projection that can be rebuilt from the log.
2. Log implicit events with a `source` and no rating, and exclude them from FSRS, as Anki does. If we later want them to count, the precedent is Duolingo-style binary outcomes. The likely mapping would be correct use → Good (3), lookup or wrong use → Again (1), applied only when the card is due. That needs its own decision and should not go in v1.
3. Desired retention is a per-language setting with a default of 0.9. Anki warns that above 0.97 "the workload can be overwhelming".
4. No optimizer in v1. It can be added after several hundred reviews per language without changing the schema, because the log already holds everything it needs.
