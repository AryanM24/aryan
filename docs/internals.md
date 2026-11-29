# Compiler Internals

This is how `aryan` turns a `.aryan` file into a native binary. It is a map for people who want to read or change the compiler, not a specification. The grammar and typing rules are in [semantics.md](semantics.md), and when this page and the source disagree, the source is right. I checked every C snippet below against what `aryan emit` prints for a real program.

## The pipeline

```
 file.aryan
    |
    v
 lexer.rs        text -> tokens
    |
    v
 parser.rs       tokens -> AST (ast.rs); placeholders, pipelines, and method calls desugared here
    |
    v
 codegen/        one pass: type check + emit C   (types.rs, error.rs)
    |
    v
 C source  = runtime/*.c (pasted in order) + generated code
    |
    v
 clang -O2 (or $ARYAN_CC, plus $ARYAN_CFLAGS), always with -std=gnu11 -fwrapv
    |
    v
 native binary  (run it, or keep it with `aryan build`)
```

`aryan check` stops after the type-check pass and never touches the C compiler. `aryan emit` prints the generated C instead of compiling it. With `--safe` the last step changes to `-O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all`, and the compiler falls back from `clang` to `gcc` to `cc` if one of them has no sanitizer runtime.

## Source files

| File | Job |
|---|---|
| `src/main.rs` | The CLI: `run`, `build`, `emit`, `check`, `new`, `help`, `-e`, `repl`, and `--safe`. With no arguments it starts the REPL, and a first word that is not a command is treated as a file to run (and rejected with a friendly message if no such file exists). It drives the pipeline and invokes the C compiler. |
| `src/repl.rs` | The interactive prompt. It keeps the session as a growing program, recompiles it for every entry, and prints only the new output. |
| `src/lexer.rs` | Turns source text into tokens. It handles newline-separated statements, string interpolation, and the rule that `(`, `[`, and a binary `-` must stay on the same line as what comes before them. It is also where the plain-English keywords become the playful ones (see [below](#the-plain-english-layer)). |
| `src/parser.rs` | A recursive-descent parser that produces the AST. It also turns `_` placeholders into lambdas and `\|>` pipelines into calls, finds the end of colon blocks by indentation, and reads `say`-style commands without brackets. |
| `src/ast.rs` | The AST node definitions. |
| `src/types.rs` | The type representation (`int`, `float`, `bool`, `str`, critters, `[T]`, `{K: V}`, `?T`, `!T`, function types) and helpers. |
| `src/error.rs` | Compile errors with locations, carets, and hints, including the "did you mean" and the habit hints (`let`, `var`, `def`, `class`, `null`, and so on). |
| `src/codegen/mod.rs` | The driver for checking plus emission: scopes, spells, statements, script mode, `main`, and the copy-on-write bookkeeping (`retain`). |
| `src/codegen/expr.rs` | Expressions: operators, vectorization, indexing, slicing, `try`, `??`, lambdas. |
| `src/codegen/builtins.rs` | One entry per builtin: its types and the C it lowers to. |
| `src/codegen/repr.rs` | How values turn into text (`shout`, interpolation, `fr`, `to_json`). |
| `src/runtime/core.c` | The prelude, panics, allocation, numeric helpers, and the `opt_*` and `res_*` structs. |
| `src/runtime/list.c` | Reference-counted, copy-on-write lists and the list builtins. |
| `src/runtime/map.c` | Ordered, reference-counted, copy-on-write maps. |
| `src/runtime/text.c` | Strings and text builtins. |
| `src/runtime/data.c` | Stats, CSV, tables, bars, JSON. |
| `src/runtime/io.c` | Files, stdin, the environment, time. |
| `src/runtime/jokes.c` | `Tatted`, `fr`, `aura`, and the rest. |

The runtime files are pasted at the top of every compiled program in the order `core, list, map, text, data, io, jokes`. Every function is `static` and prefixed with `ar_`, so a generated program is one self-contained C translation unit that depends only on libc and libm, and the C compiler is free to inline anything and delete what you do not use.

## The plain-English layer

Version 1.2 added a beginner-friendly surface to the language, and almost all of it lives in the lexer and the parser, so the code generator mostly sees the same AST that it saw in 1.1. It changed in three small places: plain assignment can declare a variable, `say` and `ask` are builtins that take any number of arguments, and the "created inside a block" hint.

**Keyword aliases (`lexer.rs`).** The function `keyword` maps a word to a token. The plain-English words map to the same tokens as the playful ones, so the rest of the compiler cannot tell them apart:

```
perhaps, if            Perhaps        spin, while       Spin
otherwise, else        Otherwise      chant, for        Chant
spell, fn              Spell          yeet, return      Yeet
bail, break            Bail           skip, continue    Skip
yep, true              Yep            nope, false       Nope
```

`elif` and `is` are new tokens (`Elif` and `Is`), because they have no old equivalent. `else if` is `Otherwise` followed by `Perhaps`, which is also what `otherwise perhaps` has always been, and `if_stmt` also accepts `Elif` in that position as a shorthand for the same thing. Words like `say`, `ask`, `repeat`, and `times` are not keywords at all. They stay ordinary identifiers, and the parser gives them meaning only where they appear in the right position, so a variable can still be called `times`.

**Colon blocks (`parser.rs`).** Wherever the parser used to need a `{`, it now accepts a `:` too (`block` calls `colon_block`). There are no indent or dedent tokens, because the lexer does not track indentation. Instead `colon_block` looks at the column where the line holding the colon starts, using `line_indent`. If the next token is on the same line as the colon, the block is that one statement. Otherwise the block is every following statement whose first token sits at a column greater than that indentation, and it ends at the first token that does not (or at the end of the file). An empty block is an error with the hint "put the code on the same line, or on the next lines indented a bit more". Braces still work, and the two can be mixed in one file because both forms return the same `Block`. The cost of finding blocks this way is that the parser trusts columns and never sees an indentation error as such, so a badly indented block shows up as a different error further down, and it is not as precise as Python's.

**`=` inside a condition (`in_cond`).** The parser has a boolean field, `in_cond`, that `cond()` sets while it parses the expression after `if`, `while`, `for ... in`, or `repeat`, and that `block` and `colon_block` clear (and restore afterwards) when they start a body. At the comparison level of the expression parser, if the next token is a single `=` and `in_cond` is on, it is read as `==`. The same level also accepts `is` and `is not`. An assignment is a statement and not an expression in the grammar, so nothing else could have meant `=` there, and the flag only decides how an otherwise invalid `=` is read. The parser also turns the flag on inside parentheses and inside the argument list of a call, for the same reason, so `xs.filter(_ = 2)` works anywhere. Where `in_cond` is off (the start of a statement or the right-hand side of an assignment), a stray second `=` is still an error.

**Plain assignment (`codegen/mod.rs`).** `x = 5` is parsed as an assignment. When the code generator reaches an assignment to a name that is not in scope, it declares a new mutable variable instead of reporting an unknown name. Scopes end with their block (the checker keeps a set called `gone` of names whose block has ended, which is how it can say so), so a variable that was declared inside a block is gone afterwards, and a later use gets the "created inside a block" hint. The check is on the name: if it is not a variable and not a spell, the assignment creates it, which is also why an assignment inside a function body never changes a variable outside it (a spell cannot see those). `x := 5` and `summon` declare an immutable variable, and `x: [int] = []` declares a mutable one with a type (the parser recognizes a name followed by a colon at the start of a statement).

**`say`, `print`, `shout`, `whisper`, and `ask` without brackets (`parser.rs`).** When `primary` reads an identifier with one of those five names, and the next token starts a value on the same line, it parses a comma-separated list of arguments and builds an ordinary call. Each argument is parsed as a full expression, so `say xs |> sum` pipes first and prints the result. What counts as "starts a value" is: a string, a number, a name, `yep`, `nope`, `nothing`, `[`, `{` (a map literal), `|` (a lambda), or `not`. Two tokens depend on spacing, because `say(x)` has always been an ordinary call and has to stay one. A `(` starts the arguments only if there is a space between the name and the bracket (the parser compares the column of the bracket with the end of the name), so `say (1 + 2) * 3` prints 9 and `say(1)` is the usual call. A `-` starts them only when it has a space before it and none between it and the value after it, so `say -x` prints the negation and `say - x` stays a subtraction. The printing functions accept any number of arguments and print them with single spaces, and `ask` is a builtin that reads a line and gives back `""` at the end of input.

**`repeat 3 times:` and `1 to 10` (`parser.rs`).** `repeat` is recognized only at the start of a statement, when it is not followed by `(`. It parses a count, an optional `times`, and a block, and builds the same AST as `for _ in 0..count`, with a hidden loop variable. `to` is not a keyword either. It is an ordinary identifier that the range level of the expression parser recognizes between two expressions on the same line, and `1 to 10` becomes the same node as `1..=10`.

**One-line functions.** `fn double(x: int) = x * 2` is read like `=>`, and the return type is inferred from the body in the same way.

## One pass: type check and codegen together

There is no separate typed IR. The code generator walks the AST once, works out the type of each expression, and emits its C at the same moment. This keeps the compiler small, and it has one useful consequence: a type error is reported before any C exists, so `aryan check` and `aryan build` always agree about whether a program is valid.

Because every type is known at the moment code is emitted, builtins like `map`, `sum`, and `table` can pick the right C helper for the element type. Local inference covers `x = 5`, `:=`, `brew`, and one-line functions (`fn sq(x: int) = x * x`). Spell parameters need annotations, and so do lambdas stored in a variable, because nothing tells the compiler what their parameters are. Inside a call to a builtin the expected type is passed down, which is why `xs.map(_ * 2)` needs no annotation.

## Value semantics: copy-on-write reference counting

Everything in Aryan behaves as if assignment copies the value, but copying a list of a million elements must not cost a million operations. So lists and maps are heap buffers with a reference count.

A list is a small struct holding a pointer to a buffer and a length:

```c
typedef struct { int64_t rc; int64_t cap; int64_t pad_[2]; } ar_lbuf;   // header, then the elements
typedef struct { ar_lbuf *b; int64_t len; } ar_list;
```

The rules are these:

- **Copying shares.** When a value is read from an existing place and stored somewhere new, the generated code calls `ar_list_retain`, which does `rc++`. Both names now point at one buffer.
- **Mutating makes the buffer unique first.** `push`, `xs[i] = v`, and `m[k] = v` start by calling `ar_list_unique` (or `ar_map_unique`). If `rc == 1` nobody else can see the buffer, so it is changed in place and grown with `realloc` when it is full. If `rc > 1` the runtime allocates a private copy, copies the elements (retaining any nested lists or maps inside them), decrements the old buffer's count, and mutates the copy.
- **Fresh values are not retained.** A list literal or the result of a call already holds its own reference, so retaining it again would leave the count too high and force a needless copy on the next push.

The compiler decides which expressions are "places" (a variable, a field, an index, the result of `??` or `try` or a ternary, and builtins like `get`, `first`, `last`, `pop`, `max`, `find`, and `reduce` that hand back an element that is still stored somewhere) in `is_place` in `expr.rs`. Those get `retain_if_place` wherever they are bound, assigned, stored in a list or a critter, passed as an argument, captured by a lambda, or returned. One optimization covers returns: `yeet xs` where `xs` is a local that this spell created moves the value out and skips the retain.

Here is the effect. For this program:

```aryan
b := [1, 2, 3]
brew a = b
a.push(4)
shout(a)
shout(b)
```

the generated C is:

```c
ar_list b_18 = ({ ar_list _t16 = ar_list_alloc(3, sizeof(int64_t)); /* fill 1, 2, 3 */ _t16.len = 3; _t16; });
ar_list a_19 = ar_list_retain(b_18);                         // rc is now 2
({ int64_t _t20 = INT64_C(4); ar_list_push(&(a_19), &_t20, sizeof(int64_t), NULL); });
```

and the output is `[1, 2, 3, 4]` followed by `[1, 2, 3]`. The push saw `rc == 2`, copied, and left `b` alone.

Critters are plain C structs copied by value. A critter with a list field has the field retained when the critter is copied, through a generated `retain_` helper, so the sharing rule holds all the way down. The same helper pattern handles `?T` and `!T` values that carry a list.

## Optionals and results are small structs

`?T` and `!T` are not pointers. The runtime defines the common ones, and codegen makes one for each other payload type:

```c
typedef struct { bool has; int64_t val; } opt_int;                 // ?int
typedef struct { bool ok; int64_t val; ar_str err; } res_int;       // !int
typedef struct { bool ok; ar_str err; } res_void;                   // !
```

There is no null anywhere in generated code, and the language has none either because it never needed one. An optional is a flag next to a value, so it lives in registers or on the stack and costs nothing to pass around.

## `try`, `??`, and `peek`

`try` has to return from the enclosing function in the middle of an expression. The code generator uses the GNU C statement-expression extension (`({ ... })`), which both clang and gcc support. This is the real output for `h := try half(n)` in a spell that returns `!int`:

```c
int64_t h_5 = ({ res_int _t4 = g_half(n_3); if (!_t4.ok) return (res_int){.ok = false, .err = _t4.err}; _t4.val; });
```

For `try` on an optional in a spell that returns `?int` the failure path is `return (opt_int){.has = false}`. And `a ?? b` is the same idea without the early return. This is `quarter(8) ?? -1`:

```c
({ res_int _t26 = g_quarter(INT64_C(8)); _t26.ok ? _t26.val : ((-INT64_C(1))); })
```

Because the fallback sits in the false branch of a conditional, it is only evaluated when it is needed. `peek` is emitted as a plain `if (r.ok) { ... } else { ... }` with the payload or the error bound to the names you chose.

Top-level code in script mode is compiled as the body of a spell named `g_main` that returns `res_void`. The C `main` calls it, and if it fails it prints `💥 main oopsed: <msg>` to stderr and returns 1.

## Lambdas and closures

A lambda becomes an ordinary C function plus, if it captures anything, an environment struct. Captures are by value: the values are copied into the struct when the lambda is created, and a captured list or map is retained like any other copy. A function value is the pair `ar_fn { void *fn; void *env; }`. For this program:

```aryan
k := 3
add := |x: int| x + k
```

the compiler emits:

```c
typedef struct { int64_t c_k; } env_12;

static int64_t lam_12(void *_envp, int64_t x_13) {
    env_12 *_env = (env_12 *)_envp;
    return (x_13 + _env->c_k);
}

// at the point where the lambda is created:
ar_fn add_15 = ({ env_12 *_t14 = (env_12 *)ar_alloc(sizeof(env_12)); _t14->c_k = k_11; (ar_fn){(void *)lam_12, _t14}; });

// at a call site:
((int64_t (*)(void *, int64_t))(_t21).fn)((_t21).env, INT64_C(1))
```

A lambda with no captures gets `NULL` for its environment (`(ar_fn){(void *)lam_4, NULL}`). The environment comes from the arena allocator, so like strings it is never freed in version 1.

Higher-order builtins such as `map`, `filter`, and `reduce` are not calls into a generic C function. Each call site gets its own loop, typed for the element, which calls the lambda through the `ar_fn`. Since the loop and the lambda are in the same translation unit and `-O2` can see the function pointer is a constant, clang often inlines the lambda body, but this is the optimizer's decision and not something Aryan guarantees.

## Placeholders, pipelines, and method calls are desugared early

When the parser finds `_` inside a call argument, it wraps that argument in a lambda and numbers the placeholders left to right:

```
xs.map(_ * 2)           becomes  xs.map(|a| a * 2)
reduce(xs, 0, _ + _)    becomes  reduce(xs, 0, |a, b| a + b)
xs.sort_by(_.age)       becomes  xs.sort_by(|a| a.age)
```

`a |> f(b)` becomes `f(a, b)`, and a method call `x.f(y)` becomes `f(x, y)`. By the time type checking starts there are no placeholders, pipelines, or methods, only calls and lambdas, so the code generator only needs one case for each.

## Vectorized math and masks

When a binary operator sees a list on one or both sides, codegen emits a loop (or a call into `list.c`) that applies the operator to each element and returns a new list. Comparisons produce `[bool]`, and indexing a list with a `[bool]` emits a filtering loop that panics if the mask is not the same length as the list. Since `-xs`, `xs ^ 2`, and `xs > 3` become simple C loops, `clang -O2` can often vectorize them further.

## Strings

A `str` is a pointer and a byte length (`ar_str`) into storage that is never modified. Because of that, slices and functions like `trim` and `split` can point into their input instead of copying it. New text (concatenation, `upper`, `replace`, interpolation) is built in a string builder and allocated from the arena. Length, indexing, and slicing count characters, so they decode UTF-8 from the start, which is why `s[i]` is O(n). The decoder is written to stop at the end of the buffer even if the last character is truncated, because a bug in exactly that spot was found by the sanitizers (see [bugs-found.md](bugs-found.md)).

## Memory: never freed in version 1

This is the main limitation, and I would rather state it than hide it.

- Strings and closure environments are bump-allocated from an arena (1 MiB blocks, with larger requests going to `malloc` directly), and nothing is released until the process exits.
- Lists and maps are reference counted so that copy-on-write works, but when a count reaches zero the buffer is not freed.

For the programs Aryan is meant for (scripts, data crunching, benchmarks that run and exit) this makes allocation fast and removes a whole class of bugs. There is no use-after-free and no double free in version 1 because nothing is ever freed. The price is that a long-running program that builds large temporary lists in a loop will grow until the machine runs out of memory, at which point the runtime prints `aryan: out of memory` and exits with status 102. Precise freeing, as described in the [roadmap](roadmap.md), would use the reference counts that already exist.

`--safe` sets `detect_leaks=0` for AddressSanitizer, because every program would otherwise be reported as leaking.

## Script mode

If a file has top-level statements, codegen wraps them as the entry point, as if you had written `spell main() -> !`. Spells and critters declared at the top level are hoisted, so a call can come before the definition in the file. A file may define `spell main()` or `spell main() -> !` explicitly instead, but it cannot mix both styles.

## Errors and panics

Compile errors carry a file, a line, a column, a source excerpt, a caret, and an optional hint:

```
💀 skill issue: unknown name `cuont`
 --> file.aryan:4:9
  |
4 |   shout(cuont)
  |         ^
  = hint: did you mean `count`?
```

Runtime panics (a bad index, division by zero, a negative integer power) go through `ar_die`, which prints `💥 aryan panic (line N): ...` and exits with status 101. The line number is passed in by the generated call. Every format string given to `ar_die` is a string literal in the runtime, and user text is only ever passed as a `%.*s` argument, so a program cannot inject a format string into its own panic message (see [safety.md](safety.md)).

Arithmetic goes through a few small helpers that are worth knowing about. `ar_div` and `ar_mod` panic on a zero divisor and special-case a divisor of `-1`, so `INT64_MIN / -1` wraps instead of trapping. `ar_ipow` panics on a negative exponent and multiplies in `uint64_t`, so overflow is defined. Everything else relies on `-fwrapv`.

## Debugging the compiler

- `aryan emit file.aryan` prints the generated C. Save it to a file and compile it by hand to experiment.
- `ARYAN_CFLAGS="-g -O0"` helps when you step through generated code, and `aryan run --safe` gives you a stack trace for memory errors.
- `tests/cases/*.aryan` with their `.out` files are the regression suite, and I add one for every bug I fix.
- `tests/runtime/run.sh` builds the C runtime with its own unit tests, which is the fastest way to work on a runtime function.
