# The Aryan Guide

A friendly tour of the language. Every snippet is a complete program or a fragment you can paste into a `.ary` file and run with `aryan file.ary`. For quick experiments use `aryan -e '...'`.

Contents: [Basics](#1-basics) · [Spells](#2-spells-functions) · [Control flow](#3-control-flow) · [Collections](#4-collections) · [Lambdas and placeholders](#5-lambdas-and-placeholders) · [Pipelines](#6-pipelines) · [Vectorization and masks](#7-vectorization-and-masks) · [Optionals](#8-optionals) · [Results and errors](#9-results-and-errors) · [Critters](#10-critters-structs) · [Maps](#11-maps) · [Strings](#12-strings) · [Files and CSV](#13-files-and-csv) · [Script mode vs main](#14-script-mode-vs-main) · [The CLI](#15-the-cli)

---

## 1. Basics

Aryan has no semicolons. Statements are separated by newlines. `#` starts a comment.

```aryan
shout("hello, world")
```

Bindings are immutable by default:

```aryan
x := 5                 # immutable
summon y: int = 7      # same thing, with an explicit type
brew n = 0             # mutable
n += 1
n = n * 10
shout(x + y + n)       # 22
```

Types: `int` (64-bit, wraps on overflow), `float` (64-bit), `bool` (`yep` / `nope`), `str` (UTF-8, immutable), lists `[T]`, maps `{K: V}`, optionals `?T`, results `!T`, and your own critters.

There is **no implicit mixing of int and float**. Convert on purpose:

```aryan
shout(7 / 2)                    # 3   (integer division truncates toward zero)
shout(to_float(7) / 2.0)        # 3.5
shout(to_int(3.9))              # 3
shout(-7 / 2)                   # -3
shout(-7 % 3)                   # -1
shout(2 ^ 10)                   # 1024  (int ^ int -> int)
shout(2.0 ^ 0.5)                # 1.4142135623730951
```

Display rules: bools print as `yep` / `nope`, whole floats keep a `.0` (`3.0`), and strings inside containers are quoted:

```aryan
shout(yep)                      # yep
shout(3.0)                      # 3.0
shout("a")                      # a
shout(["a", "b"])               # ["a", "b"]
```

A few layout rules: a `(` call, a `[` index, and a binary `-` must stay on the same line as the thing before them. Otherwise a new line starts a new statement.

String interpolation takes any expression inside `{}`:

```aryan
name := "Ada"
xs := [1, 2, 3]
shout("hi {name}, {xs.len} items, total {xs.sum}")   # hi Ada, 3 items, total 6
shout("literal brace: \{ok}")
```

## 2. Spells (functions)

```aryan
spell add(a: int, b: int) -> int {
  a + b                         # the last expression is returned
}

spell sq(x: int) => x * x       # one-liner, return type inferred

spell hello => shout("hello!")  # no params: parens optional

shout(add(2, 3))                # 5
shout(sq(9))                    # 81
hello()
```

Use `yeet` to return early:

```aryan
spell fib(n: int) -> int {
  perhaps n < 2 { yeet n }
  fib(n - 1) + fib(n - 2)
}
shout(fib(20))                  # 6765
```

Every spell can be called method-style, with the first argument in front of the dot:

```aryan
spell double(x: int) => x * 2
shout(5.double)                 # 10
shout(double(5))                # 10
```

Zero-argument method calls can drop the parentheses, which is why `xs.sum`, `s.upper`, and `xs.len` work.

## 3. Control flow

```aryan
x := 15
perhaps x % 15 == 0 {
  shout("fizzbuzz")
} otherwise perhaps x % 3 == 0 {
  shout("fizz")
} otherwise {
  shout(x)
}
```

Ternary: `shout(x > 10 ? "big" : "small")`.

Loops:

```aryan
chant i in 0..3 { shout(i) }          # 0 1 2
chant i in 1..=3 { shout(i) }         # 1 2 3

brew n = 3
spin n > 0 {
  shout(n)
  n -= 1
}

chant c in "hey" { whisper(c) }       # hey  (whisper prints without a newline)
shout("")

chant i, x in ["a", "b"] { shout("{i}: {x}") }   # 0: a   1: b
```

`bail` breaks out, `skip` continues:

```aryan
chant i in 1..=10 {
  perhaps i % 2 == 0 { skip }
  perhaps i > 7 { bail }
  shout(i)                             # 1 3 5 7
}
```

Logic uses words and short-circuits: `a and b`, `a or b`, `not a`. Membership: `x in xs`, `k in m`, `"ab" in s`.

## 4. Collections

### Lists

```aryan
brew xs = [10, 20, 30]
xs.push(40)
shout(xs)                        # [10, 20, 30, 40]
shout(xs[0])                     # 10
shout(xs[-1])                    # 40
shout(xs[1..3])                  # [20, 30]
shout(xs[..2])                   # [10, 20]
shout(xs[2..])                   # [30, 40]
xs[0] = 99
shout(xs.pop())                  # 40   (pop returns ?T)
shout(xs.len)                    # 3
```

Slices follow Python rules and clamp. Out-of-bounds indexing panics with a clear message and exit code 101.

`1..10` and `1..=10` are just lists of ints:

```aryan
shout(1..=5)                     # [1, 2, 3, 4, 5]
shout(range(0, 10, 3))           # [0, 3, 6, 9]
shout(fill(3, 0))                # [0, 0, 0]
shout(linspace(0.0, 1.0, 5))     # [0.0, 0.25, 0.5, 0.75, 1.0]
```

### Value semantics

Assigning or passing a list **copies** it, logically. Copies are O(1) under the hood (copy-on-write), so you never think about aliasing:

```aryan
brew a = [1, 2, 3]
b := a
a.push(4)
shout(a)                         # [1, 2, 3, 4]
shout(b)                         # [1, 2, 3]
```

A spell that takes a list cannot change the caller's list. To get something back, return it.

### Nested lists

```aryan
brew grid = [[0, 0], [0, 0]]
grid[1][0] = 5
shout(grid)                      # [[0, 0], [5, 0]]
```

## 5. Lambdas and placeholders

A lambda uses `|params| expression` and captures by value:

```aryan
inc := |x: int| x + 1
add := |a: int, b: int| a + b
k := 10
addk := |x: int| x + k
shout(inc(1))                    # 2
shout(add(2, 3))                 # 5
shout(addk(5))                   # 15
```

For short ones, `_` placeholders inside a call argument build the lambda for you. One `_` is the argument; several `_` are the first, second, ... argument:

```aryan
xs := [1, 2, 3, 4]
shout(xs.map(_ * 2))                    # [2, 4, 6, 8]
shout(xs.filter(_ > 2))                 # [3, 4]
shout(reduce(xs, 0, _ + _))             # 10
shout(xs.scan(0, _ + _))                # running totals
shout(xs.any(_ > 3))                    # yep
shout(xs.count(_ % 2 == 0))             # 2
```

Placeholders reach into fields too:

```aryan
critter Person { name: str, age: int }
people := [Person { name: "Ada", age: 36 }, Person { name: "Alan", age: 41 }, Person { name: "Grace", age: 85 }]
shout(people.sort_by_desc(_.age).map(_.name))     # ["Grace", "Alan", "Ada"]
```

## 6. Pipelines

`a |> f(b)` means `f(a, b)` and `a |> f` means `f(a)`. Read left to right:

```aryan
total := (1..=100) |> filter(_ % 3 == 0) |> map(|x| x * x) |> sum
shout(total)
```

```aryan
"the quick brown fox jumps over the lazy dog" |> split |> map(len(_)) |> sum |> shout   # 35
```

Pipelines and method calls mix freely:

```aryan
shout("  Hello World  ".trim.lower.split.len)        # 2
```

## 7. Vectorization and masks

Arithmetic on lists applies element-wise, NumPy-style:

```aryan
xs := [1, 2, 3, 4, 5]
ys := [10, 20, 30, 40, 50]
shout(xs * 2)                    # [2, 4, 6, 8, 10]
shout(xs + ys)                   # [11, 22, 33, 44, 55]
shout(-xs)                       # [-1, -2, -3, -4, -5]
shout(xs ^ 2)                    # [1, 4, 9, 16, 25]
shout(xs > 3)                    # [nope, nope, nope, yep, yep]
```

Comparisons produce `[bool]` masks. Index a list with a mask to filter it:

```aryan
shout(xs[xs > 3])                          # [4, 5]
mask := (xs > 1) and (xs < 5)
shout(xs[mask])                            # [2, 3, 4]
shout(sum(xs > 2))                         # 3  (sum of [bool] counts yep)
```

Math builtins are listable, meaning they map over a list for free:

```aryan
shout(sqrt([1.0, 4.0, 9.0]))               # [1.0, 2.0, 3.0]
shout(abs([-1, 2, -3]))                    # [1, 2, 3]
```

Stats are one word:

```aryan
data := [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]
shout(data.mean)                           # 5.0
shout(data.stddev)                         # 2.0
shout(data.median)
shout(data.cumsum)
shout(data.normalize)                      # min-max scaled to 0..1
```

## 8. Optionals

There is no `null`. A value that might be missing has type `?T`, and `nothing` is the empty case. Things like `first`, `get`, `pop`, `find`, `index_of`, and `m[k]` return optionals.

```aryan
xs := [5, 6, 7]
shout(xs.first)                  # 5
shout(xs.drop(9).first ?? -1)    # -1  (fallback with ??)
```

Three ways to deal with `?T`:

```aryan
m := {"a": 1}

# 1. fallback
shout(m["zzz"] ?? 0)             # 0

# 2. peek: branch on presence
peek v = m["a"] {
  shout("found {v}")
} otherwise err {
  shout("missing")
}

# 3. try: unwrap, or pass nothing up to the caller
spell first_double(xs: [int]) -> ?int {
  v := try xs.first
  v * 2
}
shout(first_double([4, 5]))      # 8
shout(first_double(1..1))       # nothing (1..1 is an empty list)
```

`??` is right associative, so `a ?? b ?? c` tries them in order.

## 9. Results and errors

There are no exceptions. A spell that can fail returns `!T` (failure with a message) or `!` (failure with no value). Use `oops` to fail:

```aryan
spell checked_div(a: int, b: int) -> !int {
  perhaps b == 0 { oops "cannot divide {a} by zero" }
  a / b
}
```

Handle results with `peek`, `??`, or `try`:

```aryan
peek v = checked_div(10, 2) {
  shout("ok {v}")
} otherwise e {
  shout("failed: {e}")
}

shout(checked_div(1, 0) ?? -1)         # -1
```

`try` unwraps or passes the failure up. It works inside any spell that itself returns `!T` (and at the top level, see below):

```aryan
spell parse_sum(a: str, b: str) -> !int {
  x := try parse_int(a)
  y := try parse_int(b)
  x + y
}
shout(parse_sum("20", "22") ?? 0)      # 42
```

Rules the compiler enforces for you:

- You cannot ignore a `!T` result as a statement. That is a compile error.
- `oops` is only allowed in a spell whose return type is `!T`.
- For `!` (no value), use `peek _ = f() { ... } otherwise e { ... }`.

An uncaught `oops` at the top level prints `💥 main oopsed: <msg>` and exits with status 1.

## 10. Critters (structs)

```aryan
critter Pos { x: int, y: int }

p := Pos { x: 1, y: 2 }
shout(p)                         # Pos { x: 1, y: 2 }
shout(p.x + p.y)                 # 3

x := 10
y := 20
q := Pos { x, y }                # shorthand
shout(q)                         # Pos { x: 10, y: 20 }

brew r = Pos { x: 0, y: 0 }
r.x = 5
shout(r)                         # Pos { x: 5, y: 0 }
```

Critter names are Capitalized. They have value semantics like everything else, and a list of critters works with `table`:

```aryan
critter Fruit { name: str, price: float }
table([Fruit { name: "apple", price: 0.5 }, Fruit { name: "pear", price: 0.75 }])
```

## 11. Maps

Maps are written `{"a": 1}` with type `{str: int}`. Keys must be `int` or `str`. Iteration order is insertion order.

```aryan
brew ages = {"ann": 31, "bob": 25}
ages["cy"] = 40
ages["ann"] += 1
shout(ages)                      # {"ann": 32, "bob": 25, "cy": 40}
shout(ages["bob"])               # 25
shout(ages["zed"] ?? 0)          # 0
shout(ages.has("bob"))           # yep
shout("cy" in ages)              # yep
shout(ages.keys)                 # ["ann", "bob", "cy"]
shout(ages.values)               # [32, 25, 40]
ages.remove("bob")
```

`m[k]` returns `?V`. `m[k] += 1` on a missing key starts from the zero value, which makes counting trivial:

```aryan
ages["dee"] += 1                 # missing key starts at 0
shout(ages["dee"])               # 1
```

For counting things there is a builtin: `"to be or not to be".split.tally` gives `{"to": 2, "be": 2, "or": 1, "not": 1}`.

Loop over a map:

```aryan
chant k, v in ages { shout("{k} is {v}") }
chant k in ages { shout(k) }
```

`group_by` builds a map of lists:

```aryan
shout((1..=10) |> group_by(_ % 3))        # {1: [1, 4, 7, 10], 2: [2, 5, 8], 0: [3, 6, 9]}
```

## 12. Strings

Strings are UTF-8 and immutable. `len`, indexing, and slicing all count **characters**.

```aryan
s := "Hello, World"
shout(s.len)                     # 12
shout(s[0..5])                   # Hello
shout(s.upper)                   # HELLO, WORLD
shout(s.lower)
shout(s.replace("World", "Aryan"))
shout(s.contains("World"))       # yep
shout("World" in s)              # yep
shout(s.find("World"))           # 7
shout(s.starts_with("Hell"))     # yep
shout("ab".repeat(3))            # ababab
shout("abc".reverse)             # cba
shout("7".pad_left(3, "0"))      # 007
shout(["a", "b", "c"].join("-")) # a-b-c
shout("a,b,c".split(","))        # ["a", "b", "c"]
shout("one two  three".words)    # ["one", "two", "three"]
shout(ord("A"))                  # 65
shout(chr(97))                   # a
shout(fixed(3.14159, 2))         # 3.14
shout("ab" ++ "cd")              # abcd
```

`parse_int` and `parse_float` return results, `is_number` is a quick check:

```aryan
shout(parse_int("42") ?? 0)      # 42
shout(parse_int("nope") ?? 0)    # 0
shout(is_number("3.5"))          # yep
```

## 13. Files and CSV

File functions return results, so use `try` or `??`:

```aryan
try write_file("notes.txt", "alpha\nbeta\ngamma\n")
try append_file("notes.txt", "delta\n")
lines := try read_lines("notes.txt")
shout(lines)                     # ["alpha", "beta", "gamma", "delta"]
shout(exists("notes.txt"))       # yep
text := try read_file("notes.txt")
shout(text.lines.len)            # 4
```

CSV: `read_csv` gives `![[str]]` (the first row is the header). `parse_csv` does the same for a string, and `to_csv` goes the other way.

```aryan
rows := try read_csv("sales.csv")
header := rows[0]
data := rows.drop(1)
shout(header)
shout(data.len)
table(rows)                       # box-drawn table
try write_file("copy.csv", to_csv(rows))
```

`table` also accepts a list of critters or any `[[T]]`. `bars(labels, values)` prints a text bar chart.

User input and environment:

```aryan
line := input() ?? "no input"
shout("you said: {line}")
shout(args())                    # command-line arguments
shout(env("HOME") ?? "?")
```

## 14. Script mode vs main

A file can just be statements. That is **script mode**, and top-level code behaves like `spell main() -> !`, so `try` works right at the top:

```aryan
rows := try read_csv("data.csv")
shout(rows.len)
```

Or define an explicit entry point, with or without `-> !`:

```aryan
spell main() -> ! {
  rows := try read_csv("data.csv")
  shout(rows.len)
}
```

Pick one style per file: you cannot mix top-level statements with a `main` spell.

## 15. The CLI

```
aryan file.ary [args]          # compile + run (same as `aryan run file.ary`)
aryan run file.ary [args]
aryan build file.ary [-o out]  # native binary
aryan emit file.ary            # print generated C
aryan check file.ary           # type-check only
aryan -e 'shout(sum(1..=100))' # run a one-liner
```

- `aryan check` is the fast loop: it type-checks and prints friendly errors without invoking the C compiler.
- `aryan build prog.ary -o prog` leaves you a standalone native binary.
- `aryan emit prog.ary` shows the generated C, handy for curiosity and debugging.
- `ARYAN_CC` selects the C compiler (default `clang` if present, else `cc`). `ARYAN_CFLAGS` adds flags.

Compile errors are written to be useful:

```
💀 skill issue: unknown name `cuont`
 --> file.ary:4:9
  |
4 |   shout(cuont)
  |         ^
  = hint: did you mean `count`?
```

Reaching for habits from other languages gets a nudge, too: `let` points you to `x := 5`, `fn` to `spell`, `return` to `yeet`, `if` to `perhaps`, `while` to `spin`, `for` to `chant`, `true` to `yep`, `null` to `nothing`, `print` to `shout`.

Runtime panics report the line and exit with status 101:

```
💥 aryan panic (line 7): index 10 is out of bounds (length is 3) ...
```

---

Next: look up any function in the [standard library reference](stdlib.md), meet the [joke builtins](jokes.md), or peek under the hood in [internals](internals.md).
