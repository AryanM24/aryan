# Roadmap

Aryan 1.0 is deliberately small and honest. This page lists what it does not do yet and where it is heading. Nothing here is a promise with a date; it is a direction.

## Known limits of v1

- **Memory is never freed.** Strings live in an arena until exit, and list and map buffers are not released when their reference count hits zero. Fine for scripts, data jobs, and benchmarks; not fine for a server that runs for weeks. See [internals](internals.md#memory-never-freed-in-v1).
- **No generics.** Builtins are polymorphic, but you cannot write your own generic spells or critters yet.
- **No enums or `match`.** Optionals, results, and critters cover a lot, but sum types are missing.
- **No tuples.** Use critters or lists.
- **No modules or imports.** A program is one file.
- **Map keys are `int` or `str` only.**
- **No REPL**, no language server, no formatter. Use `aryan -e` and `aryan check` for fast loops.
- **No JSON parsing.** `to_json` exists; reading JSON does not.
- **Single-threaded.** No concurrency primitives.
- **Integer overflow wraps** instead of trapping.
- **Needs a C compiler** (`clang` or `gcc`) at compile time.

## Planned, roughly in order

### 1. Freeing memory (Perceus-style precise reference counting)

The reference counts already exist for copy-on-write. The plan is to follow the approach of Koka's Perceus: insert precise drops where values die, and reuse the memory of a unique value in place (so `map` over an unshared list can write back into the same buffer). Goal: programs that run forever without growing, with no GC and no borrow checker.

### 2. Generics

User-defined generic spells and critters, so you can write your own `Stack[T]` or `map`-like helpers with the same ergonomics as the builtins.

### 3. Enums and `match`

Sum types with payloads and exhaustive pattern matching, in the same terse style as the rest of the language.

### 4. Tuples

Lightweight anonymous groups of values, plus destructuring in bindings and `chant` loops.

### 5. Modules and imports

Multi-file programs and a way to share spells and critters.

### 6. REPL

An interactive prompt for exploring data, built on the same compiler.

### 7. Language server (LSP)

Diagnostics, hover types, and go-to-definition, so editors get more than syntax highlighting.

### 8. JSON parsing

`parse_json` into a typed value, to complement `to_json`.

### 9. Parallel map

A `pmap` that spreads work across cores, made safe by value semantics: nothing is shared, so nothing races.

### 10. More stats and dataframes

Correlation, regression, rolling windows, joins, a column-oriented table type, and richer `group_by` aggregations, building on the CSV and `table` batteries that exist today.

## How to influence this

Open an issue using the feature request template, or send a pull request. Small, well-tested pieces are the easiest to land; see [CONTRIBUTING.md](../CONTRIBUTING.md).
