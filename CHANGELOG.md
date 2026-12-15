# Changelog

Version = tag.

## Unreleased

- Repository initialised.
- First slice (not released): the legacy fs-messages-guard moved in as crate `fs-guard` with its 284 tests, on the old pins.
- Open before the first tag: Windows rename durability of the stop marker (folder sync on Windows) is a tag gate, see the checklist.
- The core types now come from the fs-message crate of fs-module-message (git rev), no longer from the legacy fs-messages; the old-org patch and the CORE_DIR path trick are gone (CORE_DIR stays only to find the crate sources for two structure tests).
