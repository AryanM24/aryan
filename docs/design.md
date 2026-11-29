# Design Decisions

This page explains why Aryan is built the way it is. Each section is a decision, the alternatives I looked at, what the decision costs, and where I think I got it wrong or only half right. The mechanics are in [internals.md](internals.md), the rules are in [semantics.md](semantics.md), and the safety consequences are in [safety.md](safety.md).

## Compiling to C instead of LLVM

The first decision was what the compiler should output. I considered three options: an interpreter, LLVM IR (through the `inkwell` or `llvm-sys` crates), and C.

An interpreter would have been the quickest to write, but it would have made the performance claim impossible, and the whole project is partly an experiment in whether a small language can be as fast as Rust. LLVM would have given me the best optimizer and the most control, but it brings a large dependency that has to be installed and version-matched, and an IR that is much harder to read when something goes wrong. C sits in the middle. It is portable, `clang` and `gcc` are on almost every machine, and both of them run LLVM or GCC's optimizer on my output for free.

The deciding factor was that I could read the result. When a program printed the wrong thing, I could run `aryan emit`, open the C, and see the exact line where my compiler had made a bad decision. That is why the README can show the generated code for `average` and why the internals page can quote real output. It also let me write the runtime (lists, maps, strings, CSV) in plain C and paste it into every program, so a compiled Aryan program is one file with no dependencies beyond libc and libm.

The costs are real, and they are the reason this project has a safety document at all.

- **C is full of undefined behaviour.** An LLVM backend would have had its own rules, but C gives you signed overflow, null pointers, out-of-bounds access, and `memcpy(dst, NULL, 0)` as things the optimizer is allowed to assume never happen. I have to generate code that never triggers them, and the bugs I found in the runtime were exactly of this kind ([bugs-found.md](bugs-found.md)). I handle it with `-fwrapv`, checked helpers for division, indexing, and powers, and a test suite that runs under sanitizers.
- **A C compiler is a runtime dependency.** You cannot run an Aryan program without `clang`, `gcc`, or `cc` installed, and the C compile adds roughly a tenth of a second to every run (131 ms for a small program on my machine). `aryan check` skips it, and the REPL pays it on every line.
- **I use GNU extensions.** `try` and `??` are emitted as statement expressions (`({ ... })`), which both clang and gcc support but standard C does not. I decided that targeting two common compilers was worth the simpler code generator.
- **Generated C is compiled with `-w`.** The warnings are off, because a generated program has a lot of harmless ones. The consequence is that a code generation mistake that a warning would have caught goes through silently, and I rely on the tests instead.

If I were starting again with more time, I would still choose C for the first version. I would plan the move to an IR of my own earlier, for the reason in the last section.

## Value semantics and copy-on-write instead of a borrow checker or a GC

Every language has to say what happens when you write `b := a` and then change `a`. There are three answers that I seriously considered.

1. **Share and let the programmer be careful** (Python, JavaScript). This gives aliasing bugs, where changing one name changes another, and it needs a garbage collector to know when memory is dead.
2. **Track ownership in the type system** (Rust). This gives the best performance and memory safety without a collector, but a borrow checker is a lot of language to learn and a lot of compiler to write, and for a data script it is more ceremony than the problem deserves.
3. **Make everything a value** (Swift, Hylo, and the Koka papers on Perceus). Assignment behaves as a copy, so no two names can observe each other, and the implementation avoids the real copy with reference counts.

I chose the third. A list or map is a buffer with a reference count. Assigning one bumps the count, and a mutation checks the count and copies the buffer first if anyone else holds it. The visible result is that Aryan programs are free of aliasing bugs, a spell cannot change its caller's list by accident, and a loop that appends to a list it owns never copies at all. There is no borrow checker, no lifetimes, and no garbage collector.

This design also gave me a safety argument for free. Since two names never share a mutable buffer, a mutation cannot invalidate a pointer that someone else holds, and the C code that does the mutation is the same few functions (`ar_list_unique` and `ar_map_unique`) every time.

What it costs:

- **Memory is never freed in version 1.** I had the reference counts but not the "drop" half, which is a separate and harder piece of work (inserting a decrement at the right place for every value, including values inside other values). I decided to ship with the arena and leak on purpose, and document it, instead of shipping a half-correct freeing scheme. For short-lived programs this is fast and it removes use-after-free completely, but it means a long-running program grows. Precise reference counting is the first item on the [roadmap](roadmap.md).
- **Intermediate lists are real.** `xs.map(f).filter(g).sum` builds two lists that Rust's iterator chain would fuse into one loop. This is the reason Aryan loses the data pipeline benchmark to Rust by about 2x (0.19 s against 0.09 s).
- **Retain placement is a heuristic.** The compiler retains a value when it is read from a "place" and not when it is a fresh result (`is_place` in `expr.rs`). That is correct and avoids most extra copies, but it is a rule I wrote by hand and not something derived from a general analysis, and a mistake in it would show up as either a needless copy or, worse, a missed retain. The sanitizer runs are my evidence that it holds.

## No `null`, and errors as values

Tony Hoare called null references his billion-dollar mistake, and in C a null pointer is the most common way for a program to crash or to be exploited. Since I was generating C, I had a direct way to avoid it: the compiler never creates a pointer that can be null and later dereferences it. An absent value is an `opt_int` or `opt_str` struct, which is a flag beside a value, and the language forces you to look at the flag.

Errors follow the same idea. Exceptions need a way to unwind the stack, and C does not have one that I wanted to depend on (`setjmp` and `longjmp` skip over cleanup code, and they interact badly with an optimizer). A `!T` is an ordinary struct with an `ok` flag, a value, and a message. `try` is a check plus an early `return`, which is the same thing a careful C programmer would write by hand, and the compiler writes it every time. There are two further rules that make it work in practice: a spell that returns a `!T` cannot be called as a statement that discards the result, and `oops` only exists inside a spell whose type allows failure.

The cost is verbosity at the edges. Every file read has to be handled, and a deeply nested call chain has `try` on each level. I think that is the right trade for the programs I want to write, and `??` and `peek` keep the common cases short. What I did not do is give errors a type beyond a message string. A `!T` carries text and nothing else, which is easy to use and easy to print, but it means a caller cannot branch on the kind of failure without comparing strings. A proper error type would need enums, which are on the roadmap.

## Wolfram-style terseness

The surface of the language comes from wanting a data script to fit on a screen.

- **Placeholders (`_`)** turn `xs.map(|x: int| x * 2)` into `xs.map(_ * 2)`. The parser rewrites a `_` inside a call argument into a lambda, so the type checker never sees them. This saved more characters than any other feature.
- **Pipelines (`|>`)** let you read a chain of operations in the order they happen. They are also pure syntax: `a |> f(b)` is `f(a, b)` before type checking starts.
- **Listable math** means `sqrt`, `abs`, and the arithmetic operators apply over lists, and a comparison gives a `[bool]` mask that can index a list. I took this from NumPy and Wolfram Language, because it removes most loops from numerical code. The cost is that `xs + ys` can panic on mismatched lengths, and I made that a loud runtime panic and not a silent truncation.
- **Script mode** means a file can be statements with no `main`. The compiler wraps the statements in a spell that returns `!`, which also gives `try` a place to work at the top of a program.
- **Method-style calls** (`xs.sum`) are pure syntax too. Every builtin and every spell can be called either way, which keeps the standard library flat and avoids a class system I did not want.

The tension is that terse code is also easy to get wrong. I made two choices to keep the terseness honest: there is no implicit conversion between `int` and `float`, and a lambda stored in a variable needs its parameter types written out. The second one is a limit of my type checker (it infers forward, one pass, with no unification), and I would like to remove it.

## The playful keywords

`spell`, `chant`, `brew`, `yeet`, `perhaps`, `peek`, and `critter` are a joke, and I decided to keep it. The reasons are practical as well as silly. A distinct vocabulary makes Aryan programs recognizable at a glance, a new reader has to look up each word once and then it sticks, and the compiler can turn a habit from another language into a helpful message (`fn` gives "use `spell`", and `return` gives "use `yeet`") without ever guessing the wrong meaning.

I also set a limit. The keywords are a small fixed set, they map one to one onto ordinary constructs, and the errors are written to be clear. The joke builtins live in the library (`Tatted`, `mog`, `aura`) and not in the grammar, so they do not change how the language is parsed or typed. I removed `npc`, `delulu`, and `rizz` in 1.1 because I did not like them, which is a design decision too: the joke list should stay short enough that each one still earns its place.

## What I learned and would do differently

**Test the runtime on its own, earlier.** The first fourteen bugs on the [bugs-found](bugs-found.md) page were in the C runtime, and the compiler tests could not have caught most of them, because the compiler never generates the weird inputs (a range from `INT64_MIN` to `INT64_MAX`, a string that is a lone `_`). The 575 unit tests, run under ASan and UBSan, are what found them. If I did it again, I would write the runtime tests at the same time as each runtime function.

**Keep the type checker and the code generator apart.** Checking and emitting in one pass kept the compiler small and made `aryan check` agree with `aryan build` by construction. It also means there is no typed intermediate form to optimize, analyze, or run a freeing pass on. Perceus-style reference counting needs exactly that kind of whole-function view, so adding memory freeing means building the IR I skipped.

**Do not erase element types at the C level.** Lists carry an element size (`esz`) and a retain callback, and generic code is written against `void *`. That kept the runtime small, but it is why the fast paths for sorting had to be written separately for `int64_t` and `double`, and it is where the memory-safety risk concentrates, because the compiler (not the C type system) is the only thing that keeps the sizes consistent. Generating a typed C struct per list type would let the C compiler check my work.

**Say what you do not do.** Writing the limitations section of the README and the "not guaranteed" part of [safety.md](safety.md) taught me more than most of the code did. It forced me to test claims that I had only believed. One of them failed: the float to int cast was undefined behaviour in C for a `nan` or an out-of-range value, even though the rest of the arithmetic was covered. It is checked now, and the fix is in the bugs log.

**Start with a smaller promise.** "Compiles to fast native code" is a promise I can measure, and so are the benchmarks. "Safe" is a promise I can only support with evidence, and the evidence comes in layers: unit tests, sanitizers, mutation fuzzing, and now a differential fuzzer. None of them proves anything on its own, and I would rather list what each one covers than say the language is safe.
