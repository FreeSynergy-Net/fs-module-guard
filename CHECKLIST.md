# Open work – fs-module-guard

These are the open items for this repo.

- [x] First slice: the legacy guard moved here with all 284 tests unchanged, on the old pins (2026-12-14)
- [ ] Adapt the guard to the released contracts (fs-kernel-guard, one risk vocabulary, the decision in the door) and the new pins
- [ ] Replace the interim git-rev dependency on the legacy `fs-messages-core` (fed08d4) by fs-module-message / the contracts fs-kernel-guard and fs-kernel-message-provider
- [ ] Split the files over 200 lines (warnings of the rules checker, none over 300)
- [ ] Service crate (fs-guard-service), catalog and texts
- [ ] Opus review of the guard package; full test and mutants before V1
- [ ] 21.12. Guard module core dependency repoint · Repoint the guard's core dependency (legacy messages revision) to fs-module-message's fs-message crate
- [ ] 21.12. Guard module Windows rename durability gate · Before the first tag, prove Windows rename durability with standard library tools (folder backup semantics plus sync, or MoveFileExW write-through) in the Windows job
- [ ] 21.12. SECURITY Guard permit profile and risk class releasable · The releasable method on RiskClass and the guard permit profile must only add; the stricter of legacy table and marks wins; one secret-name rule
- [ ] 21.12. Build the security module guard: copy the group AI rules (three test files with 556 lines: AI account only in AI groups, a questioning AI never agrees to a request, marks that change later) from the old crate into the conformance rules of the new module · proposed repo: fs-module-guard (not in the repo list)
