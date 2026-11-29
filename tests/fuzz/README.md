# Differential fuzzer

Differential fuzzing means running the same input through two independent implementations and checking that they agree. Here the two sides are the Aryan compiler (which turns a program into C and runs it) and a small Python model of what Aryan is supposed to do. The fuzzer makes lots of random programs, so it finds odd corner cases that nobody would think to write a test for, like integer overflow inside a vectorized multiply or a negative slice bound.

## Running it

Build the compiler first (`cargo build --release`), then from the repo root:

```
python3 tests/fuzz/fuzz.py --iters 500 --seed 1
```

Options:

- `--iters N` number of programs to generate (default 100)
- `--seed S` base seed (default 1). The same seed always makes the same programs.
- `--aryan PATH` compiler binary (default `target/release/aryan`)
- `--safe` run programs with `aryan run --safe`
- `--keep` save every generated program to `tests/fuzz/failures/`, not only the failing ones
- `--jobs N` how many programs to compile in parallel (default 4)
- `--no-reduce` skip the minimizing step
- `--start K` begin at iteration K, so you can replay a single program
- `--print K` print program K and its expected output without running the compiler

It needs only python3 and the standard library. The exit code is nonzero if any program failed.

## What happens on a failure

A failure is a compile error, a crash or panic, a timeout, or stdout that differs from the oracle. The program is written to `tests/fuzz/failures/` as `sSEED_iN.aryan`, along with `.expected` and `.actual` files. That folder is ignored by git.

Then the reducer runs. It deletes one top-level statement at a time, asks the oracle for the new expected output, and keeps the deletion if the program still fails in the same way. It repeats until nothing more can be removed and writes `sSEED_iN.min.aryan` and `.min.expected`.

## How the oracle works

The generator does not build text and then guess the answer. Every expression is made as a pair: the Aryan source and a Python function that computes its value from the current variables. Every statement is a chunk with its source and a Python function that updates the variables and returns the lines it prints. The expected output is just those functions run in order.

The Python side models the Aryan rules that are easy to get wrong:

- ints are 64 bit and wrap on overflow
- `/` and `%` truncate toward zero like C, and the generator never divides by zero (or does `MIN / -1`)
- list values are copies, so `brew b = a` then `b.push(1)` must leave `a` alone
- slices clamp like Python, negative indexes count from the end
- maps keep insertion order
- output uses `yep`/`nope`, `[1, 2, 3]` lists and quoted strings inside containers

Since the chunks re-run from scratch, the reducer can drop a statement and get a correct new expected output. If dropping a statement would make the oracle itself hit a bad index or a missing variable, that candidate is skipped.

The programs cover ints, comparisons, `and`/`or`/`not`, ternaries, `brew` variables, `spin` and `chant` loops with `skip` and `bail`, list literals, indexing, slices, `++`, `push`, `map`/`filter`/`reduce` with lambdas and `_` placeholders, sorting and other list builtins, vectorized math, masks, ranges, string interpolation, spells, and string-keyed or int-keyed counting maps. Floats are left out because the oracle only models ints.
