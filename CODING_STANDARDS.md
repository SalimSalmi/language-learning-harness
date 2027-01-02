# Coding standards

Judgement calls for the reviewer. `pnpm check` enforces the mechanical rules.

## Commands

- **A command reads what the DB already knows from the DB.** An Item's or Proposal's language, a Conversation's Level, an Item's kind: look them up in Rust, rather than taking them as arguments from the frontend. An argument that can disagree with the DB is a latent bug: `accept_proposal` once loaded the wrong language's dictionary this way.

## Data

- **Writes to `review_log` go through `cards.rs`:** `rate` for reviews, `log_signal` for signals. The log is the source of truth (ADR 0002), so one module owns its shape.
- **"In the deck" means the Deck as `GLOSSARY.md` defines it:** Items that aren't deleted. Every lookup that asks "is this in the deck?" filters out deleted Items. `cards::find_item` matches deleted ones too, on purpose, for restoring.
