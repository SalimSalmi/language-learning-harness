# The Evaluator only proposes, while the Tutor adds directly

The Evaluator reads along with a Conversation without being asked. Its write tools create only Proposals and log-only signals, and an Item exists only once the Learner accepts a Proposal. The Tutor answers questions the Learner asked, so its additions apply immediately, with Undo. This asymmetry is deliberate. Unprompted judgements of the Learner's messages can be wrong, so they need consent, and they mustn't quietly fill the deck. A request the Learner made doesn't need that.

## Consequences

Agents pass surface text, never IDs. Rust lemmatises it, resolves it to Words, deduplicates it against the deck and pending Proposals, and bounces malformed calls back to the agent in the same run. No agent can edit or delete Items. See [Agent design](https://github.com/SalimSalmi/language-learning-harness/issues/10) and [Evaluator behaviour](https://github.com/SalimSalmi/language-learning-harness/issues/11).
