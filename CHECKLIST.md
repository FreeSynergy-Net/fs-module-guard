# Open work – fs-module-guard

These are the open items for this repo.

- [x] First slice: the legacy guard moved here with all 284 tests unchanged, on the old pins (2026-12-14)
- [ ] Adapt the guard to the released contracts (fs-kernel-guard, one risk vocabulary, the decision in the door) and the new pins
- [ ] TAG GATE: the stop marker must survive a power cut on Windows too. Today the folder step after the rename (making the rename itself reach the disk) exists only on Unix, because a folder cannot be opened as a file there. Do it with the standard library only (open the folder with FILE_FLAG_BACKUP_SEMANTICS and call sync_all on it, or rename with MoveFileExW and write-through), and prove it in the Windows CI job before the guard's FIRST tag
- [ ] Replace the interim git-rev dependency on the legacy `fs-messages-core` (fed08d4) by fs-module-message / the contracts fs-kernel-guard and fs-kernel-message-provider
- [ ] Split the files over 200 lines (warnings of the rules checker, none over 300)
- [ ] Service crate (fs-guard-service), catalog and texts
- [ ] Opus review of the guard package; full test and mutants before V1
