# Changelog

All notable changes to Aryan are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [1.2.0] - 2026-11-29

This release is about usability. I wanted a person who has never programmed to be able to learn all of Aryan in a day, so the language now has a plain-English layer on top of the playful keywords, and everything that was already there still works.

### Added
- The `.aryan` file extension. `.ary` still works, and every example and test was renamed.
- A friendlier command line. `aryan` with no arguments opens the REPL, `aryan new hello` writes `hello.aryan` with a starter program, `aryan code.aryan` runs a file, `aryan help` prints the usage, and a mistyped command such as `aryan rnu x` says that there is no file called `rnu` instead of a confusing error. `aryan repl` and `aryan run` still work.
- Plain-English keywords that are aliases of the playful ones: `if` (`perhaps`), `else` (`otherwise`), `else if` and `elif`, `while` (`spin`), `for` (`chant`), `return` (`yeet`), `break` (`bail`), `continue` (`skip`), `true` and `false` (`yep` and `nope`), and `fn` (`spell`). Bools still print as `yep` and `nope`. Both sets can be mixed in one file.
- Colon blocks, like Python. `if x = 5: say "five"` on one line, or a `:` followed by indented lines. Braces still work. The parser finds the end of a colon block by indentation.
- Inside a condition (`if`, `while`, `for ... in`), a single `=` means "equals", and `is` and `is not` work as well (`if name is not "":`).
- `x = 5` creates a variable that can change. `x := 5` and `summon` make one that cannot, and `x: [int] = []` declares a variable with a type.
- `say`, `print`, `shout`, and `whisper` work without brackets and take several values separated by commas, which are printed with spaces between them. `say "total:", n` prints `total: 3`.
- `ask "Name? "` reads a line, also without brackets. It gives back `""` at the end of input, so it never fails.
- `repeat 3 times: say "hi"` (the word `times` is optional).
- `1 to 10`, an inclusive range that is the same as `1..=10`, so `for i in 1 to 10:` works.
- One-line functions with `=`, as in `fn double(x: int) = x * 2` (the same as `=>`, with the return type inferred).
- A new test program (`tests/cases/beginner.aryan`) written only in the plain style, and new error tests for the new messages.
- `docs/learn.md`, "Learn Aryan in a day", an 11-lesson course for someone who has never programmed, and the 11 runnable programs behind it in `examples/learn/`. CI type-checks them on every push.
- A section in `docs/design.md` on why the plain-English layer exists, why both keyword sets stay, why `=` means equals inside a condition, and why plain assignment creates variables with block scope. A section in `docs/internals.md` on how the lexer aliases, colon blocks, and the `in_cond` flag work.

### Fixed before release
- `say (1 + 2) * 3` prints 9: with a space after the name, a `(` starts the argument. `say(1)` with no space is still an ordinary call.
- `say -x` works (a `-` glued to the value), and `say {"a": 1}` prints the map.
- `say xs |> sum` pipes first and then prints, because each argument is a full expression, so a pipeline no longer has to end with `|> say`.
- A single `=` means equals inside parentheses and call arguments as well as in conditions, so `xs.filter(_ = 2)` works.
- `xs.map(_ * _)` squares: when the receiving function passes one value, every `_` is that value. When it passes two (`reduce(xs, 0, _ + _)`), each `_` is a separate value, as before.

### Changed
- A variable that is created inside a block (an `if` or a loop) now disappears when the block ends, and the compiler explains that with a hint when you use it afterwards: create it before the block, then change it inside.
- Habit hints only fire when another name follows (`let x = 5`, `var x = 5`, `def f`), so a variable can be called `var`. The hints for `let`, `var`, `const`, `def`, `func`, `class`, `struct`, `null`, and similar words now point to the plain-English forms (`x = 5`, `fn`). `if`, `for`, `while`, `return`, `true`, and `print` are no longer habits to correct, because they work.
- The README now leads with the simple side of the language, and the guide, the standard library page, the jokes page, the safety page, the roadmap, and the contributing guide were updated to match.
- The version is now 1.2.0.

### Checks
`cargo test --release` passes (23 output programs, 21 error programs, 23 type-checked examples, and the robustness fuzzer), the 575 runtime unit tests pass, every `tests/cases` program passes under `--safe`, 6,000 robustness mutants ran with no compiler panic, and a 300-program differential fuzzer run (seed 21) had 0 mismatches.

## [1.1.0] - 2026-11-29

This release is mostly about trust. I wanted to be able to say what Aryan guarantees and have tests behind each statement, so most of the work is in testing, in the C runtime, and in the documentation.

### Added
- `aryan repl`, an interactive prompt. A bare expression is shown automatically. It works by recompiling the growing program for every entry and printing only the new output, and it has `:reset` and `:quit`.
- The `--safe` flag for `run`, `build`, and `repl`. It compiles the generated C with AddressSanitizer and UndefinedBehaviorSanitizer (`-fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all`) and falls back from `clang` to `gcc` to `cc` when a compiler has no sanitizer runtime.
- Robustness fuzzing (`tests/robustness.rs`): every real program is mutated thousands of times and the compiler must never panic. 6,000 mutants ran clean.
- 575 C runtime unit tests (`tests/runtime/`), built under ASan and UBSan.
- A differential fuzzer (`tests/fuzz/fuzz.py`) that compares the compiled program's output with a Python oracle on random well-typed programs. 2,800 programs ran with 0 mismatches.
- Sanitizer CI: a separate job runs the runtime unit tests under ASan and UBSan, compiles every test program with `--safe`, and runs 8,000 robustness mutants. A second job runs the differential fuzzer.
- New documentation: `docs/semantics.md` (the grammar and typing rules), `docs/safety.md` (the threat model), `docs/design.md` (design decisions), `docs/bugs-found.md` (a log of the bugs the tests found), and `SECURITY.md`.
- `mog(a, b)`: returns whichever value mogs the other and prints `🗿 X mogs Y` to stderr. Numbers are compared by size and anything else by `aura`.

### Changed
- `sort` on `[int]` and `[float]` uses a merge sort specialized for the element type, which is about 5x faster. The data pipeline benchmark went from 0.50 s to 0.19 s.
- Rewrote all documentation, and added the "Limitations and non-goals" section to the README.
- `not` binds looser than comparisons (`not a == b` is `not (a == b)`), and `??` binds tighter than comparisons (`x ?? 0 > 2` is `(x ?? 0) > 2`).
- Deep recursion now prints `💥 aryan panic: the program crashed (stack overflow ...)` and exits with status 101.
- `parse_float("1e999")` is a failure instead of `inf`.
- Annotated lambda parameters are checked against what the builtin passes, so `[1, 2].map(|x: str| x)` is a compile error.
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

Writing the formal spec (`docs/semantics.md`) found 9 compiler bugs, which are also fixed:
- Returning a `chant` loop variable moved the element instead of copying it, so changing the result changed the original.
- `range` and `fill` with huge counts wrapped the allocation size and overflowed the heap. They now exit with status 102 and `aryan: that's too big to fit in memory`.
- `to_int`, `floor`, `ceil`, and `round` of a `nan` or an out-of-range float were undefined behaviour. They now panic, and `--safe` adds `-fsanitize=float-cast-overflow`.
- `chant i in a..=9223372036854775807` looped forever.
- A wrongly annotated lambda parameter compiled and misread its argument.
- Operands and call arguments were evaluated in a different order by `clang` and `gcc`. They are now evaluated left to right everywhere.
- `spell f() => g()` failed to compile when `g` returns `!`.
- Critter literal fields were evaluated in an order the C compiler picked. They now run in the order they are written.
- `xs[a..=9223372036854775807]` wrapped and gave an empty slice.

### Known limitations
- Memory is still never freed. See `docs/roadmap.md`. A deep recursion that allocates can run out of memory before it overflows the stack.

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
