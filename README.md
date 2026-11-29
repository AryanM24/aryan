# Aryan

[![CI](https://github.com/AryanM24/aryan/actions/workflows/ci.yml/badge.svg)](https://github.com/AryanM24/aryan/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Aryan is a tiny, typed, playful language that says a lot in very few characters, and then compiles to a native binary that runs as fast as Rust.**

It reads like Wolfram Language, crunches data like NumPy, pipes like Elixir, has no `null`, no exceptions, no borrow checker, and a built-in function called `Tatted()` that you should absolutely never call.

Source files end in `.ary`. The compiler is a single Rust binary called `aryan`. Under the hood your program becomes C, and `clang -O2` does the rest.

## The 30-second taste

```aryan
# No main(), no imports, no semicolons. Top-level code just runs (script mode).

shout((1..=20) |> filter(_ % 2 == 0) |> map(_ ^ 2) |> sum)     # 1540

temps := [21.5, 30.1, 18.2, 35.0, 27.4]
hot   := temps[temps > 25.0]                                  # boolean mask
shout(hot)                                                    # [30.1, 35.0, 27.4]
shout(temps * 2.0)                                            # vectorized math
shout("avg {fixed(temps.mean, 2)}, max {temps.max ?? 0.0}")   # interpolation, ?? fallback

counts := "the cat saw the dog and the bird".split.tally      # {str: int}, ordered
shout(counts)                                                 # {"the": 3, "cat": 1, ...}

shout(Tatted("aryan"))                                        # 𝔞𝔯𝔶𝔞𝔫
```

That is a whole program. Save it as `taste.ary` and run `aryan taste.ary`.

## Why Aryan

| You want | Aryan gives you |
|---|---|
| Speed | Compiles to C and then `clang -O2`. Native code, no VM, no GC. Competitive with Rust on tight loops. |
| No billion-dollar mistake | There is no `null`. Absence is `?T` and you must deal with it (`??`, `peek`, `try`). |
| No exceptions | Failure is a value: `!T`. Raise with `oops "msg"`, propagate with `try`. Ignoring a `!T` is a compile error. |
| No borrow checker | Everything has value semantics. Lists and maps are reference-counted copy-on-write, so copies are O(1) and mutation happens in place when unshared. |
| Wolfram-style terseness | `xs \|> filter(_ > 2) \|> sum`. One line does what other languages need a page for. |
| Data-crunching batteries | `read_csv`, `group_by`, `tally`, `mean`, `median`, `stddev`, `percentile`, `table`, `bars`, and more are built in. |
| Friendly errors | Compile errors point at the spot, suggest fixes, and translate habits (`fn` becomes `spell`, `return` becomes `yeet`). |
| Fun | `spell`, `chant`, `brew`, `yeet`, and builtins like `mog`, `aura`, `sus`, and `Tatted`. |

## Install

You need a Rust toolchain (to build the compiler) and `clang` or `gcc` (to compile your programs).

```sh
git clone https://github.com/AryanM24/aryan
cd aryan
cargo build --release
# the binary is at target/release/aryan
./target/release/aryan -e 'shout("hello, world")'
```

Put `target/release/aryan` on your `PATH` if you like. Set `ARYAN_CC` to choose a C compiler (default is `clang` if present, else `cc`) and `ARYAN_CFLAGS` to add flags.

## CLI usage

```
aryan file.ary [args]          # compile + run (same as `aryan run file.ary`)
aryan run file.ary [args]
aryan build file.ary [-o out]  # native binary
aryan emit file.ary            # print generated C
aryan check file.ary           # type-check only
aryan -e 'shout(sum(1..=100))' # run a one-liner
```

## Syntax cheat-sheet

| Aryan | Meaning |
|---|---|
| `x := 5` / `summon x: int = 5` | immutable binding |
| `brew n = 0` then `n += 1` | mutable binding |
| `spell f(a: int, b: int) -> int { ... }` | function |
| `spell sq(x: int) => x * x` | one-liner function |
| `yeet v` | return |
| `perhaps c { } otherwise perhaps d { } otherwise { }` | if / else if / else |
| `c ? a : b` | ternary |
| `spin cond { }` | while loop |
| `chant i in 0..10 { }` | range loop (`..=` is inclusive) |
| `chant i, x in xs { }` / `chant k, v in m { }` | loop with index or key |
| `bail` / `skip` | break / continue |
| `yep` / `nope` | true / false |
| `and` `or` `not` | logic |
| `critter Pos { x: int, y: int }` | struct, built with `Pos { x: 1, y: 2 }` |
| `[1, 2, 3]`  `{"a": 1}` | list, ordered map |
| `?int`, `nothing` | optional |
| `!int`, `oops "msg"` | result and failure |
| `try x`, `x ?? 0` | propagate / fallback |
| `peek v = x { } otherwise e { }` | branch on `?T` or `!T` |
| `\|x\| x * 2`, `_ * 2` | lambda, placeholder lambda |
| `xs \|> f(b)` | pipeline, same as `f(xs, b)` |
| `xs.f(y)` | method-style call, same as `f(xs, y)` |
| `"hi {name}"` | string interpolation |
| `a ^ b`, `a ++ b` | power, concat |
| `xs[1..3]`, `xs[-1]`, `xs[xs > 3]` | slice, negative index, boolean mask |

The full tour is in [docs/guide.md](docs/guide.md).

## Data processing example

Given `sales.csv`:

```
region,item,amount
north,widget,12.50
south,widget,9.00
north,gadget,30.25
south,gadget,14.75
east,widget,8.00
```

```aryan
rows := try read_csv("sales.csv")                 # ![[str]], first row is the header
groups := rows.drop(1).group_by(|r| r[0])         # {region: [rows]}

brew out = [["region", "orders", "avg amount"]]
chant region, grp in groups {
  amounts := grp.map(|r| parse_float(r[2]) ?? 0.0)
  out.push([region, str(grp.len), fixed(amounts.mean, 2)])
}
table(out)
```

Output (box-drawn table):

```
┌────────┬────────┬────────────┐
│ region │ orders │ avg amount │
├────────┼────────┼────────────┤
│ north  │ 2      │ 21.38      │
│ south  │ 2      │ 11.88      │
│ east   │ 1      │ 8.00       │
└────────┴────────┴────────────┘
```

## Joke builtins

Aryan ships builtins that are real, working, and mostly unnecessary. See [docs/jokes.md](docs/jokes.md) for the lore.

| Builtin | What it does |
|---|---|
| `Tatted()` | Prints `bzzzzzzzt` and a random ASCII-art tattoo. Permanent. No takebacks. |
| `Tatted(x)` | Returns `str(x)` in blackletter, like a neck tattoo. `Tatted("aryan")` is `𝔞𝔯𝔶𝔞𝔫`. |
| `fr(x)` | "For real": debug-prints `x` to stderr and hands it back (like Rust's `dbg!`). |
| `no_cap(cond, msg)` | Assertion. Fails with `🧢 cap detected`. |
| `skill_issue(msg)` | Crashes on purpose. |
| `sus(xs)` | Returns the outliers. |
| `mog(a, b)` | Returns whoever mogs the other, and announces it. |
| `aura(x)` | A deterministic, scientifically meaningless aura score. |
| `yap(n)` | `n` words of corporate filler. Great fake test data. |

## Benchmarks

Numbers come from the programs in [`bench/`](bench) on a dev machine. Your mileage will vary, so run them yourself.

Best of 3 runs; Aryan built with `aryan build` (clang `-O2`), Rust with `rustc -C opt-level=3`, Python 3.

| Benchmark | Aryan | Rust | Python |
|---|---|---|---|
| `fib(40)`, naive recursion | **0.23 s** | 0.32 s | 11.1 s |
| primes below 5,000,000, trial division | **1.20 s** | 1.25 s | – |
| data pipeline: 2M floats → map / filter / sum / mean / sort | 0.19 s | **0.09 s** | 1.17 s |

Aryan matches or beats Rust on tight numeric code. The data pipeline is about 2x behind Rust, because Rust fuses iterator chains while Aryan builds each intermediate list. It's still about 6x faster than Python.

## Influences

Aryan stands on friendly shoulders:

- **Wolfram Language** for the idea that one line should do a lot.
- **NumPy / APL** for vectorized math and boolean masks.
- **Elixir / F#** for the `|>` pipeline.
- **Scala** for `_` placeholders.
- **Swift / Hylo** for value semantics instead of borrowing.
- **Koka** for Perceus-style reference counting.
- **Rust** for `Result` and `?` (here spelled `!T` and `try`).
- **Python** for ordered dicts and slice semantics.

## Repo layout

```
src/            the compiler (Rust)
  lexer.rs  parser.rs  ast.rs  types.rs  error.rs  main.rs
  codegen/      mod.rs  expr.rs  builtins.rs  repr.rs
  runtime/      the C runtime: core list map text data io jokes (.c)
tests/          cases/ (program + expected output), errors/ (must fail to compile), run.rs
examples/       sample .ary programs
bench/          benchmark programs
editors/        editor support (VS Code syntax)
docs/           guide, stdlib, jokes, internals, roadmap
```

## Documentation

- [Language guide](docs/guide.md) - a friendly tour with runnable examples
- [Standard library](docs/stdlib.md) - every builtin, with signatures
- [Joke builtins](docs/jokes.md) - the lore
- [Compiler internals](docs/internals.md) - how it works
- [Roadmap](docs/roadmap.md) - honest limits and what comes next

## Contributing

Bug reports, new builtins, docs fixes, and weird test programs are all welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and please read the [Code of Conduct](CODE_OF_CONDUCT.md). Release notes live in [CHANGELOG.md](CHANGELOG.md).

## License

MIT. Copyright (c) 2026 Aryan. See [LICENSE](LICENSE).
