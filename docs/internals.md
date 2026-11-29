# Compiler Internals

How `aryan` turns a `.ary` file into a native binary. This is a map for contributors, not a spec; when in doubt, read the source.

## The pipeline

```
 file.ary
    |
    v
 lexer.rs        text -> tokens
    |
    v
 parser.rs       tokens -> AST (ast.rs); placeholders desugared here
    |
    v
 codegen/        single pass: type check + emit C   (types.rs, error.rs)
    |
    v
 C source  = runtime/*.c (pasted in order) + generated code
    |
    v
 clang -O2 (or $ARYAN_CC, flags from $ARYAN_CFLAGS)
    |
    v
 native binary  (run it, or keep it with `aryan build`)
```

`aryan check` stops after the type-check pass. `aryan emit` prints the generated C instead of compiling it.

## Source files

| File | Job |
|---|---|
| `src/main.rs` | CLI: `run`, `build`, `emit`, `check`, `-e`. Drives the pipeline and invokes the C compiler. |
| `src/lexer.rs` | Turns source text into tokens. Handles newline-separated statements, string interpolation, and the rule that `(`, `[`, and binary `-` must stay on the same line as what precedes them. |
| `src/parser.rs` | Recursive-descent parser producing the AST. Also desugars `_` placeholders into lambdas and `\|>` pipelines into calls. |
| `src/ast.rs` | AST node definitions. |
| `src/types.rs` | The type representation (`int`, `float`, `bool`, `str`, critters, `[T]`, `{K: V}`, `?T`, `!T`, function types) and helpers. |
| `src/error.rs` | Compile errors with source locations, carets, and hints (including the "did you mean" and habit hints). |
| `src/codegen/mod.rs` | The driver for type checking plus C emission: scopes, spells, statements, script mode, `main`. |
| `src/codegen/expr.rs` | Expression checking and emission: operators, vectorization, indexing, slicing, `try`, `??`, lambdas. |
| `src/codegen/builtins.rs` | One entry per builtin: its types and the C it lowers to. |
| `src/codegen/repr.rs` | How Aryan types map to C types and display/copy/equality helpers. |
| `src/runtime/core.c` | Prelude, panics, arena allocation, numeric helpers. |
| `src/runtime/list.c` | Reference-counted copy-on-write lists and list builtins. |
| `src/runtime/map.c` | Ordered, reference-counted copy-on-write maps. |
| `src/runtime/text.c` | Strings and text builtins. |
| `src/runtime/data.c` | Stats, CSV, tables, bars, JSON. |
| `src/runtime/io.c` | Files, stdin, environment, time. |
| `src/runtime/jokes.c` | `Tatted`, `fr`, `aura`, and friends. |

The runtime files are pasted, in the order above, at the top of every compiled program. Their functions are prefixed `ar_`, so a generated program is one self-contained C translation unit with no external dependencies beyond libc and libm.

## Single-pass type check and codegen

There is no separate typed IR. The code generator walks the AST once, computing the type of each expression and emitting its C at the same time. This keeps the compiler small and fast, and it means a type error is reported before any C is produced, so `aryan check` and `aryan build` agree.

Types are always known when code is emitted, which is what lets builtins like `map`, `sum`, or `table` pick the right C helper for the element type.

Local type inference covers `:=`, `brew`, and one-line spells (`spell sq(x: int) => x * x`). Spell parameters need annotations.

## Value semantics: copy-on-write reference counting

Everything in Aryan has value semantics, but copying a list or map must not be O(n). So lists and maps are heap buffers with a **reference count**:

- **Copy** (assignment, passing to a spell, capturing in a lambda): bump the reference count and share the buffer. O(1).
- **Mutation** (`push`, `xs[i] = v`, `m[k] = v`, ...): if the buffer's count is 1, the value is unshared and the mutation happens in place. If the count is greater than 1, the runtime first makes a **private copy**, mutates that, and drops its claim on the shared one.

The result is that the program behaves as if every value were copied, while a loop that appends to a list it owns never copies at all. There are no aliasing bugs and no borrow checker, because there is no observable aliasing to check.

Critters are plain C structs copied by value; list and map fields inside them follow the same sharing rule.

## Optionals and results as small C structs

`?T` and `!T` are not pointers. Each is a small struct generated per payload type:

```c
// ?int, roughly
typedef struct { bool some; int64_t val; } ar_opt_int;

// !int, roughly
typedef struct { bool ok; int64_t val; ar_str err; } ar_res_int;
```

There is no null anywhere in generated code, which is why the language has none. Passing these around is cheap: they live in registers or on the stack.

## `try` and `??` via GNU statement expressions

`try` has to return early from the enclosing function in the middle of an expression. Codegen uses the GNU C **statement expression** extension (`({ ... })`), supported by both clang and gcc:

```c
// x := try f()      (roughly)
int64_t x = ({
  ar_res_int _t = f();
  if (!_t.ok) return ar_fail_int(_t.err);   // propagate to the caller
  _t.val;                                   // value of the whole expression
});
```

`a ?? b` is the same idea without the early return: evaluate `a`, and if it is present yield its payload, otherwise evaluate `b`. The fallback is evaluated lazily and `??` is right associative.

Top-level code in script mode is compiled as if it were `spell main() -> !`, which is why `try` works there. An uncaught failure prints `💥 main oopsed: <msg>` and exits 1.

## Lambdas

A lambda becomes an ordinary C function plus an **environment struct** holding the values it captured (captures are by value, so they are copies taken when the lambda is created). A function value is a pair of the function pointer and the environment pointer, so passing `|x| x + k` to `map` costs one indirect call per element.

Builtins like `map`, `filter`, `reduce`, and `sort_by` are specialized by element type in generated code, so the optimizer can often inline the lambda body.

## Placeholders are desugared in the parser

When the parser sees `_` inside a call argument, it wraps that argument in a lambda, numbering each `_` left to right as parameters:

```
xs.map(_ * 2)           ==>  xs.map(|a| a * 2)
reduce(xs, 0, _ + _)    ==>  reduce(xs, 0, |a, b| a + b)
xs.sort_by(_.age)       ==>  xs.sort_by(|a| a.age)
```

By the time type checking begins there is no such thing as a placeholder, only lambdas. The same goes for `a |> f(b)`, which the parser turns into `f(a, b)`, and for method-style calls `x.f(y)`, which become `f(x, y)`.

## Vectorized math and masks

Binary operators check operand types: when one or both sides are lists, codegen emits a loop (or a call into `list.c`) that applies the operator element-wise and returns a new list. Comparisons produce `[bool]`. Indexing a list with a `[bool]` emits a filtering loop. Because `-xs`, `xs ^ 2`, and `xs > 3` all lower to straightforward C loops, `clang -O2` can often vectorize them further.

## Strings

`str` is an immutable UTF-8 view: a pointer and a byte length into storage that is never mutated. Slices, `trim`, `split`, and friends can therefore share storage with their input instead of copying. New text (concatenation, `upper`, `replace`, interpolation, ...) is allocated from an arena. Length, indexing, and slicing count characters, so they decode UTF-8 as needed.

## Memory: never freed in v1

This is the honest limitation. In v1:

- Strings are arena allocated and the arena is only released when the process exits.
- Lists and maps are reference counted for copy-on-write purposes, but their buffers are not freed when the count reaches zero.

For the programs Aryan targets (scripts, data crunching, benchmarks that run and exit) this is fine, and it makes allocation extremely fast. A long-running program that builds large temporary lists in a loop will grow. Precise freeing (Perceus-style, see [roadmap.md](roadmap.md)) is the planned fix, and the reference counts already in place are the foundation for it.

## Script mode

If a file has top-level statements, codegen wraps them into the program's entry point as if the file contained `spell main() -> !`. Spells and critters declared at the top level are hoisted, so you can call a spell defined later in the file. A file may define `spell main()` or `spell main() -> !` explicitly instead, but not both styles at once.

## Errors and panics

Compile errors carry a file, line, column, a source excerpt, a caret, and an optional hint, rendered as:

```
💀 skill issue: unknown name `cuont`
 --> file.ary:4:9
  |
4 |   shout(cuont)
  |         ^
  = hint: did you mean `count`?
```

Runtime panics (out-of-bounds index, `int / 0`, and so on) are emitted as calls into the runtime that print `💥 aryan panic (line N): ...` and exit with status 101. The line number is baked into the generated call.

## Debugging the compiler

- `aryan emit file.ary` prints the generated C. Pipe it into a file and compile it by hand to experiment.
- `ARYAN_CFLAGS="-g -O0"` helps when stepping through generated code.
- `tests/cases/*.ary` with `.out` files are the regression suite; add one for every bug you fix.
