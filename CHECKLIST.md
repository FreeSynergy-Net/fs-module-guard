# Open work – fs-module-guard

These are the open items for this repo.

- [x] First slice: the legacy guard moved here with all 284 tests unchanged, on the old pins (2026-12-14)
- [ ] Adapt the guard to the released contracts (fs-kernel-guard, one risk vocabulary, the decision in the door) and the new pins
- [x] 22.12. Replace the interim git-rev dependency on the legacy `fs-messages-core`: the guard sits on the registry contract fs-module-message-contract 0.2; tests run on a guard-local in-memory world (tests/common/world.rs, passes the contract kit)
- [ ] Split the files over 200 lines (warnings of the rules checker, none over 300)
- [ ] Service crate (fs-guard-service), catalog and texts
- [ ] Opus review of the guard package; full test and mutants before V1
- [ ] 21.12. Guard module core dependency repoint · Repoint the guard's core dependency (legacy messages revision) to fs-module-message's fs-message crate
- [ ] 21.12. Guard module Windows rename durability gate · Before the first tag, prove Windows rename durability with standard library tools (folder backup semantics plus sync, or MoveFileExW write-through) in the Windows job
- [ ] 21.12. SECURITY Guard permit profile and risk class releasable · The releasable method on RiskClass and the guard permit profile must only add; the stricter of legacy table and marks wins; one secret-name rule
- [ ] 21.12. Build the security module guard: copy the group AI rules (three test files with 556 lines: AI account only in AI groups, a questioning AI never agrees to a request, marks that change later) from the old crate into the conformance rules of the new module · proposed repo: fs-module-guard (not in the repo list)
- [ ] 22.12. Tests removed from the guard because they belong to the message module (move to its repo, fs-module-message): out_of_reach (every Messenger path at the state id), structure (legacy source scan), review_ways_in and the ingest/sync/provider ways in, port, the module-side wiring rules (the attach kit covers them), the capability report vs the table, the message-store undo of the engine's shown writes, an agent-chosen call id refused on report, the late-stop race between question and write (module asks `open_for_reports` again after its write), the question note reading as an AI (sender kind of the guard's note), and the event-filter rows (listener filtered to another conversation). The guard keeps the contract-side rows.
- [ ] 22.12. Decision refusal reason texts ("used before", "no such call", "marked as AI") are no longer visible through the door (only the class: stale, settled, not-asked, invalid); keep a guard-internal row per reason if the texts matter
- [ ] 22.12. Switch the guard's clock to fs_types Utc, then G1
