# Changelog

All notable changes to Aryan are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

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
- Joke builtins, including `Tatted`, `fr`, `no_cap`, `skill_issue`, `bruh`, `sus`, `cook`, `rizz`, `aura`, and `yap`.
- Friendly compile errors with hints, and runtime panics with line numbers.
- Test suite (`cargo test`), examples, benchmarks, and documentation under `docs/`.

### Known limitations
- Memory is never freed in v1. See `docs/roadmap.md`.
