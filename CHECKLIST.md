# Checklist: fs-module-guard

Idea: the stateful module `guard`, the permanent home of the guard sheet.

- [ ] H1 (this head): the sheet (`commands.toml`, seven kinds, `records` only) and the rows crate `crates/fs-module-guard-rows` (2 live rows: registers with seven kinds; no kind offers trash or versions; 5 ignored rows name what H3/H4 must make green: only a person writes the guard kinds, a missing mode reads as stopped, append-only plus purge by the forgetting periods, the guard reads no message body, an unreachable guard refuses the AI call with a stable code).
- [ ] `requires messages` waits for the messages module of the rename wave; the `absent` policy for the append-only kinds waits for fs-core-object the host's `absent` policy head.
- [ ] H3: the state words (invite, release, revoke, stop, reopen, decide, enrol) with the device proof (a small format package for the byte layouts); the multi-kind one-unit write is confirmed with the object host first.
- [ ] H4: the call words and the messages AiGate wiring; needs the unfreeze window of fs-module-message (data head naming the exact shas, rows from two advisors).
- [ ] The rows crate lives in this workspace only because the sheet has no other test home yet; it is test-only and never published.

Prepared with the help of an AI assistant (Claude).
- [ ] H3 MUST: with only `records` and no write rule, the generic create and update reach all seven kinds, so a release, an invitation, the mode or a device key could be written without the device proof. H3 closes every generic write: writes only through the human-only device-proof natives, the append-only kinds create-only through them; rows refuse records create and update on every kind for a person, a bot and an AI seat. No tag, release or package before this is met.
- [ ] Until H3: no host loads this sheet outside the rows crate; the repo stays off every release set and catalog.
- [ ] The guard-mode record is named by its `marker` text (the host names a record by a text field; the mode itself is a choice). An unknown value of the mode reads as stopped (the native decides).
- [ ] The stand-in `Actor` base sheet in the rows (`tests/base_actors`) goes when the host base sheet lands.
- [ ] `rust-version` follows the organisation pin.
- [ ] H3: `device-key.person`, `invitation.by` and `release.by` (and any approval or consent field) decide whose key or decision counts, so they target the exact person kind, never the base `Actor` (any module may extend `Actor`).
- [ ] H3 shape (ruled): the kinds hold only `records.read`; the module's own human-only words write them through `module_create` and `module_update`. Ending a record (uninvite, revoke, revoke-program, remove-device) is an UPDATE of `endedAt`: set once by the word, never cleared, a second end is refused with a closed word; there is no delete, trash or restore. `guard-log` is create-only. `stop` and `reopen` update `guard-mode`. Musts: (1) "absent when ended" sits in ONE place, the guard's reader for every decision, with a row per kind; (2) remove-device and revoke act at once, no cache window, a row proves it; (3) every ending writes one `guard-log` entry in the same unit; (4) card: ended records are personal data, purged after the forgetting period through the same sweep as people (keyed on `endedAt`, only a tombstone kept). Tool note: the sheet generator refuses the kind key `word_written` today, so `endedAt` stays `read_only` and the words write it through `module_update`.
