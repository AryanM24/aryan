## What does this change?

A short description of the change, and why you made it.

## Checklist

- [ ] `cargo build --release` succeeds
- [ ] `cargo test --release` passes
- [ ] `sh tests/runtime/run.sh` passes (if you changed anything in `src/runtime/`)
- [ ] New behavior has a test in `tests/cases` (or `tests/errors` for compile errors), and runtime changes have a unit test in `tests/runtime`
- [ ] I ran my change with `aryan run --safe` and the sanitizers stayed quiet
- [ ] New or changed builtins are documented in `docs/stdlib.md`
- [ ] Docs and `CHANGELOG.md` are updated if the change is visible to users

## Notes for the reviewer

Anything tricky, any trade-offs, and anything you were unsure about. If you touched C code, say which edge cases you thought about (empty input, huge numbers, `nan`, a null pointer with a zero length).
