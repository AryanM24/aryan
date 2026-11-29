# Changelog

All notable changes to Aryan are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [1.1.0] - 2026-11-29

This release is mostly about trust. I wanted to be able to say what Aryan guarantees and have tests behind each statement, so most of the work is in testing, in the C runtime, and in the documentation.

### Added
- `aryan repl`, an interactive prompt. A bare expression is shown automatically. It works by recompiling the growing program for every entry and printing only the new output, and it has `:reset` and `:quit`.
- The `--safe` flag for `run`, `build`, and `repl`. It compiles the generated C with AddressSanitizer and UndefinedBehaviorSanitizer (`-fsanitize=address,undefined -fno-sanitize-recover=all`) and falls back from `clang` to `gcc` to `cc` when a compiler has no sanitizer runtime.
- Robustness fuzzing (`tests/robustness.rs`): every real program is mutated thousands of times and the compiler must never panic. 6,000 mutants ran clean.
- 575 C runtime unit tests (`tests/runtime/`), built under ASan and UBSan.
- A differential fuzzer (`tests/fuzz/fuzz.py`) that compares the compiled program's output with a Python oracle on random well-typed programs.
- Sanitizer CI: a separate job runs the runtime unit tests under ASan and UBSan, compiles every test program with `--safe`, and runs 8,000 robustness mutants. A second job runs the differential fuzzer.
- New documentation: `docs/semantics.md` (the grammar and typing rules), `docs/safety.md` (the threat model), `docs/design.md` (design decisions), `docs/bugs-found.md` (a log of the bugs the tests found), and `SECURITY.md`.
- `mog(a, b)`: returns whichever value mogs the other and prints `🗿 X mogs Y` to stderr. Numbers are compared by size and anything else by `aura`.

### Changed
- `sort` on `[int]` and `[float]` uses a merge sort specialized for the element type, which is about 5x faster. The data pipeline benchmark went from 0.50 s to 0.19 s.
- Rewrote all documentation, and added the "Limitations and non-goals" section to the README.
- The version is now 1.1.0.

### Removed
- The joke builtins `npc`, `delulu`, and `rizz`.

### Fixed
Every bug below was found by the new runtime tests or the sanitizers, and each has a test. The details are in `docs/bugs-found.md`.
- `random_int(INT64_MIN, INT64_MAX)` overflowed a signed integer (UBSan).
- `memcpy` and `fwrite` were called with a null pointer and a zero length in `ar_copy_buf`, `ar_print`, `ar_write_file`, `starts_with`, `ends_with`, and `to_csv`.
- `range` overflowed its element count for extreme bounds, and `chunk` overflowed for huge sizes.
- `parse_int` wrapped `"18446744073709551624"` around to `4`, and accepted `"_"` as `0`.
- `parse_float` accepted embedded NUL bytes, `nan`, `inf`, and hex floats.
- `fixed` truncated and over-read for values like `1e300` with 30 digits.
- `chr` encoded surrogates as invalid UTF-8.
- `unbased` accepted a lone leftover character.
- `percentile` let `nan` bypass the range check.
- `to_csv` dropped a row that had a single empty field.
- `Tatted(x)` read past the end of truncated UTF-8.

### Known limitations
- Memory is still never freed. See `docs/roadmap.md`.
- `to_int`, `floor`, `ceil`, and `round` use a plain C cast, which is undefined behaviour in C for `nan` and out-of-range values.

## [1.0.0] - 2026-11-29

Initial release.

### Added
- The `aryan` compiler: lexer, parser, single-pass type checker and C code generator, driving `clang -O2` (or `$ARYAN_CC`).
- CLI: `aryan file.ary`, `run`, `build [-o out]`, `emit`, `check`, and `-e` one-liners.
- Language: spells, `:=` / `summon` / `brew` bindings, `perhaps` / `otherwise`, `spin`, `chant`, `bail` / `skip`, ternary, critters, lists, ordered maps, lambdas, `_` placeholders, `|>` pipelines, method-style calls, string interpolation, slicing, and membership tests.
- Vectorized arithmetic and comparison on lists, and boolean-mask indexing.
- Optionals (`?T`, `nothing`, `??`, `peek`) and results (`!T`, `oops`, `try`).
- Script mode: top-level statements run without a `main` spell.
- Copy-on-write reference-counted lists and maps with value semantics.
- Standard library: output and conversion, math, text, lists, stats, maps, files, CSV, `table`, and `bars`.
- Joke builtins, including `Tatted`, `fr`, `no_cap`, `skill_issue`, `bruh`, `sus`, `cook`, `aura`, and `yap`.
- Friendly compile errors with hints, and runtime panics with line numbers.
- Test suite (`cargo test`), examples, benchmarks, and documentation under `docs/`.

### Known limitations
- Memory is never freed in v1. See `docs/roadmap.md`.
