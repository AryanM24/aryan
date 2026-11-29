# Contributing to Aryan

Thank you for wanting to help. Aryan is a small compiler with a lot of personality, and there is room for bug fixes, new builtins, documentation, tests, and unusual ideas. Please be kind to the other people here, and read the [Code of Conduct](CODE_OF_CONDUCT.md) first. If you think you found a security problem, follow [SECURITY.md](SECURITY.md) and report it privately instead of opening an issue.

## Build

You need a recent stable Rust toolchain and `clang` or `gcc`, because every program is compiled through C.

```sh
git clone https://github.com/AryanM24/aryan
cd aryan
cargo build --release          # the binary is target/release/aryan
```

Try it:

```sh
target/release/aryan -e 'say sum(1 to 100)'
target/release/aryan new hello                   # write hello.aryan, a starter program
target/release/aryan emit examples/hello.aryan   # see the generated C
target/release/aryan                             # interactive prompt
```

`ARYAN_CC` picks the C compiler (the default is `clang` if it is installed, otherwise `cc`) and `ARYAN_CFLAGS` adds flags. Add `--safe` to `run` or `build` to compile the generated C with AddressSanitizer and UndefinedBehaviorSanitizer.

## Run the tests

```sh
cargo test --release           # output tests, error tests, examples, and robustness fuzzing
sh tests/runtime/run.sh        # the C runtime unit tests, under ASan and UBSan when available
```

What each part checks:

- `tests/cases/NAME.aryan` and `tests/cases/NAME.out`: the program is compiled and run, and its stdout must match `NAME.out` exactly. There are 22 of them.
- `tests/errors/NAME.aryan`: the **first line** must be `# expect: <substring of the compile error>`, and the file must fail `aryan check` with an error that contains that substring. There are 21 of them.
- `tests/run.rs` is the harness for both of the above, and it also type-checks every file in `examples/` and `examples/learn/`.
- `tests/robustness.rs` mutates every real program (it deletes, duplicates, swaps, and inserts tokens and bytes) and runs `aryan check` on each result. The compiler may reject a mutant, but it must never panic. It runs 1,500 mutants by default, and `ARYAN_FUZZ_ITERS=6000 cargo test --release` runs more.
- `tests/runtime/` holds 575 unit tests for the C runtime. This is the fastest way to work on a runtime function, and it is where most of the bugs in [docs/bugs-found.md](docs/bugs-found.md) were found.
- `tests/fuzz/fuzz.py` is a differential fuzzer that generates random well-typed programs, computes the expected output with a Python oracle, and compares it with the compiled program's stdout. See `tests/fuzz/README.md` for the options.

CI has a separate job for the sanitizers. It runs the runtime unit tests under ASan and UBSan, compiles every `tests/cases` program with `--safe` (set `ARYAN_TEST_SAFE=1` to do the same locally), and runs 8,000 robustness mutants, and another job runs the differential fuzzer. Before you open a pull request, it is worth running your own change with `aryan run --safe`.

## Project layout

The layout is in the [README](README.md#repo-layout), and the walkthrough of how the compiler works is in [docs/internals.md](docs/internals.md). The reasons behind the big decisions are in [docs/design.md](docs/design.md).

## How to add a builtin

Say you want a new builtin called `shuffle_pairs`. There are six places to touch:

1. **Runtime C** in `src/runtime/`. Put the function in the file that fits (`list.c`, `text.c`, `data.c`, `io.c`, `jokes.c`, and so on) and give it the prefix `ar_`, for example `ar_shuffle_pairs`. The runtime files are pasted into every compiled program in the order `core, list, map, text, data, io, jokes`, so a function can only use things that are defined earlier or in the same file. Think about empty inputs, huge numbers, and anything that could overflow before you write the body, because those are the cases that have produced bugs so far.
2. **Codegen** in `src/codegen/builtins.rs`. Register the name, its argument and return types, and the C call it turns into. Every builtin can be called as `f(x, ...)` and as `x.f(...)`, and a builtin with no other arguments can drop its parentheses.
3. **Docs** in `docs/stdlib.md`. Add a row with the signature, a one-line description, and a small example in the right section. A joke builtin also gets an entry in `docs/jokes.md`.
4. **A runtime unit test** in `tests/runtime/test_runtime.c`, including the awkward inputs (empty, huge, negative, `nan`).
5. **A program test** in `tests/cases/`: add `NAME.aryan` that uses the builtin and `NAME.out` with the exact expected output. If the builtin has a new compile error, add a case in `tests/errors/` too.
6. **A line in `CHANGELOG.md`** under an "Unreleased" heading.

Then run `cargo test --release` and `sh tests/runtime/run.sh`.

## How to change the lessons

The lessons in [docs/learn.md](docs/learn.md) come from the files in `examples/learn/`, one file per lesson, named `NN_topic.aryan`. Every one of them is type-checked by `cargo test --release` and by CI, and a lesson file must not wait for input unless the lesson is about `ask` (and then it must still work when the input is empty). If you change a file, run it and paste its real output into the lesson, because the output shown there is supposed to be exactly what the compiler printed. Every `aryan` code block in `README.md`, `docs/learn.md`, and `docs/guide.md` should pass `aryan check`.

## How to add a keyword alias

The plain-English words are aliases in the `keyword` function in `src/lexer.rs`, and they map to the same token as the playful word. If you add one, it needs a case in `tests/cases/beginner.aryan` and a row in the tables in the README and in `docs/guide.md`, and you need to think about whether it breaks a program that uses that word as a variable name. `docs/internals.md` explains how colon blocks and the `in_cond` flag work in the parser.

## Code style

- Rust: run `cargo fmt` before you commit, and try to keep `cargo clippy` quiet.
- C: use a 4-space indent and the `ar_` prefix for everything in the runtime, and never use a global name that could collide with user code. Do not pass user text as a `printf` format, and guard `memcpy` and `fwrite` against a null pointer with a zero length.
- Aryan examples: prefer the terse style (pipelines, placeholders, vectorization) as long as it stays readable. In examples and docs that a beginner might read, use the plain-English keywords (`if`, `for`, `fn`, `say`) and leave the playful ones (`perhaps`, `chant`, `spell`, `shout`) for the places where the joke belongs, such as `docs/jokes.md`.
- See `.editorconfig` for whitespace settings.

## Pull requests

1. Fork the repository and make a branch from `main`.
2. Keep the change focused. One idea per pull request is much easier to review.
3. Include the tests and the docs described above.
4. Fill in the pull request template.

## Reporting bugs and suggesting features

Please use the issue templates. For a bug, the smallest `.aryan` program that reproduces it is the most useful thing you can send. For a compile error that confused you, paste the whole message, because improving the error messages and hints is always welcome. If a bug is one of memory safety or undefined behaviour, see [SECURITY.md](SECURITY.md).

## License

By contributing, you agree that your contributions are licensed under the MIT license in [LICENSE](LICENSE).
