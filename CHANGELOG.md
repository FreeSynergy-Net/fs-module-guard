# Changelog

Version = tag.

## Unreleased

- Clock (audit A3): the guard's own `Clock` and `SystemClock` are removed (never released); the engine and the `ConsentBook` take the shared `fs_kernel_types::Clock` (`now() -> Utc`, millisecond since the epoch). Tests use their own steppable clock over that trait. Written with the help of Claude (Anthropic).
- Repository initialised.
- First slice (not released): the legacy fs-messages-guard moved in as crate `fs-guard` with its 284 tests, on the old pins.
