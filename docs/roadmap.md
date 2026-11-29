# Roadmap

Aryan 1.2 is small on purpose. This page lists what it does not do, and then what I plan to build, in the order I plan to build it. None of it has a date. The order matters more than the schedule, because each step makes the next one easier or safer.

## Known limits of 1.2

- **Memory is never freed.** Strings and closure environments live in an arena until the process exits, and list and map buffers are not released when their reference count reaches zero. This is fine for scripts and data jobs, and it is wrong for a program that runs for days. See [internals](internals.md#memory-never-freed-in-version-1).
- **No generics.** Builtins are polymorphic, but you cannot write your own generic spell or critter.
- **No enums or `match`.** Optionals, results, and critters cover a lot, but a sum type with payloads is missing, and so is a real error type for `!T` (it only carries a message).
- **No tuples.** Use critters or lists.
- **No modules or imports.** A program is one file.
- **Map keys are `int` or `str` only.**
- **Lambdas that are stored in a variable need type annotations.** The checker infers forward and has no unification.
- **No language server and no formatter.** There is a REPL, `aryan check`, and syntax files for VS Code and Vim.
- **No JSON parsing.** `to_json` exists and reading JSON does not.
- **Single-threaded.**
- **Integer overflow wraps** and does not trap.
- **Deep recursion is only a crash handler.** A runaway spell prints a panic and exits with status 101, but there is no recursion limit you can catch, and an optimizer can turn infinite recursion into an infinite loop.
- **A C compiler is needed at compile time.**
- **`say` without brackets cannot start with `(`, `-`, or `{`.** `say (1 + 2) * 3` is read as `say(1 + 2)` and then multiplied, which fails, and a pipeline has to end with `|> say`. See [internals](internals.md#the-plain-english-layer) for why.
- **`=` means equals inside a condition and assignment everywhere else.** This is deliberate (see [design](design.md#-means-equals-inside-a-condition)), but `ok = n = 1` is an error and the message could be better.
- **Colon blocks have no indentation errors of their own.** A badly indented block turns into a different error further down.
- **Two keyword styles.** Both always work, and nothing stops a file from mixing them.

## Planned, in order

### 1. Rough edges of the beginner syntax

These are small and I want to do them first, because the whole point of 1.2 is that a first-time programmer should not get stuck. Let `say` start with `(`, `-`, or `{` when that is unambiguous, and let `say x |> f` work as a pipeline. Write a better message when `=` appears where a comparison belongs outside a condition. Report an indentation error as an indentation error. And write a formatter that can rewrite a file into either keyword style, so that a project can pick one and stop mixing them.

### 2. Freeing memory with Perceus-style reference counting

The reference counts already exist for copy-on-write, so the missing piece is the half that decrements them in the right places. The plan follows Koka's Perceus: insert a precise drop where a value dies, free a buffer when its count reaches zero, and reuse the memory of a unique value in place so that `map` over an unshared list can write back into the same buffer. The goal is that a program can run forever without growing, with no garbage collector and no borrow checker.

This is the item that needs the most care, because "nothing is ever freed" is also my strongest safety argument today (no use-after-free is possible). Once things are freed, that claim has to be earned again with the sanitizer suite, the differential fuzzer, and probably a typed intermediate form instead of the current single pass. It also removes the need to hide leak reports in `--safe`.

### 3. Generics

User-defined generic spells and critters, so that you can write your own `Stack[T]` or a `map`-like helper with the same ergonomics as the builtins. This also lets me remove most of the `esz` and `void *` plumbing in the runtime, by generating one typed C struct per list type.

### 4. Enums and `match`

Sum types with payloads and exhaustive pattern matching, in the same terse style as the rest of the language. They would also give `!T` a real error type, so a caller can branch on the kind of failure and not on a message string.

### 5. Tuples

Lightweight anonymous groups of values, with destructuring in bindings and in `chant` loops.

### 6. Modules and imports

Multi-file programs, and a way to share spells and critters.

### 7. Coverage-guided fuzzing with libFuzzer

The robustness test mutates programs blindly, and the differential fuzzer generates programs from a grammar. Neither one knows which parts of the compiler it has reached. A libFuzzer target for the lexer and parser (and later for the type checker) would use coverage to steer inputs toward new code, which is how the nastiest inputs usually get found.

### 8. Testing the C backend like a C compiler

Csmith and YARPGen generate random C programs to find compiler bugs. Aryan's generated C is a much smaller language than that, but the same idea applies to the code generator: generate random well-typed Aryan programs, compile them with `clang` and `gcc` at different optimization levels and with the sanitizers on, and flag any disagreement. The differential fuzzer in `tests/fuzz/` is the start of this, and the goal is to run it at a scale where it finds bugs that I would not think to write tests for.

### 9. Language server (LSP)

Diagnostics, hover types, and go-to-definition, so that editors give you more than syntax highlighting. The compiler already produces errors with line and column, so the diagnostics part is mostly plumbing.

### 10. A WebAssembly playground

Run the compiler in the browser and show the output next to the generated C. The clang route does not work in a browser, so this needs either a WASM build of a C compiler or a second backend. I like the idea mostly because it would let someone try Aryan without installing anything.

### 11. JSON parsing

A `parse_json` that returns a typed value, to go with `to_json`. It depends on enums, because JSON is a sum type.

### 12. Parallel map

A `pmap` that spreads work across cores. Value semantics make this safe in principle, because nothing is shared and so nothing can race, but it needs an allocator and a reference count that are safe across threads first.

### 13. More statistics and dataframes

Correlation, regression, rolling windows, joins, a column-oriented table type, and richer `group_by` aggregations, built on the CSV and `table` support that exists today.

## How to influence this

Open an issue with the feature request template, or send a pull request. A small, well-tested piece is the easiest thing for me to merge, and the guidance is in [CONTRIBUTING.md](../CONTRIBUTING.md).
