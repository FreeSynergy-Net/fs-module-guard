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
- [ ] 22.12. Rows moved off the guard (advisor M2, table "deleted row -> where it lives"). Home "guard" = a row in this repo now; home "module" = a row for fs-module-message (C13 card, same step as the guard head; until it lands the row is open there, not lost):
  - out_of_reach.rs (3 rows) -> guard: tests/out_of_reach.rs `no_path_of_the_contract_changes_the_guards_state` (every read, hook, decision, stop, report and delivery at the state id and at swapped ids leaves record, log and rights unchanged); module: the ingest/sync/provider paths and "the record in the module's own store" (attach refuses it: attach kit rule c).
  - review_ways_in.rs (6 rows): `a_guard_cannot_come_in_once_a_provider_is_there`, `attaching_to_a_second_messenger_changes_neither` -> guard: tests/world_passes_kit.rs (attach kit rules a, b, c, run on the guard's world); `a_report_cannot_land_beside_a_persons_question`, `only_transports_are_kinds_of_account_and_unknown_kinds_are_invalid`, `an_account_of_type_agent_is_refused_in_every_spelling`, `one_engine_per_store_and_per_repository` -> module (fs-module-message).
  - port.rs `settled_is_final_for_the_engine_too_and_an_empty_detail_keeps_the_shown_one` -> guard: tests/world_passes_kit.rs write kit (an empty detail keeps the held one); module: "a settled call stays final" and the same kit run on the real port.
  - structure.rs: `nobody_outside_can_build_the_capabilities_or_reach_a_guard_from_a_gate` stays in the guard (tests/structure.rs, compile-fail rows: LocalEnrolment, GuardEngine literal, no state method on a Gate, no risk argument on check); `the_core_has_no_dependency_on_this_crate` -> gone (the contract crate is a registry dependency, it cannot name the guard); `a_provider_gets_no_way_into_the_guard_or_the_store` -> module (the contract has no Provider trait; the module's provider trait must not name guard or store).
  - `without_a_guard_decide_and_stop_answer_unsupported`, `without_a_guard_nobody_reads_as_an_ai` -> guard: `without_a_guard_decide_and_stop_are_refused` + attach kit; the "nobody reads as AI" half is the module's `sender_kind` without a guard (module).
  - `every_capability_the_program_reports_is_in_the_table`, `the_uris_are_the_contracts` (2), `this_test_knows_every_method_of_the_traits` -> module (capability report, URIs and the method list belong to the module that has the Messenger).
  - `a_message_met_by_a_stop_between_question_and_write_is_cancelled`, `the_note_of_a_question_reads_as_an_ai`, `a_listener_filtered_to_another_conversation_hears_nothing` -> module (module asks `open_for_reports` again after its write; sender kind of the guard's note; event filter).
  - Refusal reasons (advisor M3): tests/refusal_reasons.rs, one row per `Refusal` variant (exhaustive, new variant does not compile without a row), the AI-marked refusal distinct from "invalid" by value and text.
- [x] 23.12. (done: tests/refusal_reasons.rs) Decision refusal reason texts ("used before", "no such call", "marked as AI") are no longer visible through the door (only the class: stale, settled, not-asked, invalid); keep a guard-internal row per reason if the texts matter
- [ ] 22.12. Switch the guard's clock to fs_types Utc, then G1
