## Agent skills

### Issue tracker

Issues live in GitHub Issues on `SalimSalmi/language-learning-harness`, managed via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Checks

`pnpm check` runs everything (typecheck, Vitest, clippy, `cargo test`), and the pre-commit hook runs it too. `src/bindings.ts` is generated: `cargo test` rewrites it from the Rust commands and events, so commit it together with them.
