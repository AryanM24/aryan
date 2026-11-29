# The Aryan Guide

This guide walks through the language one feature at a time. Every snippet is either a complete program or a fragment that you can paste into a `.aryan` file and run with `aryan file.aryan`, and the output in the comments is what the compiler printed when I ran it. For quick experiments you can use `aryan -e '...'` or the [REPL](#15-the-cli) (type `aryan` with nothing after it).

If you have never programmed, start with [Learn Aryan in a day](learn.md) instead. It goes slower, and this guide assumes you know what a loop and a function are.

Contents: [Basics](#1-basics) · [Functions](#2-functions-spells) · [Control flow](#3-control-flow) · [Collections](#4-collections) · [Lambdas and placeholders](#5-lambdas-and-placeholders) · [Pipelines](#6-pipelines) · [Vectorization and masks](#7-vectorization-and-masks) · [Optionals](#8-optionals) · [Results and errors](#9-results-and-errors) · [Critters](#10-critters-structs) · [Maps](#11-maps) · [Strings](#12-strings) · [Files and CSV](#13-files-and-csv) · [Script mode vs main](#14-script-mode-vs-main) · [The CLI](#15-the-cli)

If you want the precise grammar and typing rules instead of a tour, read [semantics.md](semantics.md).

---

## 1. Basics

Aryan has no semicolons. Statements are separated by newlines, and `#` starts a comment. `say` prints, and it takes several values separated by commas, which it prints with spaces between them:

```aryan
say "hello, world"
say "total:", 1 + 2, "items"      # total: 3 items
```

`say` has no brackets, but `say("hello")` works too, and so do `print` (the same thing), `shout` (the same thing, and the older name), and `whisper` (no newline at the end). `ask` reads a line from the person running the program, and it gives back an empty string when there is no input, so it never gets stuck:

```aryan
name = ask "What's your name? "
if name = "": name = "friend"
say "Hi, {name}!"
```

### Two sets of keywords

Aryan has a plain-English set of keywords and a playful set, and they are the same words to the compiler. I wrote the playful ones first (see [design.md](design.md#the-playful-keywords)) and added the plain ones in 1.2. You can mix them in one file, and the guide uses the plain ones.

| Plain | Playful |
|---|---|
| `if`, `else if` (or `elif`), `else` | `perhaps`, `otherwise perhaps`, `otherwise` |
| `for` | `chant` |
| `while` | `spin` |
| `break`, `continue` | `bail`, `skip` |
| `fn` | `spell` |
| `return` | `yeet` |
| `true`, `false` | `yep`, `nope` |
| `x = 5` | `brew x = 5` |

### Variables

Writing `x = 5` creates a variable, and writing `x = 6` later changes it. If you want a variable that can never change, write `x := 5` (or `summon x: int = 5`), and the compiler will refuse to let you assign to it:

```aryan
x := 5                 # cannot change
summon y: int = 7      # the same thing, with an explicit type
n = 0                  # can change
n += 1
n = n * 10
say x + y + n          # 22
```

Give a variable a type when the compiler cannot work it out, which is the case for an empty list or map:

```aryan
items: [int] = []
items.push(3)
counts: {str: int} = {}
counts["a"] += 1
say items, counts      # [3] {"a": 1}
```

A variable that you create inside a block (the body of an `if`, a loop, or a function) is gone when the block ends. The compiler says so when you hit it, and the fix is to create the variable before the block and change it inside:

```aryan
total = 0
for i in 1 to 5:
    total += i
say total              # 15
```

The types are `int` (64-bit, wraps on overflow), `float` (64-bit), `bool` (`yep` and `nope`), `str` (UTF-8, immutable), lists `[T]`, maps `{K: V}`, optionals `?T`, results `!T`, and your own critters.

Aryan never mixes `int` and `float` for you. If you write `1 + 1.5` the compiler stops you, because a silent conversion is a place where a number can change without you noticing. Convert on purpose:

```aryan
say 7 / 2                    # 3   (integer division truncates toward zero)
say to_float(7) / 2.0        # 3.5
say to_int(3.9)              # 3
say(-7 / 2)                   # -3
say(-7 % 3)                   # -1
say 2 ^ 10                   # 1024  (int ^ int gives an int)
say 2.0 ^ 0.5                # 1.4142135623730951
```

Integers wrap around when they overflow, so `9223372036854775807 + 1` is `-9223372036854775808`. Dividing by zero, taking a remainder by zero, and raising an `int` to a negative power are different: those panic with a message and exit code 101 instead of continuing with a wrong answer.

Bools print as `yep` and `nope` (even when you wrote `true` and `false`), whole floats keep their `.0`, and strings inside containers are quoted:

```aryan
say true                      # yep
say 3.0                      # 3.0
say "a"                      # a
say ["a", "b"]               # ["a", "b"]
```

A call's `(`, an index's `[`, and a binary `-` must stay on the same line as the thing before them. Otherwise the newline ends the statement and the next line starts a new one.

String interpolation takes any expression inside `{}`:

```aryan
name := "Ada"
xs := [1, 2, 3]
say "hi {name}, {xs.len} items, total {xs.sum}"   # hi Ada, 3 items, total 6
say "literal brace: \{ok}"                        # literal brace: {ok}
```

## 2. Functions (spells)

A function is written with `fn`, or `spell` if you prefer the playful word. The last expression in the body is its result:

```aryan
fn add(a: int, b: int) -> int {
  a + b
}

fn sq(x: int) = x * x        # one-liner, the return type is inferred (`=>` works too)

fn hello => say "hello!"  # no parameters, so the parentheses are optional

say add(2, 3)                # 5
say sq(9)                    # 81
hello()                         # hello!
```

Parameters always need a type annotation. The return type can be left out only on the one-line form. A function can also use a colon block, like Python:

```aryan
fn grade(score: int) -> str:
    if score >= 90: return "A"
    return "keep going"
say grade(95), grade(40)         # A keep going
```

Use `return` (or `yeet`) to return early:

```aryan
fn fib(n: int) -> int {
  if n < 2 { return n }
  fib(n - 1) + fib(n - 2)
}
say fib(20)                  # 6765
```

Every function can be called method-style, with the first argument in front of the dot, and a call with no other arguments can drop its parentheses. This is why `xs.sum`, `s.upper`, and `xs.len` work:

```aryan
fn double(x: int) = x * 2
say 5.double                 # 10
say double(5)                # 10
```

## 3. Control flow

Decisions use `if`, `else if`, and `else`. A block can be written three ways, and they all mean the same thing: on one line after a colon, on indented lines after a colon, or inside braces.

```aryan
x = 15
if x % 15 == 0: say "fizzbuzz"
else if x % 3 == 0: say "fizz"
else: say x

if x > 10:
    say "big"
    say "really big"

if x > 100 { say "huge" } else { say "not huge" }
```

Inside a condition (after `if`, `while`, or `for ... in`), a single `=` means "is equal to", so `if x = 15:` works. `==` works too, and so do `is` and `is not`. Anywhere outside a condition, `=` is assignment, which is why a call like `xs.filter(_ == 3)` needs the double one:

```aryan
name = "Ada"
if name = "Ada": say "hi Ada"
if name is not "Bob": say "you are not Bob"
say [1, 3, 3].filter(_ == 3)     # [3, 3]
```

The ternary form is `say x > 10 ? "big" : "small"`.

There are four kinds of loop:

```aryan
repeat 3 times: say "hi"              # the word `times` is optional

for i in 0..3 { say i }               # 0 1 2
for i in 1..=3 { say i }              # 1 2 3
for i in 1 to 3 { say i }             # 1 2 3  (`to` is the same as `..=`)

n = 3
while n > 0 {
  say n                               # 3 2 1
  n -= 1
}

for c in "hey" { whisper c }          # hey  (whisper prints without a newline)
say ""

for i, x in ["a", "b"] { say "{i}: {x}" }   # 0: a   1: b
```

`break` leaves a loop and `continue` moves to the next iteration:

```aryan
for i in 1..=10 {
  if i % 2 == 0 { continue }
  if i > 7 { break }
  say i                               # 1 3 5 7
}
```

Logic uses words and short-circuits: `a and b`, `a or b`, `not a`. `not` binds looser than a comparison, so `not a == b` means `not (a == b)`, and `??` binds tighter than a comparison, so `x ?? 0 > 2` means `(x ?? 0) > 2`. Membership uses `in`: `x in xs`, `k in m`, `"ab" in s`.

## 4. Collections

### Lists

```aryan
xs = [10, 20, 30]
xs.push(40)
say xs                        # [10, 20, 30, 40]
say xs[0]                     # 10
say xs[-1]                    # 40
say xs[1..3]                  # [20, 30]
say xs[..2]                   # [10, 20]
say xs[2..]                   # [30, 40]
xs[0] = 99
say xs.pop()                  # 40   (pop returns a ?T)
say xs.len                    # 3
```

Slices follow Python's rules and clamp to the list. A plain index does not clamp. If it is out of range the program panics with the line number and exits with code 101, and the message tells you to use `get(xs, i)` when you want a `?T` back instead.

`1..10`, `1..=10`, and `1 to 10` are ordinary lists of ints, and there are a few other ways to build one:

```aryan
say 1..=5                     # [1, 2, 3, 4, 5]
say range(0, 10, 3)           # [0, 3, 6, 9]
say fill(3, 0)                # [0, 0, 0]
say linspace(0.0, 1.0, 5)     # [0.0, 0.25, 0.5, 0.75, 1.0]
```

### Value semantics

When you assign or pass a list, you get a logical copy. Under the hood the copy is O(1) because lists are copy-on-write, so you never have to think about two names pointing at the same list:

```aryan
a = [1, 2, 3]
b := a
a.push(4)
say a                         # [1, 2, 3, 4]
say b                         # [1, 2, 3]
```

A spell that takes a list cannot change the caller's list. If you want something back, return it. [internals.md](internals.md#value-semantics-copy-on-write-reference-counting) explains the mechanism.

### Nested lists

```aryan
grid = [[0, 0], [0, 0]]
grid[1][0] = 5
say grid                      # [[0, 0], [5, 0]]
```

## 5. Lambdas and placeholders

A lambda is written `|params| expression` and captures the variables it uses by value. When you store a lambda in a variable the compiler cannot guess the parameter types, so you annotate them:

```aryan
inc := |x: int| x + 1
add := |a: int, b: int| a + b
k := 10
addk := |x: int| x + k
say inc(1)                    # 2
say add(2, 3)                 # 5
say addk(5)                   # 15
```

Inside a call to a builtin like `map` the compiler already knows the element type, so you can leave the annotation off. For short lambdas you can use `_` placeholders and let the parser build the lambda. A single `_` is the argument, and several `_` are the first, second, and later arguments in order:

```aryan
xs := [1, 2, 3, 4]
say xs.map(_ * 2)                    # [2, 4, 6, 8]
say xs.filter(_ > 2)                 # [3, 4]
say reduce(xs, 0, _ + _)             # 10
say xs.scan(0, _ + _)                # [1, 3, 6, 10]
say xs.any(_ > 3)                    # yep
say xs.count(_ % 2 == 0)             # 2
```

Placeholders can reach into fields:

```aryan
critter Person { name: str, age: int }
people := [Person { name: "Ada", age: 36 }, Person { name: "Alan", age: 41 }, Person { name: "Grace", age: 85 }]
say people.sort_by_desc(_.age).map(_.name)     # ["Grace", "Alan", "Ada"]
```

## 6. Pipelines

`a |> f(b)` means `f(a, b)` and `a |> f` means `f(a)`. This lets you read a chain of steps from left to right:

```aryan
total := (1..=100) |> filter(_ % 3 == 0) |> map(|x| x * x) |> sum
say total                                      # 112761
```

```aryan
"the quick brown fox jumps over the lazy dog" |> split |> map(len(_)) |> sum |> say   # 35
```

Pipelines and method calls mix freely:

```aryan
say "  Hello World  ".trim.lower.split.len        # 2
```

## 7. Vectorization and masks

Arithmetic on lists is applied element by element, like NumPy:

```aryan
xs := [1, 2, 3, 4, 5]
ys := [10, 20, 30, 40, 50]
say xs * 2                    # [2, 4, 6, 8, 10]
say xs + ys                   # [11, 22, 33, 44, 55]
say(-xs)                       # [-1, -2, -3, -4, -5]
say xs ^ 2                    # [1, 4, 9, 16, 25]
say xs > 3                    # [nope, nope, nope, yep, yep]
```

A comparison gives you a `[bool]` mask, and indexing a list with a mask keeps only the elements where the mask is `yep`:

```aryan
xs := [1, 2, 3, 4, 5]
say xs[xs > 3]                          # [4, 5]
mask := (xs > 1) and (xs < 5)
say xs[mask]                            # [2, 3, 4]
say sum(xs > 2)                         # 3  (sum of a [bool] counts the yeps)
```

Math builtins are listable, which means they map over a list when you give them one:

```aryan
say sqrt([1.0, 4.0, 9.0])               # [1.0, 2.0, 3.0]
say abs([-1, 2, -3])                    # [1, 2, 3]
```

Statistics are one word each:

```aryan
data := [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]
say data.mean                           # 5.0
say data.stddev                         # 2.0
say data.median                         # 4.5
say data.cumsum                         # [2.0, 6.0, 10.0, 14.0, 19.0, 24.0, 31.0, 40.0]
say data.normalize                      # min-max scaled to 0..1
```

## 8. Optionals

There is no `null`. A value that might be missing has type `?T`, and `nothing` is the empty case. Builtins like `first`, `get`, `pop`, `find`, `index_of`, and `m[k]` return optionals, which means the compiler makes you decide what happens when the value is not there.

```aryan
xs := [5, 6, 7]
say xs.first                  # 5
say xs.drop(9).first ?? -1    # -1  (the fallback after ??)
```

There are three ways to deal with a `?T`:

```aryan
m := {"a": 1}

# 1. fallback
say m["zzz"] ?? 0             # 0

# 2. peek: branch on presence
peek v = m["a"] {
  say "found {v}"             # found 1
} otherwise err {
  say "missing"
}

# 3. try: unwrap, or pass nothing up to the caller
fn first_double(xs: [int]) -> ?int {
  v := try xs.first
  v * 2
}
say first_double([4, 5])      # 8
say first_double(1..1)        # nothing  (1..1 is an empty list)
```

`??` is right associative, so `a ?? b ?? c` tries each in order.

## 9. Results and errors

There are no exceptions. A spell that can fail returns `!T`, which means a `T` or a failure with a message, or plain `!` when there is no value. You fail with `oops`:

```aryan
fn checked_div(a: int, b: int) -> !int {
  if b == 0 { oops "cannot divide {a} by zero" }
  a / b
}
```

You handle a result with `peek`, `??`, or `try`:

```aryan
fn checked_div(a: int, b: int) -> !int {
  if b == 0 { oops "cannot divide {a} by zero" }
  a / b
}

peek v = checked_div(10, 2) {
  say "ok {v}"                      # ok 5
} otherwise e {
  say "failed: {e}"
}

peek w = checked_div(1, 0) {
  say "ok {w}"
} otherwise e {
  say "failed: {e}"                 # failed: cannot divide 1 by zero
}

say checked_div(1, 0) ?? -1         # -1
```

`try` unwraps the value, or returns the failure from the current spell. It works inside any spell that itself returns `!T`, and at the top level of a script (see [section 14](#14-script-mode-vs-main)):

```aryan
fn parse_sum(a: str, b: str) -> !int {
  x := try parse_int(a)
  y := try parse_int(b)
  x + y
}
say parse_sum("20", "22") ?? 0      # 42
```

The compiler enforces three rules for you:

- You cannot ignore a `!T` by calling it as a statement. That is a compile error.
- `oops` is only allowed inside a spell whose return type is a `!T`.
- For a plain `!` (no value), use `peek _ = f() { ... } otherwise e { ... }`.

If a failure reaches the top of the program, it prints `💥 main oopsed: <msg>` to stderr and the program exits with status 1.

## 10. Critters (structs)

```aryan
critter Pos { x: int, y: int }

p := Pos { x: 1, y: 2 }
say p                         # Pos { x: 1, y: 2 }
say p.x + p.y                 # 3

x := 10
y := 20
q := Pos { x, y }                # shorthand when the variable names match
say q                         # Pos { x: 10, y: 20 }

r = Pos { x: 0, y: 0 }
r.x = 5
say r                         # Pos { x: 5, y: 0 }
```

Critter names start with a capital letter. They have value semantics like everything else, and a list of critters works with `table`:

```aryan
critter Fruit { name: str, price: float }
table([Fruit { name: "apple", price: 0.5 }, Fruit { name: "pear", price: 0.75 }])
```

```
┌───────┬───────┐
│ name  │ price │
├───────┼───────┤
│ apple │   0.5 │
│ pear  │  0.75 │
└───────┴───────┘
```

## 11. Maps

A map is written `{"a": 1}` and has the type `{str: int}`. Keys must be `int` or `str`, and iteration follows insertion order.

```aryan
ages = {"ann": 31, "bob": 25}
ages["cy"] = 40
ages["ann"] += 1
say ages                      # {"ann": 32, "bob": 25, "cy": 40}
say ages["bob"]               # 25
say ages["zed"] ?? 0          # 0
say ages.has("bob")           # yep
say "cy" in ages              # yep
say ages.keys                 # ["ann", "bob", "cy"]
say ages.values               # [32, 25, 40]
ages.remove("bob")
```

`m[k]` returns a `?V`. Using `m[k] += 1` on a missing key starts from the zero value, which makes counting easy:

```aryan
ages = {"ann": 31}
ages["dee"] += 1                 # a missing key starts at 0
say ages["dee"]               # 1
```

For counting things there is also a builtin: `"to be or not to be".split.tally` gives `{"to": 2, "be": 2, "or": 1, "not": 1}`.

You loop over a map with one or two names:

```aryan
ages := {"ann": 32, "cy": 40}
for k, v in ages { say "{k} is {v}" }     # ann is 32, then cy is 40
for k in ages { say k }                   # ann, then cy
```

`group_by` builds a map of lists:

```aryan
say((1..=10) |> group_by(_ % 3))        # {1: [1, 4, 7, 10], 2: [2, 5, 8], 0: [3, 6, 9]}
```

## 12. Strings

Strings are UTF-8 and immutable, and `len`, indexing, and slicing all count characters instead of bytes. This means `"héllo".len` is 5, but it also means that `s[i]` has to walk the string from the start, so it takes O(n) time.

```aryan
s := "Hello, World"
say s.len                     # 12
say s[0..5]                   # Hello
say s.upper                   # HELLO, WORLD
say s.lower                   # hello, world
say s.replace("World", "Aryan")   # Hello, Aryan
say s.contains("World")       # yep
say "World" in s              # yep
say s.find("World")           # 7
say s.starts_with("Hell")     # yep
say "ab".repeat(3)            # ababab
say "abc".reverse             # cba
say "7".pad_left(3, "0")      # 007
say ["a", "b", "c"].join("-") # a-b-c
say "a,b,c".split(",")        # ["a", "b", "c"]
say "one two  three".words    # ["one", "two", "three"]
say ord("A")                  # 65
say chr(97)                   # a
say fixed(3.14159, 2)         # 3.14
say "ab" ++ "cd"              # abcd
```

`parse_int` and `parse_float` return results, because the input is not always a number. `is_number` is the quick check:

```aryan
say parse_int("42") ?? 0      # 42
say parse_int("nope") ?? 0    # 0
say is_number("3.5")          # yep
```

## 13. Files and CSV

File functions return results, so you pair them with `try` or `??`. Treat everything you read from a file as untrusted, because the compiler checks types and not contents (see [safety.md](safety.md)).

```aryan
try write_file("notes.txt", "alpha\nbeta\ngamma\n")
try append_file("notes.txt", "delta\n")
lines := try read_lines("notes.txt")
say lines                     # ["alpha", "beta", "gamma", "delta"]
say exists("notes.txt")       # yep
text := try read_file("notes.txt")
say text.lines.len            # 4
```

`read_csv` gives a `![[str]]` where the first row is the header. `parse_csv` does the same for a string, and `to_csv` goes the other way. With this `sales.csv`:

```
region,item,amount
north,widget,12.50
south,widget,9.00
north,gadget,30.25
south,gadget,14.75
east,widget,8.00
```

you can write:

```aryan
rows := try read_csv("sales.csv")
header := rows[0]
data := rows.drop(1)
say header                     # ["region", "item", "amount"]
say data.len                   # 5
table(rows)
try write_file("copy.csv", to_csv(rows))
```

```
┌────────┬────────┬────────┐
│ region │ item   │ amount │
├────────┼────────┼────────┤
│ north  │ widget │  12.50 │
│ south  │ widget │   9.00 │
│ north  │ gadget │  30.25 │
│ south  │ gadget │  14.75 │
│ east   │ widget │   8.00 │
└────────┴────────┴────────┘
```

`table` also accepts a list of critters or any `[[T]]`, and `bars(labels, values)` prints a text bar chart. Numbers are right-aligned and text is left-aligned.

Here is how you read input, arguments, and the environment. `ask "prompt"` (section 1) is the friendly way to read a line, and `input()` is the plain version that gives a `?str`, so you choose what happens when there is no input:

```aryan
line = input() ?? "no input"
say "you said: {line}"
say args()                    # the command-line arguments, [] if there are none
say env("HOME") ?? "?"
```

## 14. Script mode vs main

A file can be nothing but statements. This is called script mode, and the top-level code behaves like the body of `fn main() -> !`, so `try` works right at the top:

```aryan
rows := try read_csv("data.csv")
say rows.len                  # 6
```

You can also write an explicit entry point:

```aryan
fn main() -> ! {
  rows := try read_csv("data.csv")
  say rows.len                # 6
}
```

Pick one style per file, because you cannot mix top-level statements with a `main` function.

## 15. The CLI

```
aryan                            open the interactive prompt
aryan new hello                  write hello.aryan with a starter program
aryan code.aryan [args]          compile and run (same as `aryan run code.aryan`)
aryan build code.aryan [-o out]  native binary
aryan emit code.aryan            print the generated C
aryan check code.aryan           type-check only
aryan -e 'say sum(1 to 100)'     run a one-liner
aryan help                       print this list
aryan version
```

- `aryan new hello` writes `hello.aryan` (you can also write `aryan new hello.aryan`) and tells you how to run it. It will not be a blank file, because a program that already runs is a better place to start than an empty one.
- `aryan check` is the fast loop. It type-checks and prints friendly errors without calling the C compiler.
- `aryan build prog.aryan -o prog` leaves you a standalone native binary.
- `aryan emit prog.aryan` prints the generated C, which is useful when you are curious or debugging.
- `ARYAN_CC` selects the C compiler (the default is `clang` if it is installed, otherwise `cc`) and `ARYAN_CFLAGS` adds flags.
- The old `.ary` extension and the old `aryan repl` command still work.
- If the first word is not a command and not a file, for example `aryan rnu code.aryan`, you get a message that there is no file called `rnu`, with a pointer to `aryan help`.

### The REPL

`aryan` with nothing after it gives you an interactive prompt (`aryan repl` does the same). A line that is a plain expression is shown for you, and anything else (a variable, a function, a loop) becomes part of the session. Blocks can span lines because the prompt keeps reading until the brackets balance.

```
aryan 1.2.0 repl. type code, `:reset` to start over, `:quit` to leave.
aryan> x = 4
aryan> x * 2
8
aryan> xs = [1, 2, 3]
aryan> xs.map(_ * 3)
[3, 6, 9]
aryan> say "hi"
hi
aryan> :quit
```

Aryan is a compiled language, so the REPL has no interpreter to fall back on. It keeps your session as a growing program, compiles the whole thing for each new entry, runs it, and prints only the output that is new. This keeps it faithful to the real compiler, and the cost is that every entry is a C compile (about a tenth of a second) and that anything with side effects, like reading a file or the clock, runs again. `:reset` clears the session, and an entry that crashes is dropped instead of being kept.

### The `--safe` flag

`aryan run --safe file.aryan` and `aryan build --safe file.aryan` compile the generated C with AddressSanitizer and UndefinedBehaviorSanitizer (`-fsanitize=address,undefined -fno-sanitize-recover=all`). If anything in the program touches memory it should not or hits undefined behaviour, it stops with a report instead of carrying on. The compiler tries `clang`, then `gcc`, then `cc`, and skips one that has no sanitizer runtime installed. Expect a slower program, so use `--safe` while developing and for tests. [safety.md](safety.md) explains what it protects against.

### Errors

Compile errors point at the problem and try to help:

```
💀 skill issue: unknown name `cuont`
 --> e1.aryan:2:5
  |
2 | say cuont
  |     ^
  = hint: did you mean `count`?
```

If you reach for a habit from another language you get a nudge. `let x = 5`, `var x = 5`, and `const x = 5` point you to `x = 5` (or `x := 5` if it should never change), `def` and `func` point you to `fn`, `class` and `struct` to `critter`, `null` and `None` to `nothing`, and `raise` and `throw` to `oops`. These hints only fire when another name follows, so a variable can still be called `var`. Words that other languages share with Aryan, like `if`, `for`, `while`, `return`, and `true`, are not habits any more, because they just work.

The compiler also explains the block rule from section 1. If you use a variable that was created inside an `if` or a loop after the block has ended, the hint says that it disappeared when the block ended and tells you to create it before the block.

Runtime panics report the line number and exit with status 101:

```
💥 aryan panic (line 2): index 10 is out of bounds (length is 3) - use get(xs, i) for a safe `?T`
```

---

Next, look up any function in the [standard library reference](stdlib.md), meet the [joke builtins](jokes.md), or read how the compiler works in [internals](internals.md).
