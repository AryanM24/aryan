# Contributing to Aryan

Thanks for helping out. Aryan is a small compiler with a big personality, and there is room for bug fixes, new builtins, docs, tests, and weird ideas. Please be kind; see the [Code of Conduct](CODE_OF_CONDUCT.md).

## Build

You need a recent stable Rust toolchain and `clang` or `gcc` (programs are compiled through C).

```sh
git clone https://github.com/AryanM24/aryan
cd aryan
cargo build --release          # binary: target/release/aryan
```

Try it:

```sh
target/release/aryan -e 'shout(sum(1..=100))'
target/release/aryan emit examples/some_program.ary    # see the generated C
```

Environment: `ARYAN_CC` picks the C compiler (default `clang` if present, else `cc`), `ARYAN_CFLAGS` adds flags.

## Run the tests

```sh
cargo test --release
```

The suite lives in `tests/`:

- `tests/cases/NAME.ary` plus `tests/cases/NAME.out`: the program is compiled and run, and its stdout must match `NAME.out` exactly.
- `tests/errors/NAME.ary`: the **first line** must be `# expect: <substring of the compile error>`. The file must fail `aryan check` with an error containing that substring.
- `tests/run.rs` is the harness that runs both.

CI also runs `aryan check` on every `examples/*.ary`.

## Project layout

See the layout in the [README](README.md#repo-layout) and the walkthrough in [docs/internals.md](docs/internals.md).

## How to add a builtin

Say you want a new builtin `shuffle_pairs`. Touch these places:

1. **Runtime C** in `src/runtime/`. Put the implementation in the file that fits (`list.c`, `text.c`, `data.c`, `io.c`, `jokes.c`, ...). Prefix the function with `ar_`, for example `ar_shuffle_pairs`. Runtime files are pasted into every compiled program in the order `core, list, map, text, data, io, jokes`, so only use things defined earlier or in the same file.
2. **Codegen** in `src/codegen/builtins.rs`. Register the name, its argument and return types, and the C call it lowers to. Remember every builtin is callable as `f(x, ...)` and `x.f(...)`, and zero-argument builtins can drop the parentheses.
3. **Docs** in `docs/stdlib.md`: add a row with the signature, a one-line description, and a tiny example in the matching section. Joke builtins also get a story in `docs/jokes.md`.
4. **A test** in `tests/cases/`: add `NAME.ary` that exercises the builtin and `NAME.out` with the exact expected stdout. If it has a new compile error, add a case in `tests/errors/` too.
5. Run `cargo test --release`.
6. Add a line to `CHANGELOG.md` under an "Unreleased" heading.

## Code style

- Rust: `cargo fmt` before committing, and keep `cargo clippy` quiet where reasonable.
- C: 4-space indent, `ar_` prefix for everything in the runtime, no global names that could collide with user code.
- Aryan examples: prefer the terse idiom (pipelines, placeholders, vectorization) but keep it readable.
- See `.editorconfig` for whitespace settings.

## Pull requests

1. Fork, then create a branch from `main`.
2. Keep the change focused. One idea per pull request is easiest to review.
3. Include tests and docs as described above.
4. Fill in the pull request template.

## Reporting bugs and suggesting features

Use the issue templates. For a bug, the smallest `.ary` program that reproduces it is the most useful thing you can include. For a compile error that confused you, paste the whole message; improving error messages and hints is always welcome.

## License

By contributing you agree that your contributions are licensed under the MIT license in [LICENSE](LICENSE).
