# The append-only review log is the source of truth

Every Card rating is appended to a review log (uuid, card_id, reviewed_at, rating 1–4, source) and is never updated. FSRS memory state and due dates are a cache rebuilt by replaying the log. Progress stats (Streak, Known words, review counts) are computed from the log each time, and no counter is stored. We pay some compute on replay so that sync stays possible later (logs merge, counters don't) and so that changing the FSRS version or parameters never loses history. See [SRS algorithm options](https://github.com/SalimSalmi/language-learning-harness/issues/5) and [Progress stats](https://github.com/SalimSalmi/language-learning-harness/issues/15).

## Consequences

Implicit signals go in the log but are **excluded from scheduling** in v1. These are dictionary clicks on known Words and Evaluator verdicts on comprehension and use. That deliberately departs from the original idea, which treated them as reviews. Anki counts only explicit ratings. The Evaluator logs generously, and no primary source supports scoring a lookup as a lapse. Mapping signals to ratings later needs its own decision, and the history to replay will already be there.
