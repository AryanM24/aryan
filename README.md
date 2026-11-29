# Aryan

[![CI](https://github.com/AryanM24/aryan/actions/workflows/ci.yml/badge.svg)](https://github.com/AryanM24/aryan/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Aryan is a programming language that I built so that everything in it is easy. I want a person who has never programmed to be able to learn all of it in a day, and then figure things out on their own, while still being able to do a lot with a very small amount of code. I got that idea from Wolfram Language, where one short line can do what takes a page somewhere else.

**[Learn Aryan in a day](docs/learn.md)** is a course for someone starting from nothing, with 11 short lessons that you can run as you read.

Under the simple surface it is a statically typed language that compiles to C and then to a native binary. It has no `null`, errors are ordinary values, every index is bounds-checked, and I have tried to make sure that no undefined behaviour is reachable from Aryan code, which I check by running the whole test suite under AddressSanitizer and UndefinedBehaviorSanitizer.

Source files end in `.aryan`. The compiler is one Rust binary called `aryan` with no dependencies. Your program becomes one C file, and `clang -O2` (or `gcc`) does the rest.

## It starts simple

Here is a whole program:

```aryan
score = 93
if score >= 90: say "A"
```

```
A
```

You write `x = 5` to make a variable, `if` and `for` and `while` the way you would in Python, and `say` to print, without any brackets. Blocks can go on one line after a colon or on indented lines below it, and `=` inside an `if` means "equals", so `if name = "Ada":` reads the way you would say it. This is a slightly longer program, with a loop, a list, and a prompt:

```aryan
name = ask "What's your name? "
if name = "": name = "friend"
say "Hi, {name}!"

scores = [72, 95, 88, 61, 79]
for s in scores:
    if s >= 90: say s, "is an A"
    else if s >= 80: say s, "is a B"
    else: say s, "needs work"

repeat 3 times: say "hip hip hooray"
```

```
What's your name? Hi, friend!
72 needs work
95 is an A
88 is a B
61 needs work
79 needs work
hip hip hooray
hip hip hooray
hip hip hooray
```

That output is from running the file with nothing typed at the prompt. `ask` gives back an empty string when there is no input, so the program still works.

## The same language does a lot in a few lines

None of the simple parts go away when you need more. This is the same language, reading a CSV file and drawing a chart of the totals:

```aryan
rows = try read_csv("sales.csv")
totals: {str: float} = {}
for row in rows.drop(1): totals[row[0]] += parse_float(row[2]) ?? 0.0
bars(totals.keys, totals.values)
```

```
north │████████████████████████████████████████ 42.75
south │██████████████████████ 23.75
east  │███████ 8.0
```

And this one uses the shortcuts that the language is built around: `_` for "each item", `|>` to pass a result to the next step, and math that works on whole lists at once.

```aryan
say sum((1 to 100) ^ 2)                                  # 338350
(1 to 20) |> filter(_ % 2 == 0) |> map(_ ^ 2) |> sum |> say    # 1540

temps = [21.5, 30.1, 18.2, 35.0, 27.4]
say temps[temps > 25.0]                                  # [30.1, 35.0, 27.4]
say temps * 2.0                                          # [43.0, 60.2, 36.4, 70.0, 54.8]
```

When something can fail, the compiler makes you say what happens. This program reads a CSV file, averages one column, and handles the case where the file does not exist:

```aryan
fn average(path: str) -> !float {
  rows := try read_csv(path)
  amounts := rows.drop(1).map(|r| parse_float(r[2]) ?? 0.0)
  if amounts.len == 0 { oops "{path} has no data rows" }
  amounts.mean
}

for path in ["sales.csv", "missing.csv"] {
  peek avg = average(path) {
    say "{path}: average sale is {fixed(avg, 2)}"
  } otherwise why {
    say "{path}: {why}"
  }
}
```

```
sales.csv: average sale is 14.90
missing.csv: can't open `missing.csv`: No such file or directory
```

`!float` means "a float, or a failure with a message", and the compiler will not let you ignore it. `try` unwraps the value or passes the failure up to the caller. The `peek` at the bottom is where the failure finally gets looked at.

<details>
<summary>The C that <code>aryan emit</code> generates for <code>average</code></summary>

```c
static res_float g_average(ar_str path_1) {
    ar_list rows_3 = ar_list_retain(({ res_list_list_str _t2 = ar_read_csv(path_1); if (!_t2.ok) return (res_float){.ok = false, .err = _t2.err}; _t2.val; }));
    ar_list amounts_13 = /* drop(1), then a loop that calls the lambda on every row */ ...;
    if (({ int64_t _t14 = ((amounts_13).len); int64_t _t15 = INT64_C(0); (_t14 == _t15); })) {
        return (res_float){.ok = false, .err = ({ ar_sb _t16 = {0}; ar_sb_add(&_t16, path_1); ar_sb_add(&_t16, AR_STR(" has no data rows", 17)); ar_sb_done(&_t16); })};
    }
    return ((res_float){.ok = true, .val = ar_stat(amounts_13, 1, AR_MEAN, 0, 5)});
}
```

I replaced the middle statement with a comment because the real one is a very long line. Everything else is exactly what the compiler prints. The things to notice are that `res_float` is a plain struct with an `ok` flag (there are no exceptions and no null), and that `try` became a GNU statement expression that returns from the function early. [docs/internals.md](docs/internals.md) explains the rest.

</details>

## Two ways to write it

Aryan has a plain-English set of keywords and a playful set, and they mean exactly the same thing. You can mix them in one file.

| Plain | Playful | Meaning |
|---|---|---|
| `if` / `else if` or `elif` / `else` | `perhaps` / `otherwise perhaps` / `otherwise` | decisions |
| `for` | `chant` | loop over a range, list, or map |
| `while` | `spin` | loop while a condition holds |
| `break` / `continue` | `bail` / `skip` | leave a loop, or go to the next round |
| `fn` | `spell` | a function |
| `return` | `yeet` | give back a result |
| `true` / `false` | `yep` / `nope` | booleans (they always print as `yep` and `nope`) |
| `say` or `print` | `shout`, `whisper` | print (`whisper` has no newline) |

I started with the playful words and added the plain ones in 1.2 because a beginner should not have to learn a joke before they can write a loop. I kept the playful ones because I like them and because every program that already used them still works. [docs/design.md](docs/design.md#a-plain-english-layer-and-why-both-stay) has the reasoning.

## Why I built it

I wanted to know what actually happens between typing `xs |> map(_ * 2)` and a CPU doing the multiplication, and the only way I trusted myself to find out was to build every layer: the lexer, the parser, the type checker, the code generator, and the runtime. I chose C as the target because I could read the output and see exactly what my compiler had done. Reading that output also made me care about what the generated C was allowed to do. Many of the interesting bugs in this project were not in the type checker at all, they were undefined behaviour hiding in the small C runtime underneath it, and I only found them once I started running everything under sanitizers (the full list is in [docs/bugs-found.md](docs/bugs-found.md)).

The syntax comes from languages I wanted to borrow from. Wolfram Language and NumPy showed me that one line can do what takes a page elsewhere, so Aryan has `_` placeholders, `|>` pipelines, and math that works on whole lists. Python showed me what a language looks like when a beginner can read it, so Aryan has colon blocks and plain `x = 5`. The playful keywords (`spell`, `chant`, `yeet`) are a joke that I decided to commit to. The reasoning behind each of these choices is in [docs/design.md](docs/design.md).

## What makes it different

| Property | What Aryan does | How you can check it |
|---|---|---|
| Easy to start | `say`, `x = 5`, `if`, `for`, and `while` work the way a beginner expects, and `aryan new hello` writes a starter program. | [docs/learn.md](docs/learn.md), and every example in it is a file in `examples/learn/`. |
| Native speed | Generates C and compiles it with `clang -O2`. No VM and no garbage collector. | [Benchmarks](#benchmarks) below, and `aryan emit` to read the C. |
| No `null` | Absence is `?T` and you must handle it with `??`, `peek`, or `try`. | No generated struct has a nullable field. See [docs/safety.md](docs/safety.md). |
| No exceptions | Failure is a value of type `!T`. Ignoring one as a statement is a compile error. | `tests/errors/ignored_result.aryan`. |
| No borrow checker, no GC | Values behave as if every assignment copies. Lists and maps are reference counted and copy-on-write, so copies are O(1) and mutation is in place when the buffer is unshared. | [docs/design.md](docs/design.md#value-semantics-and-copy-on-write-instead-of-a-borrow-checker-or-a-gc). |
| Bounds-checked | Every list index goes through one checked function, negative indexes count from the end, and an out-of-range index panics with the line number and exit code 101. | `xs = [1,2,3]` then `xs[10]` prints the panic. |
| Data batteries | `read_csv`, `group_by`, `tally`, `mean`, `median`, `stddev`, `percentile`, `table`, `bars` are built in. | [docs/stdlib.md](docs/stdlib.md). |
| Helpful errors | Compile errors point at the spot, suggest a fix, and translate habits from other languages (`let x = 5` becomes `x = 5`, `def` becomes `fn`). A variable that vanished when a block ended gets an explanation of exactly that. | `tests/errors/` has 21 of them. |

## Install and usage

You need a Rust toolchain to build the compiler and `clang` or `gcc` to compile your programs.

```sh
git clone https://github.com/AryanM24/aryan
cd aryan
cargo build --release
./target/release/aryan -e 'say "hello, world"'
```

Put `target/release/aryan` on your `PATH` if you want to call it from anywhere. `ARYAN_CC` chooses the C compiler (the default is `clang` if it is installed, otherwise `cc`) and `ARYAN_CFLAGS` adds flags.

```
aryan                            open the interactive prompt
aryan new hello                  write hello.aryan with a starter program
aryan code.aryan [args]          compile and run (same as `aryan run code.aryan`)
aryan build code.aryan [-o out]  write a native binary
aryan emit code.aryan            print the generated C
aryan check code.aryan           type-check only, no C compiler needed
aryan -e 'say sum(1 to 100)'     run a one-liner
aryan help                       print this list
aryan version
```

The old `.ary` extension still works, and so does the old `aryan repl` command. If you mistype a command, for example `aryan rnu x`, you get a message saying there is no file called `rnu`, and a pointer to `aryan help`.

### The REPL

```
$ aryan
aryan 1.2.0 repl. type code, `:reset` to start over, `:quit` to leave.
aryan> x = 4
aryan> x * 2
8
aryan> xs = [1, 2, 3]
aryan> xs.map(_ * 3)
[3, 6, 9]
aryan> :quit
```

A bare expression is shown automatically. The REPL works by keeping your session as a growing program: each entry is compiled together with everything before it, the program runs, and only the new output is printed. This means the REPL is as honest as the compiler (the same type checker sees every line), but it also means each entry costs one C compile, and a line that reads input or the clock is re-run every time. `:reset` throws the session away. An entry that crashes is not kept.

### The `--safe` flag

```sh
aryan run --safe file.aryan
aryan build --safe file.aryan -o file
```

`--safe` compiles the generated C with `-fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all`, so any memory error or undefined behaviour aborts the program with a stack trace instead of silently doing something. It tries `clang`, then `gcc`, then `cc`, and moves on if a compiler is installed without the sanitizer runtime (this is the case for the `clang` on the machine I develop on, where `gcc` ends up doing the work). It is slower, so use it for development and testing, not for benchmarks. Leak reports are switched off because version 1 never frees memory on purpose (see [limitations](#limitations-and-non-goals)).

## The 30-second taste

```aryan
# No main(), no imports, no semicolons. Top-level code just runs (script mode).

(1 to 20) |> filter(_ % 2 == 0) |> map(_ ^ 2) |> sum |> say      # 1540

temps = [21.5, 30.1, 18.2, 35.0, 27.4]
hot = temps[temps > 25.0]                                       # boolean mask
say hot                                                         # [30.1, 35.0, 27.4]
say temps * 2.0                                                 # [43.0, 60.2, 36.4, 70.0, 54.8]
say "avg {fixed(temps.mean, 2)}, max {temps.max ?? 0.0}"        # avg 26.44, max 35.0

counts = "the cat saw the dog and the bird".split.tally         # ordered {str: int}
say counts                                                      # {"the": 3, "cat": 1, "saw": 1, "dog": 1, "and": 1, "bird": 1}

say Tatted("aryan")                                             # 𝔞𝔯𝔶𝔞𝔫
```

Save it as `taste.aryan` and run `aryan taste.aryan`. I ran this exact file to get the comments above.

## How it is tested

I do not want "it passes my tests" to be the only evidence, so the project has several separate layers, and each one is aimed at a different kind of mistake.

| Layer | What it checks | Size |
|---|---|---|
| `cargo test`: output tests | Compile and run a program, compare stdout exactly. | 22 programs in `tests/cases` |
| `cargo test`: error tests | A bad program must fail with a specific message. | 21 programs in `tests/errors` |
| `cargo test`: examples | Every program in `examples/` and `examples/learn/` must type-check. | 23 programs (12 examples and the 11 lessons) |
| `cargo test`: robustness | Mutate every real program (delete, duplicate, swap, and insert tokens and bytes) and run `aryan check` on each mutant. The compiler may reject a mutant, but it may never panic. | 1,500 mutants per run by default, and I have run 6,000 with `ARYAN_FUZZ_ITERS=6000` with zero compiler panics, plus 32 adversarial programs that I wrote by hand, which all got clean errors |
| `tests/runtime/run.sh` | Unit tests for the C runtime, built under ASan and UBSan with `gcc` (and a plain `clang` build here). | 575 tests |
| Sanitizer CI | The runtime unit tests under ASan and UBSan, every `tests/cases` program compiled with `--safe` (`ARYAN_TEST_SAFE=1`), and a longer robustness run of 8,000 mutants. | every push, in its own CI job |
| `tests/fuzz/fuzz.py` | A differential fuzzer: it generates random well-typed programs, computes the expected output with a Python oracle, and compares stdout with the compiled program. | 2,800 random programs so far, 0 mismatches (details below), and a CI job runs it on every push. See [tests/fuzz/README.md](tests/fuzz/README.md) |

Two other things found bugs too. Writing the formal specification in [docs/semantics.md](docs/semantics.md) turned up 9 real compiler bugs, because stating a rule precisely made me test it, and one of them was a heap overflow in `range`. The differential fuzzer ran 2,800 random programs (seeds 1 to 4 at 500 each and seed 11 at 400 in normal mode, seed 7 at 300 and seed 12 at 100 under `--safe`) and found 0 mismatches against the Python oracle. It found no compiler bugs, only bugs in its own oracle, which I fixed, so I do not read that as proof that the compiler is correct, only as one more layer that did not catch anything. The runtime unit tests and the sanitizers caught real bugs, including a signed overflow in `random_int` and a `parse_int` that turned `"18446744073709551624"` into `4`. Each one is written up in [docs/bugs-found.md](docs/bugs-found.md).

The 1.2 plain-English layer is covered by the same layers. `tests/cases/beginner.aryan` runs a program written only in the plain style, the error tests check the new messages (for example the one for a variable that disappeared when its block ended), and the lessons are type-checked on every push. Before the release I also re-ran three of the heavier checks on the 1.2 compiler: every `tests/cases` program under `--safe`, 6,000 robustness mutants with zero panics, and a new differential fuzzer run of 300 programs (seed 21) with 0 failures. The 2,800-program total above is from 1.1 and I have not added the 300 to it.

## Benchmarks

The programs are in [`bench/`](bench) and the numbers are the best of 3 runs on my development machine. Aryan was built with `aryan build` (so `clang -O2`), Rust with `rustc -C opt-level=3`, and Python is plain CPython 3. Run `bench/run.sh` to get your own numbers.

| Benchmark | Aryan | Rust | Python |
|---|---|---|---|
| `fib(40)`, naive recursion | **0.23 s** | 0.32 s | 11.1 s |
| primes below 5,000,000, trial division | **1.20 s** | 1.25 s | not measured |
| 2M-float pipeline: map, filter, sum, mean, sort | 0.19 s | **0.09 s** | 1.17 s |

Aryan matches Rust on the two tight loops, which is what I expected because both go through LLVM and the C is simple. Aryan loses the data pipeline by about 2x. Rust fuses an iterator chain into one loop, while Aryan builds a new list for every step of `map` and `filter`, so it pays for the allocation and the extra passes over memory. It is still about 6x faster than Python. The sort used to be a larger part of this gap: replacing a generic comparator with a typed merge sort took that benchmark from 0.50 s to 0.19 s.

## Joke builtins

Aryan has a handful of builtins that are real, tested, and mostly unnecessary. The lore is in [docs/jokes.md](docs/jokes.md).

| Builtin | What it does |
|---|---|
| `Tatted()` | Prints `bzzzzzzzt 🖋️` and a random ASCII-art tattoo. Permanent. |
| `Tatted(x)` | Returns `str(x)` in blackletter, so `Tatted("aryan")` is `𝔞𝔯𝔶𝔞𝔫`. |
| `mog(a, b)` | Returns whichever value mogs the other and prints `🗿 X mogs Y` to stderr. Numbers are compared by size, anything else by `aura`. |
| `aura(x)` | A deterministic, scientifically meaningless score from -9999 to 9999. |
| `fr(x)` | Debug-prints `x` to stderr and returns it unchanged. |
| `no_cap(cond, msg)` | An assertion that fails with `🧢 cap detected`. |
| `sus(xs)` | The outliers, meaning values more than 2 standard deviations from the mean. |

## Limitations and non-goals

These are the real limits of version 1.2, and a few of them are things I do not plan to change.

- **Memory is never freed.** Strings and closure environments come from an arena, and list and map buffers are reference counted for copy-on-write but are never released when the count reaches zero. This is fine for scripts and data jobs that run and exit, and it is not fine for a long-running server. Precise reference counting is the largest item on the [roadmap](docs/roadmap.md).
- **A variable made inside a block stays inside it.** If you create `x` inside an `if` or a loop, it is gone when the block ends, so make it before the block and change it inside. This is on purpose (see [docs/design.md](docs/design.md)), and the compiler explains it when you hit it, but it is the first thing most beginners trip over.
- **`say` reads what follows it as its arguments, and only some things can start them.** A name, a number, a string, a list, `yep`, `nope`, `nothing`, or `not` is fine. `say (1 + 2) * 3` is read as `say(1 + 2)` and then fails, and `say -x` and `say {"a": 1}` do not work either. Write `say 3 * (1 + 2)`, `say 0 - x`, or put the value in a variable first. A pipeline has to end with `|> say`, because `say x |> f` is `(say x) |> f`.
- **No generics, enums, `match`, tuples, or modules.** A program is one file, and you cannot write your own generic spell. Builtins are polymorphic, but your own code is not.
- **Lambdas need type annotations outside builtin calls.** `xs.map(_ * 2)` works because the compiler knows the element type, but `f := |x| x + 1` fails and needs `|x: int| x + 1`. Spell parameters always need annotations.
- **Strings index by character, so `s[i]` is O(n).** Strings are UTF-8 and length, indexing, and slicing count characters, which gives correct answers for `"héllo"` at the price of decoding from the start.
- **Integers wrap on overflow.** `9223372036854775807 + 1` is `-9223372036854775808`. I compile with `-fwrapv` so this is defined behaviour, but it is not an error.
- **Deep recursion is a crash, not an error you can catch.** A spell that calls itself forever prints `💥 aryan panic: the program crashed (stack overflow - most likely a spell that calls itself forever)` and exits with status 101. Two caveats: since memory is never freed, a deep recursion that allocates can run out of memory first, and an optimizer can sometimes turn infinite recursion into an infinite loop, which just runs forever.
- **It trusts the C compiler and libc.** A bug in `clang`, `gcc`, or the standard library is outside what Aryan can prevent. See [docs/safety.md](docs/safety.md) for the full list of what is and is not guaranteed.
- **Single-threaded, and no sandbox.** An Aryan program can read and write any file its user can, so do not run untrusted `.aryan` code.
- **Not a goal:** replacing Rust, C, or Python. Aryan is for small programs where being easy to learn, terse, and safe matters more than a library ecosystem.

## Syntax cheat-sheet

| Aryan | Meaning |
|---|---|
| `x = 5` | make a variable that can change |
| `x := 5` or `summon x: int = 5` | a variable that cannot change |
| `x: [int] = []` | a variable with a type (needed for an empty list or map) |
| `x += 1` | change it |
| `say a, b` | print values with spaces between them (also `print`, `shout`) |
| `name = ask "Name? "` | read a line (`""` if there is no input) |
| `fn f(a: int, b: int) -> int { ... }` | function (`spell` works too) |
| `fn sq(x: int) = x * x` | one-line function |
| `return v` | return (`yeet` works too) |
| `if c: ...` then `else if d: ...` then `else: ...` | decisions, with a colon and indented lines, or one line, or `{ }` |
| `if x = 5`, `if x is 5`, `if x is not 5` | inside a condition `=` means equals |
| `c ? a : b` | ternary |
| `while cond: ...` | loop while true |
| `for i in 1 to 10: ...` | range loop, both ends included (`0..10` leaves out the 10) |
| `for i, x in xs:` and `for k, v in m:` | loop with index or key |
| `repeat 3 times: ...` | do something a fixed number of times |
| `break` and `continue` | leave the loop, next round |
| `true` and `false` | booleans (printed as `yep` and `nope`) |
| `and` `or` `not` | logic |
| `critter Pos { x: int, y: int }` | struct, built with `Pos { x: 1, y: 2 }` |
| `[1, 2, 3]` and `{"a": 1}` | list and ordered map |
| `?int` and `nothing` | optional |
| `!int` and `oops "msg"` | result and failure |
| `try x` and `x ?? 0` | propagate and fallback |
| `peek v = x { } otherwise e { }` | branch on a `?T` or `!T` |
| `\|x: int\| x * 2` and `_ * 2` | lambda and placeholder lambda |
| `xs \|> f(b)` | pipeline, same as `f(xs, b)` |
| `xs.f(y)` | method-style call, same as `f(xs, y)` |
| `"hi {name}"` | string interpolation |
| `a ^ b` and `a ++ b` | power and concatenation |
| `xs[1..3]`, `xs[-1]`, `xs[xs > 3]` | slice, negative index, boolean mask |

The playful keywords (`perhaps`, `otherwise`, `spin`, `chant`, `bail`, `skip`, `yeet`, `spell`, `yep`, `nope`, `brew`) are still accepted everywhere. `brew n = 0` is the old way to say a changeable variable.

## Repo layout

```
src/              the compiler (Rust)
  lexer.rs  parser.rs  ast.rs  types.rs  error.rs  repl.rs  main.rs
  codegen/        mod.rs  expr.rs  builtins.rs  repr.rs
  runtime/        the C runtime: core list map text data io jokes (.c)
tests/
  cases/          programs with expected output (NAME.aryan and NAME.out)
  errors/         programs that must fail to compile with a given message
  runtime/        C unit tests for the runtime (run.sh, test_runtime.c)
  fuzz/           the differential fuzzer
  robustness.rs   mutation fuzzing of the compiler
  run.rs          harness for cases, errors, and examples
examples/         sample .aryan programs
  learn/          one program per lesson in docs/learn.md
bench/            benchmark programs in Aryan, Rust, and Python
editors/          VS Code and Vim syntax files
docs/             learn, guide, stdlib, jokes, internals, design, safety, bugs-found, roadmap, semantics
```

## Documentation

- [Learn Aryan in a day](docs/learn.md): 11 lessons for a first-time programmer
- [Language guide](docs/guide.md): a tour with runnable examples
- [Standard library](docs/stdlib.md): every builtin with its signature
- [Joke builtins](docs/jokes.md): the lore
- [Formal semantics](docs/semantics.md): the grammar and typing rules
- [Compiler internals](docs/internals.md): how a `.aryan` file becomes a binary
- [Design decisions](docs/design.md): why it is built this way, and what I would change
- [Safety and threat model](docs/safety.md): what safe Aryan code cannot do, and what it can
- [Bugs found by testing](docs/bugs-found.md): every real bug the tooling caught
- [Roadmap](docs/roadmap.md): what comes next, in order

## Contributing

Bug reports, new builtins, docs fixes, and strange test programs are all welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and read the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security problem, follow [SECURITY.md](SECURITY.md). Release notes are in [CHANGELOG.md](CHANGELOG.md).

## License

MIT. Copyright (c) 2026 Aryan. See [LICENSE](LICENSE).
