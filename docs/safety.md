# Safety and Threat Model

This page says what Aryan protects you from, what it does not, and how I test each claim. I wrote it as a list of specific statements that you can try to break, because "safe" without a definition does not mean anything. If you break one of them, that is a bug and I want the report (see the end of this page).

## The short version

If you write Aryan code and compile it with the normal compiler, then the program should not be able to read or write outside a buffer, dereference a null pointer, hit signed-integer overflow as undefined behaviour, use freed memory, or turn its own input into a format string. These are the properties that C and C++ programs lose most often, and Aryan gets them from design decisions and a runtime that is tested under sanitizers, not from a proof. The things it does not protect you from are listed in [what is not guaranteed](#what-is-not-guaranteed), and the two that matter most are running out of memory and trusting the C compiler. The float to int cast, which used to be a hole in the integer rules, is now checked (see below).

## Threat model

I think about three kinds of attacker.

1. **Hostile input to a correct program.** You wrote an Aryan program that reads a file, a CSV, command-line arguments, an environment variable, or standard input, and someone else controls those bytes. The question is whether they can make your program corrupt memory or run their code. The aim is that they cannot, and the worst they can do is make the program panic, fail with an error value, or use a lot of memory.
2. **Hostile source code.** Someone gives you a `.aryan` file to compile. This is a different question, and the answer is mostly "do not run it". An Aryan program can read and write any file its user can, read the environment, and exit with any status. Aryan is not a sandbox. `aryan check` is safe to run on untrusted code because it only parses and type-checks, and the robustness fuzzer exists to make sure that stays true (the compiler must never panic on any input).
3. **A bug in Aryan itself.** The compiler or the C runtime might do something wrong with correct input. This is the one I spend the most effort on, since it is the only kind I can actually fix, and it is why the testing section below is long.

## What safe Aryan code cannot do

By "safe" I mean ordinary Aryan code. The language has no `unsafe` block, no pointers, and no foreign function interface, so all Aryan code is in this category.

### Read or write out of bounds

Every list index goes through `ar_idx`, which allows negative indexes (counting from the end) and otherwise panics with the line number if the index is not in `0..len`. The same is true of string indexing, and of `xs[mask]` (the mask length must equal the list length). Element-wise math between two lists panics if the lengths differ. Slices clamp to the valid range instead of failing, which is slower to reason about but cannot go out of bounds. Maps are looked up by key and return a `?V`, never a raw pointer.

```
💥 aryan panic (line 2): index 10 is out of bounds (length is 3) - use get(xs, i) for a safe `?T`
```

Every list and map allocation size is checked for overflow (`ar_size`), and a request that is too big exits with status 102 and `aryan: that's too big to fit in memory`. The runtime functions underneath, such as `ar_range`, `ar_list_chunk`, `ar_copy_buf`, and the UTF-8 decoder, check their sizes too. Several of them did not at first, and a heap overflow in `range(0, 2305843009213693952)` was one of them (see [bugs-found.md](bugs-found.md)).

### Dereference null

There is no `null`. A value that might be missing is a `?T`, which is a struct with a `has` flag next to the value, and the compiler makes you handle both cases with `??`, `peek`, or `try`. A failure is a `!T`, a struct with an `ok` flag, and the compiler refuses a program that ignores one. No generated type contains a pointer that can be null and is then dereferenced without a check.

### Hit integer undefined behaviour

In C, signed integer overflow is undefined behaviour, and a compiler is allowed to assume it never happens. Aryan avoids this in three ways:

- Every program is compiled with `-fwrapv`, so overflow in `+`, `-`, and `*` is defined to wrap. `9223372036854775807 + 1` is `-9223372036854775808`, and I consider it a limitation that it does not trap (see the [README](../README.md#limitations-and-non-goals)).
- Division and remainder go through `ar_div` and `ar_mod`. A zero divisor panics with "divided by zero" or "modulo by zero", and a divisor of `-1` is handled separately, so `INT64_MIN / -1` returns `INT64_MIN` instead of trapping.
- `^` on integers goes through `ar_ipow`, which panics on a negative exponent and multiplies as `uint64_t`, so overflow is defined.

Float to int conversion was the one place where I knew about undefined behaviour. `to_int`, `floor`, `ceil`, and `round` used a plain C cast, and in C a cast of a `nan` or an out-of-range double is undefined. They now go through `ar_f2i`, which checks the range and panics, for example `💥 aryan panic (line 1): can't turn nan into an int (it doesn't fit in 64 bits)` with exit status 101. `--safe` also turns on `-fsanitize=float-cast-overflow`, which UBSan does not include by default.

### Turn user text into a format string

A classic C bug is passing attacker-controlled text as the first argument of `printf`. The runtime never does that. Every call to `printf`, `fprintf`, `snprintf`, and `vfprintf` in `src/runtime/` uses a string literal for the format, and user text only ever appears as a `%.*s` argument with an explicit length. This is also why `shout("100%")` and `shout("{x}%s")` print exactly what you wrote. You can check it yourself with `grep -n printf src/runtime/*.c`.

The compiler has a matching rule for the source side. String literals from a `.aryan` file are emitted into C as escaped literals (quotes, backslashes, `?`, and every non-printable byte are escaped, and the length is passed separately), and every variable gets a numbered name like `x_13`, so source text cannot become C code or collide with a C keyword.

### Use freed memory

Nothing is ever freed in version 1. Strings and closure environments come from an arena that lives until exit, and list and map buffers are reference counted for copy-on-write but are not released when the count reaches zero. A use-after-free needs a free, so there is none, and the same goes for a double free. This is a deliberate trade: I accept the memory growth (see below) in return for removing the bug class. When I add precise freeing (see the [roadmap](roadmap.md)), this is the claim I will have to re-earn, and the sanitizer suite and the differential fuzzer are what I plan to use to do it.

Copy-on-write is the other half of the story. A mutation on a buffer with more than one owner first makes a private copy, so two names for the same list can never observe each other changing. That removes aliasing bugs, which in C often turn into memory errors.

### Read uninitialized memory

Every variable must be initialized when it is created (`x = ...`, `x := ...`, `brew x = ...`), and list and map buffers are filled before they are exposed. Where the runtime allocates a buffer and fills it in a loop, the unit tests run under AddressSanitizer so that a read past the filled part would be caught, but MemorySanitizer, the tool that detects uninitialized reads directly, is not part of the suite yet. This is the weakest of the claims on this page.

## What is not guaranteed

I want this section to be as easy to find as the one above it.

- **Memory exhaustion.** Because nothing is freed, a program that keeps building new lists or strings will use more and more memory. When `malloc` fails, the runtime prints `aryan: out of memory` and exits with status 102, so you get a clean failure and not a corrupted heap, but it is still a denial of service. A program that handles untrusted input should bound that input. For example, `"ab".repeat(n)` with a very large `n` will exhaust memory on purpose.
- **Stack overflow.** Deep recursion is caught by a signal handler on an alternate stack, and the program prints `💥 aryan panic: the program crashed (stack overflow - most likely a spell that calls itself forever)` and exits with status 101. Under `--safe`, AddressSanitizer reports it instead. Two honest caveats: since memory is never freed, a deep recursion that allocates can run out of memory before it runs out of stack, and an optimizer can turn some infinite recursion into an infinite loop, which just runs forever. A crash handler is a safety net and not a proof that the C stack is never misused, so I do not count this as a guarantee.
- **The C compiler and the C library.** Aryan generates C and trusts `clang` or `gcc` to compile it correctly, and trusts `libc` and `libm` to behave as documented. A compiler bug that miscompiles valid C, or a bug in `fopen` or `snprintf`, is outside what Aryan can prevent. The differential fuzzer is meant to catch miscompilations in practice, and the fact that I test with two different C compilers helps, but it is not a guarantee.
- **Inputs are untrusted.** The type system tells you a file's contents are a `str`. It does not tell you that they are well formed. File contents, `args()`, `env(name)`, and `input()` can be anything, and a path you build from user input can point anywhere, so validate before you use them. `parse_int` and `parse_float` return a result for this reason, and they reject overflow, empty input, a lone `_`, the words `nan` and `inf`, hex floats, and embedded NUL bytes.
- **No sandboxing.** An Aryan program has all of its user's permissions. It can read, write, and delete files, read the environment, sleep, and exit. If you do not trust a `.aryan` file, do not run it.
- **No timing or side-channel properties.** Comparisons are not constant-time, and the random generator is not cryptographically secure. Do not use `random`, `random_int`, `cook`, or `aura` for secrets.
- **Integer overflow wraps silently.** This is defined behaviour, but it can still produce a wrong answer, and a wrong answer in a size calculation is a security bug in many languages. Aryan has no checked arithmetic mode yet.
- **Floating point is IEEE 754 double.** `nan` and infinities can appear from arithmetic like `0.0 / 0.0` and they propagate normally.
- **Threads.** There are none, so there are no data races.

## How each claim is tested

| Claim | Test | Where |
|---|---|---|
| Runtime functions have no memory errors or undefined behaviour | 575 unit tests, built with AddressSanitizer and UndefinedBehaviorSanitizer (`-fsanitize=address,undefined`) under `gcc`, and plain under `clang -O1 -g` and `-O2` | `tests/runtime/run.sh`, `tests/runtime/test_runtime.c` |
| Generated programs have no memory errors or undefined behaviour | Every `tests/cases` program is compiled with `--safe` (set `ARYAN_TEST_SAFE=1`), which builds the generated C with the sanitizers and `-fno-sanitize-recover=all` | `tests/run.rs`, CI |
| The compiler never panics on any input | Every real program is mutated thousands of times (tokens and bytes deleted, duplicated, swapped, and inserted) and `aryan check` must not crash. 6,000 mutants ran clean. | `tests/robustness.rs` |
| Compiler errors are the ones I promised | 21 programs that must fail with a given message | `tests/errors/` |
| Compiled programs compute the right answers | 23 programs with exact expected output, and a differential fuzzer that generates random well-typed programs, runs them through a Python oracle, and compares stdout with the compiled result | `tests/cases/`, `tests/fuzz/fuzz.py` |

Some honest notes on these. The sanitizer runs only see the paths the tests exercise, so they show the presence of bugs and not their absence. The unit tests and sanitizers found 13 real runtime bugs (and one slow sort), and writing the formal spec found 9 compiler bugs, which tells me the code was not safe before I looked and I cannot claim there are none left. The differential fuzzer ran 2,800 random programs with 0 mismatches against its Python oracle. It found no compiler bugs, only bugs in its own oracle, so it has not yet shown that it can find a real bug, and I count it as a layer that is still earning trust. Robustness fuzzing ran 6,000 mangled programs with zero compiler panics, and 32 hand-written adversarial programs all got clean errors.

The `clang` on my development machine has no sanitizer runtime installed, so locally the sanitized runs use `gcc`, and `clang` runs the same tests without sanitizers. The `--safe` flag handles this by trying `clang`, then `gcc`, then `cc`, and CI runs the suite that way on every push.

### What changed for safety in 1.2

Version 1.2 added a plain-English surface (colon blocks, `say` without brackets, `x = 5`, and so on), described in [design.md](design.md#a-plain-english-layer-and-why-both-stay). I do not think it weakens any claim on this page, for three reasons. The new keywords are aliases that become the same tokens as the old ones, so they go through exactly the same type checker. `ask` is built on the same `ar_input` function that `input()` uses, so it has the same bounds behaviour. And the block-scope rule makes the compiler stricter, not looser: a name that was created inside a block cannot be read after the block, so there is no way to read a variable that was never set.

That is an argument, not a measurement, so I re-ran the checks that exist. All 575 runtime unit tests pass, every program in `tests/cases` passes under `--safe`, a robustness run of 6,000 mutants had no compiler panics, and a differential fuzzer run of 300 random programs (seed 21) had 0 mismatches. The fuzzer generates programs in the original style, so it does not exercise the new syntax directly.

## Running your own program with the checks on

```sh
aryan run --safe my_program.aryan
```

Use `--safe` while developing, and in tests of anything that handles outside data. It is slower than a normal build, so benchmark without it. If you find a program that is clean in a normal build and crashes under `--safe`, send it to me, because it is exactly the kind of bug this page is about.

## Reporting a vulnerability

Please open a private security advisory on GitHub (the "Report a vulnerability" button on the Security tab of [AryanM24/aryan](https://github.com/AryanM24/aryan/security)). Include the smallest `.aryan` program that shows the problem, the output, the C compiler and version, and whether it also happens under `--safe`. I will reply, fix it, add a test, and credit you in [bugs-found.md](bugs-found.md) if you want. The short policy is in [SECURITY.md](../SECURITY.md).
