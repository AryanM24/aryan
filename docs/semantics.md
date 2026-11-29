# Aryan core semantics

This document specifies the core of the Aryan language: its lexical structure, grammar,
the rewrites the parser performs, the type system, and the run time behaviour. It was
written by reading the compiler source (`src/lexer.rs`, `src/parser.rs`, `src/ast.rs`,
`src/types.rs`, `src/codegen/*.rs`) and the C runtime (`src/runtime/*.c`), and by running
small programs to check the surprising parts. Where the implementation does something
odd, this document says what it does, and marks it as a "note" or lists it in section 6.

It is not a tutorial (see `guide.md`) and not a library reference (see `stdlib.md`).
Builtins appear only where they interact with the rules of the core language.

Conventions:

- `e`, `p` are expressions, `x`, `f` are names, `τ`, `σ`, `ρ`, `κ` are types.
- `Γ ⊢ e : τ` means "in environment Γ, e has type τ". `Γ ⊢ e ⇒ τ` means "e is accepted
  where a τ is expected" (it has type τ, or it can be coerced to τ, see 4.2).
- "The compiler" is the Rust program in `src/`. Aryan is compiled to C, so many run time
  facts are really facts about the generated C and the runtime in `src/runtime/`.
- A "spell" is a function, a "critter" is a struct, "oops" is a failure value.

---

## 1. Lexical structure

### 1.1 Source text

A source file (extension `.aryan`; `.ary` is still accepted) is UTF-8 text, read as a sequence of Unicode characters. Whitespace is any
character for which Rust's `char::is_whitespace` is true. It separates tokens and is
otherwise ignored, except for the newline rule in 1.7.

A comment starts at `#` and runs to the end of the line. There are no block comments. A
`#` inside a string literal is just a character of the string.

### 1.2 Identifiers and keywords

```
identifier = ( ASCII letter | "_" ) { ASCII letter | ASCII digit | "_" }
```

Identifiers are ASCII only. A non-ASCII letter outside a string is a compile error
("doesn't know the symbol"). The single character `_` is a legal identifier token. It is
used by placeholder lambdas (3.4) and as the "no name" in `peek _ = ...`.

Keywords (22 spellings of 21 words plus aliases), which can never be used as names:

```
spell summon brew yeet perhaps otherwise spin chant in bail skip
yep nope nothing oops try peek critter and or not
```

Plain-English aliases, handled in the lexer (they produce the same token as the Aryan word):

| alias | same as | alias | same as |
|---|---|---|---|
| `if` | `perhaps` | `return` | `yeet` |
| `else` | `otherwise` | `break` | `bail` |
| `while` | `spin` | `continue` | `skip` |
| `for` | `chant` | `true` / `false` | `yep` / `nope` |
| `fn` | `spell` | | |

Two words have no Aryan twin and are keywords of their own: `elif` (`elif c B` is
`otherwise perhaps c B`) and `is` (comparison, 2.4). So `if`, `else`, `elif`, `while`, `for`,
`return`, `break`, `continue`, `true`, `false`, `fn` and `is` cannot be used as names either.

Builtin names (`len`, `sum`, ...) are ordinary identifiers, not keywords. A user spell with
the same name as a builtin shadows it completely (a user `spell len(x: int)` makes
`"abc".len` call the user spell and fail to type check).

A few "habit words" from other languages (`let var const mut func def function struct class
match switch raise throw`) are ordinary identifiers to the lexer. The parser rejects them
only at the start of a statement when the next token is an identifier (`let x = 5`). Anywhere
else they are plain names, so `var = 7` or `let + 1` are fine.

The contextual words `to`, `times`, `repeat`, `say`, `print`, `ask` are identifiers too;
they only have special meaning in the positions described in 2.5.

Names beginning with `__p`, `__a`, `__b` or `__l` are used internally (placeholder
parameters, wrappers around named spells, temporaries). Do not use them.

Critter names must start with an uppercase ASCII letter (checked after parsing). A critter
literal `Name { ... }` is only recognised when the name starts with an uppercase letter.

### 1.3 Numbers

```
int_lit   = digit { digit | "_" }
float_lit = digit { digit | "_" } "." digit { digit | "_" }
```

- Underscores are dropped. They may appear anywhere after the first digit, so `1_000` and
  `1__0` are both fine.
- An int literal must fit in `i64`: the maximum is `9223372036854775807`. There are no
  negative literals; `-5` is unary minus applied to `5`. As a result the value
  `-9223372036854775808` cannot be written directly. Use `-9223372036854775807 - 1`.
- A float literal needs digits on both sides of the dot. `1.` is the int `1` followed by a
  dot, so `5.max(3)` is a method call on the int 5. `.5` is not a literal.
- There is no exponent notation (`1e5` lexes as `1` then the identifier `e5`), no hex, no
  octal, no binary.

### 1.4 Strings

A string literal is `"` ... `"` on a single line. A raw newline or end of file before the
closing quote is an error. Escapes:

| escape | meaning |
|---|---|
| `\n` `\t` `\r` `\0` | newline, tab, carriage return, NUL |
| `\\` `\"` | backslash, double quote |
| `\{` `\}` | literal braces |

Any other escape is an error. A bare `}` that is not closing an interpolation is a literal
`}`. A bare `{` always starts an interpolation.

**Interpolation.** `{ code }` inside a string embeds an expression. The lexer collects the
raw characters up to the matching `}`, counting nested `{` and `}`. It does not look at
quotes inside, so a nested string literal works (`"a{ "q" }b"`), but a brace character
inside such a nested string upsets the count. The code is lexed and parsed again as an
expression, and the whole code must be consumed. An empty `{}` (or only spaces) is an
error. The value of each embedded expression is turned into text with the display rules
in 5.8 (so `"{xs}"` shows a list, and a `str` is inserted unquoted).

### 1.5 Operators and punctuation

The lexer takes the longest match:

```
(  )  {  }  [  ]  ,  :  .
:=  =  ==  !=  <  <=  >  >=
+  -  *  /  %  ^  ++
+=  -=  *=  /=  %=
..  ..=  ->  =>  |  |>  ?  ??  !
```

Notes:

- `|>` is always lexed greedily, so a lambda whose parameter list is directly followed by
  `>` must have a space.
- `||` is two `|` tokens, so `|| e` is a lambda with no parameters.
- `??` is one token, so `??T` is not a valid type (nested options cannot be written).
- There is no `^=`, no `&`, no `;`, no `!` as an operator (the parser reports "aryan writes
  `not`"). Any other character is an error.

### 1.6 Token summary

`int`, `float`, `str` (with interpolation parts), identifier, the keywords and aliases (above), the
punctuation above, and end of file.

### 1.7 The same-line rule (newlines)

Aryan has no statement terminator. Statements just follow each other. To keep that
unambiguous, a token is treated as a continuation of the previous expression only if it is
on the same line as the token before it, in these cases:

| token | continues the previous expression as | otherwise |
|---|---|---|
| `(` | call arguments (after a name, or after `.name`) | starts a new parenthesised expression |
| `[` | index or slice (after any postfix expression) | starts a list literal |
| `{` | critter literal (after a capitalised name, outside conditions) | starts a block or a map literal |
| `-` | binary minus | unary minus, usually the start of a new statement |

Also, `yeet` takes a value only if the next token is on the same line and is not `}`, and
in a type `!` takes an inner type only if that type starts on the same line.

Everything else continues across newlines. This is how multi-line chains work:

```
total := xs
  |> filter(_ > 0)
  |> sum
name := line
  .trim
  .upper
```

The flip side is a gotcha: a line that begins with any binary operator other than `-`
continues the previous line. After `a := 1`, a following line `+ 2` makes it `a := 1 + 2`,
while a following line `- 2` is a separate statement.

---

## 2. Grammar

EBNF notation: `{ x }` is zero or more, `[ x ]` is optional, `|` is alternation, quoted
text is a token. This grammar describes what the parser accepts. Some accepted programs are
rejected later by the type checker (for example `spell` inside a block is rejected by the
parser, but `oops` in a spell that cannot fail is rejected by the checker).

### 2.1 Top level

```
program    = { item } EOF ;
item       = spell_def | critter_def | stmt ;
```

`spell` starts a `spell_def` only when the next token is an identifier. Anything else that
is not `spell` or `critter` is parsed as a statement. These top-level statements make up
the program in "script mode" (3.5). Spells and critters can only be defined at the top
level; a `spell` inside a block is an error, and `critter` inside a block is a parse error.

```
critter_def = "critter" IDENT "{" { IDENT ":" type [ "," ] } "}" ;

spell_def   = ( "spell" | "fn" ) IDENT [ "(" [ param { "," param } [ "," ] ] ")" ]
              [ "->" type ]
              ( block | "=>" expr | "=" expr ) ;
param       = IDENT ":" type ;
```

Commas between critter fields are optional. Parameters need type annotations. The
parentheses of a spell with no parameters are optional (`spell hi => shout("hi")`).

### 2.2 Types

```
type = "?" type                       (* optional *)
     | "!" [ type ]                   (* result; bare "!" means "can fail, no value" *)
     | "[" type "]"                   (* list *)
     | "{" type ":" type "}"          (* map *)
     | "spell" "(" [ type { "," type } ] ")" [ "->" type ]
     | IDENT ;                        (* int float bool str, or a critter name *)
```

For `!`: the inner type is read only if the next token is on the same line and is an
identifier, `?`, `!`, `[`, `spell`, or a `{` whose third token is `:` (a map type). This is
what lets `-> ! {` be a result type followed by a block, while `-> !{str: int} {` is a
result of a map. A spell type without `->` returns no value.

### 2.3 Statements

```
block   = "{" { stmt } "}"
        | ":" stmt                      (* one statement on the same line *)
        | ":" stmt { stmt } ;           (* statements on later lines, indented deeper *)

stmt    = let | assign | exprstmt | yeet | oops | if | while | for
        | "bail" | "skip" | peek ;

let     = ( "summon" | "brew" ) IDENT [ ":" type ] ( "=" | ":=" ) expr
        | IDENT ":=" expr
        | IDENT ":" type "=" expr ;       (* mutable, typed *)

assign  = expr assign_op expr ;
assign_op = "=" | "+=" | "-=" | "*=" | "/=" | "%=" ;

exprstmt = expr ;
yeet    = "yeet" [ expr ] ;           (* value present iff on the same line, not "}" *)
oops    = "oops" expr ;

if      = "perhaps" cond block [ "otherwise" ( if | block ) | "elif" cond block ... ] ;
repeat  = "repeat" cond [ "times" ] block ;    (* "repeat" not followed by "(" *)
while   = "spin" cond block ;
for     = "chant" IDENT [ "," IDENT ] "in" cond block ;
peek    = "peek" IDENT "=" cond block [ "otherwise" [ IDENT ] block ] ;
```

- `summon` makes an immutable binding and `brew` a mutable one. `x := e` is the same as
  `summon x = e` and cannot carry a type annotation. `summon x := e` is also accepted.
- A statement that starts with an expression is an assignment if an assignment operator
  follows, and an expression statement otherwise. Whether the left side is assignable is
  checked later (4.4).
- `cond` is an `expr` parsed in "no critter literal" mode: a capitalised name followed by
  `{` is a variable and the `{` starts the block. The mode is switched off again inside
  parentheses, brackets, map literals, call arguments, index brackets and lambda bodies.
  It is not switched off inside the branches of a `?:` that is not parenthesised.
  Parenthesise a critter literal in a condition: `perhaps (P { x: 1 }).x == 1 { ... }`.
- Inside a `cond` (including everything nested in parentheses, but not inside blocks), a
  single `=` at comparison level means `==`: `if x = 5:` is `if x == 5:`. The same holds
  inside any parenthesised expression and any call argument list, wherever they appear,
  because nothing can be assigned there: `xs.filter(_ = 2)` keeps the 2s. A second `=` on
  the right of an assignment (`ok = x = 4`) is still an error.
- `peek` uses `=` only (not `:=`). After `otherwise`, an identifier before the block names
  the error value.

### 2.4 Expressions

Precedence, from lowest to highest binding. All binary operators are left associative
unless stated.

| level | operators | associativity | notes |
|---|---|---|---|
| 1 | `\|>` | left | right side must be a call `f(args)` or a bare name `f` |
| 2 | `c ? a : b` | right | `c` is an `or`-level expression; `a` and `b` are level 2 expressions (no `\|>`) |
| 3 | `or` | left | |
| 4 | `and` | left | |
| 5 | `not` (prefix) | right | its operand is a level 6 expression, so `not a == b` is `not (a == b)` |
| 6 | `==` `!=` `<` `<=` `>` `>=` `in` `is` `is not` (and `=` inside a `cond`) | left | same level, so `a < b < c` is `(a < b) < c`; `a is b` is `a == b`, `a is not b` is `a != b` |
| 7 | `??` | right | tighter than comparisons: `x ?? 0 > 2` is `(x ?? 0) > 2` |
| 8 | `..` `..=` `to` | none | at most one per expression; operands are level 9; `a to b` (same line) is `a..=b` |
| 9 | `+` `-` `++` | left | `-` is binary only on the same line |
| 10 | `*` `/` `%` | left | |
| 11 | prefix `-` `try` (and `not` in operand position) | right | operand is a level 11 expression |
| 12 | `^` | right | base is a postfix expression, exponent is a level 11 expression |
| 13 | postfix `.name` `.name(args)` `[...]` | left | |

Consequences worth knowing:

- Unary `-` and `try` bind tighter than every binary operator except `^`. So `-2 ^ 2` is
  `-(2 ^ 2)`, and `2 ^ -1` parses. `a ^ b ^ c` is `a ^ (b ^ c)`.
- `not` is loose: `not a == b` is `not (a == b)` and `not a and b` is `(not a) and b`.
  Where an operand is expected (`a == not b`, `a and not b`) it still works as a prefix.
- `try f(x) + 1` is `(try f(x)) + 1`, and `try x ?? y` is `(try x) ?? y`.
- `??` is tighter than comparison and looser than `..` and arithmetic: `x ?? 1 + 2` is
  `x ?? (1 + 2)`, `x ?? 5 ?? 6` is `x ?? (5 ?? 6)`.
- `..` is tighter than comparisons and looser than `+`: `1..n + 1 == xs` is
  `(1..(n + 1)) == xs`.
- `|>` is the loosest: `a + b |> f` is `f(a + b)`.

```
expr_postfix = primary { "." IDENT [ args ]      (* args must start on the same line *)
                       | "[" index "]" } ;       (* "[" must be on the same line *)

index   = expr | ".." [ expr ] | "..=" [ expr ] ;   (* "a..b", "a..", "..b", ".." all allowed *)

primary = INT | FLOAT | STRING | "yep" | "nope" | "nothing"
        | IDENT [ args | struct_lit | command_args ]
        | "(" expr ")"
        | "[" [ expr { "," expr } [ "," ] ] "]"                     (* list *)
        | "{" [ expr ":" expr { "," expr ":" expr } [ "," ] ] "}"   (* map; "{}" is an empty map *)
        | "|" [ param_l { "," param_l } ] "|" ternary_level_expr     (* lambda *)
        ;
command_args = expr { "," expr } ;
              (* only for the names say shout whisper print ask, when the next token is on
                 the same line and starts a value: string, number, identifier, yep nope
                 true false nothing, "[", "{", "|", or "not"; also "(" when there is a space
                 between the name and "(", and "-" when there is a space before it and none
                 between it and the value *)
param_l = IDENT [ ":" type ] ;
args    = "(" [ expr { "," expr } [ "," ] ] ")" ;
struct_lit = "{" { IDENT [ ":" expr ] [ "," ] } "}" ;    (* shorthand "P { x, y }" *)
```

- A range with a missing end (`a..`) is parsed wherever the next token is `]`, `)`, `,` or
  end of file, but only accepted by the checker inside `[...]`. A range with a missing
  start only parses inside `[...]`.
- The body of a lambda is a level 2 expression (ternary and below). It extends as far to
  the right as it can, up to a `|>`, `)`, `,` or `]`. So `|x| x |> f` is
  `(|x| x) |> f`, which is an error.
- Calls: `name(args)` needs `(` on the same line as the name. A method call is
  `expr.name(args)`. `expr.name` without parentheses is a field access or a zero-argument
  call (3.2).
- `expr_stmt` allows any expression, including a bare name, but a bare spell name is just
  a function value and is not called (see 3.6).

---

## 3. What the parser rewrites

The parser produces a small AST (`ast.rs`). A few constructs are rewritten on the way. The
compiler never sees the original form.

### 3.1 Bindings

`x := e` becomes `Let { name: x, mutable: false, ty: none, value: e }`, exactly as
`summon x = e`. `brew x = e` is the same with `mutable: true`. The initial value is
compiled before the name is declared, so `x := x + 1` refers to the previous `x`.
Redeclaring a name in the same scope is allowed and silently shadows the old one. There is
no "unused" or "already defined" error for locals.

### 3.2 Method calls and zero-argument calls

- `x.f(a, b)` becomes `f(x, a, b)`. Name resolution is the same as for a plain call (4.5):
  a local variable holding a spell value, then a user spell, then a builtin.
- `x.f` with no parentheses is a field access if `x` is a critter that has a field `f`
  (the field wins over any spell or builtin of the same name). Otherwise, if `f` is a user
  spell or a builtin, it means `f(x)`. Otherwise it is an error. Note that a local
  variable holding a lambda can be used as `x.f(...)` but not as `x.f`.
- A newline before the `.` is allowed.

### 3.3 Pipelines

`a |> f(b, c)` becomes `f(a, b, c)`. `a |> f` becomes `f(a)`. The right side must be a call
or a bare name (a method call such as `a |> b.f(c)` is rejected). The pipeline is
left associative: `a |> f |> g(x)` is `g(f(a), x)`. A bare name that is a local spell value
works too.

### 3.4 Placeholder lambdas

`_` inside the arguments of a call turns that argument into a lambda. The exact rule
(`args()` and `rename_placeholders` in `parser.rs`):

1. Arguments are processed one at a time, after the argument has been fully parsed. Inner
   calls have therefore already been processed.
2. If the argument is exactly the single name `_`, nothing happens. The `_` stays a plain
   variable reference and is picked up by an enclosing call, if any.
3. Otherwise the argument expression is scanned in source order (receiver before
   arguments, left operand before right, condition before branches, interpolations in
   order). Each free `_` is renamed to a fresh parameter `__p1`, `__p2`, ... in the order
   found. The scan does not enter explicit lambdas (`|x| ...`), because those have their
   own scope.
4. If at least one `_` was found, the argument becomes `|__p1, ..., __pn| arg`, with no
   type annotations.

So normally every `_` is a separate parameter: `_ + _` has two parameters. There is one
exception, decided by the type checker: when the spell is expected to take exactly one
value (as in `map`, `filter` and `sort_by`), all the `_` in that argument are that one
value, so `xs.map(_ * _)` squares each item. `reduce` passes two values, so in
`reduce(xs, 0, _ + _)` each `_` is separate. Examples:

```
xs.map(_ * 2)            xs.map(|a| a * 2)
reduce(xs, 0, _ + _)     reduce(xs, 0, |a, b| a + b)
xs.sort_by(_.age)        xs.sort_by(|a| a.age)
xs.map(f(_))             xs.map(|a| f(a))        (* inner f sees a bare "_", defers to map *)
xs.map(f(_ + 1))         xs.map(f(|a| a + 1))    (* inner f takes the lambda *)
xs.map("{_}!")           xs.map(|a| "{a}!")
```

The scope is therefore "the nearest enclosing call or method call whose argument is not
exactly `_`". A `_` that is not inside any call argument is a compile error ("`_` only
works inside a spell's arguments"). That includes `_` in a list literal or parentheses
outside a call, and `_` inside an explicit lambda body that is not itself inside a nested
call (`xs.map(|x| _ + x)` is an error). `xs.map(_)` is an error too (a bare `_` is never an
identity function).

In a pipeline, placeholders in the right-hand call are scoped to that call only, since the
left side is inserted after the call has been processed.

Placeholder lambdas have no parameter types. The types come from the context (4.6); if
there is none the compiler says "can't tell the type of `_` here".

### 3.5 Script mode

All top-level statements, in source order, become the body of a synthesised
`spell main() -> !`. Spells and critters can appear between statements; they are visible
everywhere, wherever they are written. Consequences:

- Top-level variables are locals of `main`. Spells cannot see them. There are no globals.
- `try` and `oops` work at the top level (the implicit `main` can fail).
- `yeet` with no value at the top level ends the program successfully. `yeet v` is an
  error.
- If a file has top-level statements and also defines `spell main`, that is a compile
  error.
- If a file has no top-level statements and no `main`, an empty `main` is added: the
  program does nothing and exits 0 (a "library" file).
- An explicit `main` must take no parameters and return nothing or `!`.

### 3.6 Arrow spells

`spell f(ps) [-> T] => e` is parsed as a spell whose body is the single statement
`yeet e`, flagged `arrow`. If `-> T` is omitted, the return type is inferred (4.12).
Without parentheses, `spell hi => e` has no parameters. To call it you must write `hi()`.
Writing just `hi` (as a statement or a value) names the spell as a function value and does
nothing when used as a statement.

### 3.7 Small rewrites

- `perhaps a { } otherwise perhaps b { } otherwise { }` is nested ifs: the `else` block of
  the first `if` is a block containing the second.
- `P { x, y }` is `P { x: x, y: y }`.
- `t op= e` is `t = t op e`, with the place `t` evaluated once and `e` evaluated first
  (5.3).
- A string with interpolations is a concatenation of its parts. Each embedded expression is
  converted to text as in `str(e)`.
- The beginner-friendly surface syntax is described in 3.8.
- `chant i in a..b` and `chant i in a..=b`, with a literal two-ended range as the iterable,
  loop over integers directly without building a list.

### 3.8 Beginner layer

Release 1.2 adds a layer of surface syntax so that short programs read like plain English or
like Python. It is purely syntactic: every form below is rewritten by the lexer or parser into
the core forms above, and the type system and run time are unchanged.

- **Aliases.** `if else elif while for return break continue true false fn` (1.2).
  `elif c B` is `otherwise perhaps c B`.
- **Colon blocks.** A block may be `:` instead of `{ ... }`. After the `:`, either one
  statement on the same line, or statements on the following lines. The indentation of the
  line holding the `:` is the column of its first token. The block consists of the
  statements whose first tokens are at a column greater than that, and ends at the first
  token at that column or less (or at end of file). An empty colon block is an error
  ("expected an indented block after `:`"). Both block forms can be mixed in one file. No
  tab or space counting is done beyond token columns.
- **Comparison words.** In a condition (the part parsed as `cond`: `if`/`while`/`elif`
  conditions, the iterable of `for`, the value of `peek`, the count of `repeat`), a single
  `=` at comparison level means `==`. Anywhere, `a is b` is `a == b` and `a is not b` is
  `a != b`, at comparison level (same precedence and associativity as `==`).
- **Inclusive ranges.** `a to b`, with `to` on the same line as `a`, at range level, is
  `a..=b`. `to` is otherwise an ordinary name.
- **Typed variable.** `x: T = e` declares a mutable variable of type `T`, like
  `brew x: T = e`.
- **Implicit declaration.** A plain assignment `x = e` where no variable `x` is in scope
  and `x` is not a user spell declares a mutable `x` in the current block, like
  `brew x = e`. If `x` exists, it is the ordinary assignment (and needs a mutable `x`).
  Such a variable ends with its block, like any other, and a later use of the name outside
  the block gives an "unknown name" error with a hint that the name was created in a block
  that has ended. (Compound `x += e` does not declare.)
- **Repeat.** `repeat N [times] B` is `chant __repeat in 0..N B`. `repeat` is special only
  when not followed by `(`, so the builtin `repeat(s, n)` still works. The count `N` is a
  `cond` expression, so `repeat 3 times:` parses.
- **Short spells.** `fn f(x: int) = e` is `spell f(x: int) => e`. The `=` form also works
  after `spell`. The parameter list may be omitted when empty.
- **Commands without parentheses.** In an expression, when one of the names `say`, `shout`,
  `whisper`, `print`, `ask` is followed, on the same line, by a token that starts a value
  (string, int, float, identifier, `yep`/`nope`/`true`/`false`, `nothing`, `[`, `{`, `|`,
  `not`), the rest of the line is a comma-separated list of full expressions (including
  `|>`) used as the call arguments: `say "total", n + 1` is `say("total", n + 1)` and
  `say xs |> sum` is `say(sum(xs))`. A `(` starts the arguments only when there is a space
  after the name, so `say (1 + 2) * 3` prints 9 while `say(1)` is an ordinary call. A `-`
  starts them only when it is glued to the value (`say -x`). A bare `say`, `shout` or
  `print` on its own line (and not a variable) is the call with no arguments, which prints
  an empty line.
- **Habit words.** `let var const mut func def function struct class match switch raise
  throw` give their "that isn't aryan" error only at the start of a statement when followed
  by an identifier. Elsewhere they are ordinary names.

Typing and run time of the commands (they are builtins, 4.5):

- `say`, `shout`, `print` take any number of arguments of any showable type (anything but
  `!T` and void), convert each by the display rules (5.8), join them with single spaces
  and print them followed by a newline. `whisper` does the same without the newline. With
  no arguments, `shout()` prints an empty line, `whisper()` prints nothing. The type is
  void.
- `ask(prompt)` (`prompt` optional, any showable value) prints the prompt without a newline
  and returns the next line of input as a `str`, or `""` at end of input. Its type is
  `ask : (any?) -> str`, in contrast to `input() -> ?str`.

---

## 4. Type system

### 4.1 Types

```
τ ::= int | float | bool | str
    | S                       critter (struct) named S
    | [τ]                     list
    | {κ: τ}                  map, with κ ∈ { int, str }
    | ?τ                      optional: nothing, or a τ
    | !τ                      result: a τ, or an oops carrying a str message
    | !                       result with no value (written `!`, internally !void)
    | spell(τ1, ..., τn) -> ρ     function value (ρ may be absent: no result)
```

There are two internal types that cannot be written. `void` is the type of an expression
that produces no value (calls to `shout`, `push`, spells with no return type). `nothing` is
the type of the literal `nothing` before context decides which `?τ` it is. Types are
compared structurally. There is no subtyping, no generics for user code, no implicit
numeric conversion, and no type inference across statements beyond what is described below.
Map keys must be `int` or `str`. Critters may not contain themselves directly (also not
through `?S`); use a list (`kids: [Node]`).

`?!τ`, `!?τ` and `?[τ]` are all writable. `??τ` is not (lexed as `??`).

### 4.2 Coercions

There are exactly three implicit conversions, applied only at "checking positions":

```
 Γ ⊢ e : τ                 Γ ⊢ e : τ                 
 ───────────  [C-Opt]      ───────────  [C-Res]      ──────────────────  [C-Nothing]
 Γ ⊢ e ⇒ ?τ                Γ ⊢ e ⇒ !τ                Γ ⊢ nothing ⇒ ?τ

 Γ ⊢ e : τ
 ───────────  [C-Id]
 Γ ⊢ e ⇒ τ
```

So `T → ?T`, `T → !T`, and `nothing → ?T`. Nothing else converts: not `?T → !T`, not
`!T → ?T`, not `int → float`, not `[T] → [?T]`, and only one level of wrapping.

Checking positions (where `⇒` is used): annotated `summon`/`brew`, assignment right sides,
arguments to user spells and to spell values, `yeet` and implicit return values, critter
literal fields, list literal elements and map values (against the element type fixed by
context or by the first element), ternary branches, the right side of `??`, `if`/`spin`
conditions (against `bool`), the `oops` message (against `str`), and loop bounds (against
`int`). Builtins check their arguments with their own rules (Appendix A), mostly without
coercion, and a few accept an `int` where a `float` is needed (`sqrt`, `fixed`, `ratio`,
`linspace`, `percentile`, `pow`'s float rules).

Alongside `⇒`, the compiler passes an "expected type" hint down into `nothing`, `[]`, `{}`,
lambdas, ternary branches and list/map literals. A hint never changes a type by itself. It
just lets those forms be typed.

### 4.3 Literals, names, scopes

```
 ────────────  ────────────────  ──────────────────────  ────────────────
 n : int       f : float          yep, nope : bool        "..." : str

 Γ(x) = (τ, m)
 ─────────────                       each embedded e in "...{e}..." must have a
 Γ ⊢ x : τ                           displayable type: anything except `!τ` and void
```

Name lookup goes through the blocks of the current spell, then, inside a lambda, through
the enclosing spell's blocks and enclosing lambdas. A variable found outside the lambda is
captured by value (4.8).

If `x` is not a local but is a user spell `f(τ1..τn) -> ρ`, then `x : spell(τ1..τn) -> ρ`.
A builtin name used as a value is accepted only where the expected type is a spell type
(`xs.map(str)`, `xs.map(upper)`); the compiler wraps it in a lambda of the expected shape.

Scoping is lexical and block structured. A declaration is visible from the next statement
to the end of its block. Parameters, loop variables, `peek` binders and lambda parameters
are always immutable.

### 4.4 Binding and assignment

```
 Γ ⊢ e : τ     τ ∉ { nothing, void }
 ──────────────────────────────────────────         x := e,  summon x = e,  brew x = e
 Γ' = Γ, x : (τ, immutable | mutable)

 Γ ⊢ e ⇒ T
 ─────────────────────────────         summon x: T = e,  brew x: T = e
 Γ' = Γ, x : (T, ...)
```

The initial value of a binding is always compiled with the expected type available, so
`brew xs: [int] = []` and `summon x: ?int = nothing` work, while `x := nothing` and
`xs := []` are errors.

**Places.** A place is a variable, or `p.f` or `p[i]` where `p` is a place (and, for
indexing, `p` is a list or a map; strings cannot be assigned into). The root of a place is
its variable.

```
 p a place with root x      Γ(x) = (_, mutable)
 Γ ⊢ p : τ                  Γ ⊢ e ⇒ τ
 ──────────────────────────────────────────         p = e
 ok

 Γ ⊢ p : τ     Γ ⊢ e : ρ     (τ op ρ) : σ     σ ⇒ τ
 ──────────────────────────────────────────────────         p op= e
 ok
```

The mutability rule: a whole place path is assignable if and only if its root variable was
declared with `brew`. The path may go through fields, list indexes and map indexes, to any
depth (`grid[i][j] += 1`, `p.tags[0] = "z"`). Parameters, loop variables, `peek` binders
and captured variables are immutable, so they cannot be roots. Assigning to the root of a
non-place (`f().x = 1`) is an error.

An assignment `x = e` with a bare variable target that is not in scope (and not a spell)
is not an error. It declares `x` as in `brew x = e` (3.8).

Place typing for indexes: `p[i]` for a list needs `i : int` and gives the element type. For
a map it needs `i ⇒ κ` and gives the value type `τ` (not `?τ`). Assigning to `m[k]` creates
the entry if it is missing; for `m[k] op= e` and for `m[k].f = ...` or `push(m[k], v)`, a
missing entry is first created holding the zero value of the value type (0, 0.0, nope,
empty string, empty list/map, all-zero critter, nothing). Assigning to a list index that is
out of range panics (it never grows the list).

The mutating builtins `push`, `pop`, `clear` and `remove` take a place as their first
argument and apply the same mutability rule. `xs.push(v)` is the same as `push(xs, v)`.

### 4.5 Calls

```
 f : spell(τ1..τn) -> ρ     Γ ⊢ ei ⇒ τi   (1 ≤ i ≤ n)
 ───────────────────────────────────────────────────         f(e1, ..., en)
 Γ ⊢ f(e1..en) : ρ
```

Resolution order for `f(args)` (and `x.f(args)`):

1. A local variable named `f` whose type is a spell type. (A local of another type with the
   same name is skipped, so `sum := 3; sum(xs)` still calls the builtin.)
2. A user spell named `f`.
3. A builtin named `f`.

Arity must match exactly. There are no default arguments, no overloading, and no
variadics. A user spell and a builtin with the same name: the user spell wins everywhere.

If `ρ` is `void`, the call is only usable as a statement.

### 4.6 Lambdas

```
 expected: spell(τ1..τn) -> ρ    (or no expectation)
 τi' = annotation of xi, if given;  otherwise τi  (error if there is no expectation)
 Γ, x1 : (τ1', imm), ..., xn : (τn', imm) ⊢ e : σ
 σ ⇒ ρ   (only if ρ is present and not void)
 ───────────────────────────────────────────────────────────────
 Γ ⊢ |x1, ..., xn| e : spell(τ1', ..., τn') -> σ'      where σ' = ρ if expected, else σ
```

- The body is a single expression. It cannot use `try` (compile error) or `yeet`
  (not parseable there). It cannot be recursive: the lambda value is bound after its body
  is compiled, so it cannot see its own name.
- Parameter types come from annotations, or from the expected type. The expected type
  comes from the position: a typed `summon`, an argument of a user spell with a spell type,
  or a higher-order builtin, which tells the lambda its parameter types and, sometimes, its
  result type (`filter` wants `bool`, `reduce` wants the accumulator type, `each` wants
  nothing, `map` and `sort_by` leave it free). If the number of parameters differs from the
  expected arity, it is an error.
- `f := |x| x` is an error ("can't tell the type of `x`"). `f := |x: int| x` is fine.
- The body's value, if it reads an existing value, is retained (5.2).
- **Capture is by value.** Each free variable used in the body is copied into the closure
  at the moment the lambda expression is evaluated. Later changes to the outer variable are
  not seen, and the lambda cannot change its copy. Captured variables are immutable inside.
  Nested lambdas capture through each other.
- An annotation on a lambda parameter must equal the parameter type the context expects
  (a user spell's spell-typed parameter, or the type a builtin such as `map` passes in).
  Otherwise it is a compile error: ``[1, 2].map(|x: str| x)`` is rejected ("`x` is annotated
  as `str`, but here it will be given a `int`").

### 4.7 Optionals and results

A `?τ` is either `nothing` or a `τ`. A `!τ` is either a `τ` or a failure carrying a `str`
message. `!` alone is a result with no value.

**Introduction.** By coercion (4.2). Failures are created with `oops e` (`Γ ⊢ e ⇒ str`),
which is a statement and returns from the spell with that failure. `oops` is legal only in
a spell whose declared return type is `!` or `!τ` (including script-mode `main`).

**Elimination.**

```
 Γ ⊢ e1 : ?τ  or  !τ  (τ ≠ void)       Γ ⊢ e2 ⇒ τ
 ─────────────────────────────────────────────────       e1 ?? e2
 Γ ⊢ e1 ?? e2 : τ
```

`e2` is evaluated only when `e1` is `nothing` or a failure. The failure message is dropped.
`??` on a bare `!` is an error.

```
 Γ ⊢ e : ?τ                          spell returns ?σ
 ─────────────────────────────────────────────────────  [T-Opt]
 Γ ⊢ try e : τ

 Γ ⊢ e : !τ                          spell returns !σ
 ─────────────────────────────────────────────────────  [T-Res]
 Γ ⊢ try e : τ        (and try e : void if τ is void)

 Γ ⊢ e : ?τ                          spell returns !σ
 ─────────────────────────────────────────────────────  [T-OptRes]
 Γ ⊢ try e : τ
```

At run time, if `e` is a value, `try e` is that value. Otherwise the enclosing spell returns
immediately: with `nothing` (T-Opt), with the same message (T-Res), or with the message
``"line N: got `nothing`"`` where N is the line of the `try` (T-OptRes). So a `?τ` inside a
`!σ` spell becomes an oops. There is no rule for `!τ` inside a `?σ` spell: it is an error
("`try` passes an oops up..."). `try` is also an error in a spell that returns neither
(for example one returning `int`), inside any lambda, and in a `=>` spell whose return type
is being inferred.

```
 Γ ⊢ e : ?τ   (or !τ)
 Γ, v : (τ, imm) ⊢ B1          Γ, err : (str, imm) ⊢ B2
 ─────────────────────────────────────────────────────          peek v = e { B1 } otherwise err { B2 }
 ok
```

`peek` is a statement. `B1` runs when there is a value, bound to `v` (or no binding when `v`
is `_`; for a bare `!` the name must be `_`). `B2`, if present, runs otherwise, and `err`
(if written and not `_`) is the failure message. For a `?τ`, `err` is the string
`"nothing"`. Both binders are immutable and scoped to their block. `peek` on a type that is
neither `?τ` nor `!τ` is an error.

**Dropping failures.** An expression statement whose type is `!τ` (or `!`) is a compile
error: "this might fail, but nobody handles the oops". An expression statement of type `?τ`
is allowed and ignored.

`?τ` and `!τ` support no operators, no fields, and no `==`. Unwrap first (`??`, `try`,
`peek`). They can be shown with `shout`/interpolation if `?τ` (`!τ` cannot).

### 4.8 Ternary

```
 Γ ⊢ c ⇒ bool    Γ ⊢ a : α    Γ ⊢ b : β    γ = unify(α, β)    α ⇒ γ    β ⇒ γ
 ─────────────────────────────────────────────────────────────────────────────  c ? a : b
 Γ ⊢ c ? a : b : γ

 unify(τ, τ) = τ
 unify(nothing, ?τ) = unify(?τ, nothing) = ?τ
 unify(nothing, τ)  = unify(τ, nothing)  = ?τ
 unify(?τ, τ) = unify(τ, ?τ) = ?τ
 otherwise: undefined; if an expected type ω exists, γ = ω and both branches must coerce
 to ω; if not, the error "the two sides of ?: don't match".
```

Expected-type hints flow into `a`, and into `b` as the type of `a` (or the outer hint if `a`
is `nothing`). Only the selected branch is evaluated. `1 : 2.0` does not unify.

### 4.9 Lists, maps, indexing, slices

```
 Γ ⊢ e1 : τ   (τ ∉ {nothing, void})   Γ ⊢ ei ⇒ τ  (i ≥ 2)
 ──────────────────────────────────────────────────────────          [e1, ..., en]
 Γ ⊢ [e1, ..., en] : [τ]
```

The element type is the type of the first element. With an expected type `[σ]` it is `σ`
instead and every element is checked against it (so `[nothing, 1]` works only with an
expectation such as `summon xs: [?int] = [nothing, 1]`). `[]` needs an expectation.
Maps work the same way: the first pair fixes `{κ: τ}` (κ must be `int` or `str`), later
pairs must coerce to it, `{}` needs an expectation. A repeated key keeps its first position
and takes the last value.

```
 Γ ⊢ e : [τ]    Γ ⊢ i : int             ───────────────────────  e[i] : τ
 Γ ⊢ e : [τ]    Γ ⊢ m : [bool]          ───────────────────────  e[m] : [τ]       (mask)
 Γ ⊢ e : {κ: τ} Γ ⊢ k ⇒ κ               ───────────────────────  e[k] : ?τ
 Γ ⊢ e : str    Γ ⊢ i ⇒ int             ───────────────────────  e[i] : str       (one character)
 Γ ⊢ e : [τ] or str   a, b ⇒ int        ───────────────────────  e[a..b] : same type as e
```

- List index: negative counts from the end (`xs[-1]` is the last element). An index outside
  `-len .. len-1` panics. The list index must be exactly `int` (no coercion).
- Mask: keeps the elements where the mask is `yep`, in order. The mask must have the same
  length as the list, otherwise it panics.
- Map index never fails; a missing key gives `nothing`. The value is a `?τ`.
- String index: by character (not byte); negative counts from the end; out of range
  panics. Strings are immutable.
- Slice: either bound may be omitted. A negative bound has the length added to it. Both
  bounds are then clamped into `0 .. len`. If start is not below end, the result is empty.
  Slicing never panics. `a..=b` means `a..(b+1)`. The result is a new list (or a new
  string value). `xs[..]` is a full copy.
- `a..b` as an ordinary expression is the list `[a, a+1, ..., b-1]` of type `[int]`
  (empty if `b <= a`); `a..=b` is the list `[a, ..., b]` and is correct up to
  `9223372036854775807` (`len(9223372036854775806..=9223372036854775807)` is 2). In a
  slice the `+1` saturates, so `xs[1..=9223372036854775807]` keeps everything from index 1.

### 4.10 Operators and element-wise (broadcast) evaluation

Scalar operator typing, `binop(op, τ1, τ2) = σ`:

| op | operand types | result |
|---|---|---|
| `+ - *` | int, int | int |
| `+ - * /` | float, float | float |
| `/ %` | int, int | int |
| `%` | float, float | float (`fmod`) |
| `^` | int, int | int |
| `^` | float, float or float, int | float |
| `+` | str, str | str |
| `== != < <= > >=` | int,int / float,float / str,str | bool |
| `== !=` | bool, bool | bool |
| `and or` | bool, bool | bool (short circuit) |

Anything else is an error. In particular there is no mixing of `int` and `float` (not even
`int ^ float`), no `<` on bool, no `==` on critters, optionals, results, maps or spell
values, and no `*` on strings. `str` comparison is bytewise lexicographic (which agrees
with Unicode code point order).

Other operators:

```
 Γ ⊢ a : [τ]    Γ ⊢ b ⇒ [τ]                  Γ ⊢ a : str   Γ ⊢ b : str
 ───────────────────────────  a ++ b          ───────────────────────  a ++ b
 Γ ⊢ a ++ b : [τ]                              Γ ⊢ a ++ b : str

 τ ∈ { int, float, bool, str }                 κ ∈ { int, str }              
 Γ ⊢ a : τ    Γ ⊢ l : [τ]                      Γ ⊢ a : κ    Γ ⊢ m : {κ: σ}
 ───────────────────────────  a in l           ───────────────────────────  a in m
 Γ ⊢ a in l : bool                              Γ ⊢ a in m : bool

 Γ ⊢ a : str    Γ ⊢ s : str
 ───────────────────────────  a in s     (substring test)
 Γ ⊢ a in s : bool
```

`++` is the right place to give `[]` its type: the right operand is checked with the left
operand's list type as the expectation. `in` on lists requires a scalar element type, so
`P { x: 1 } in critters` is an error.

Unary minus: `-int : int`, `-float : float`. `not bool : bool`. Both extend element-wise.

**Broadcasting.** If either operand of a binary operator (other than `++` and `in`) is a
list, the operator is applied element-wise:

```
 Γ ⊢ a : [α]   Γ ⊢ b : [β]     binop(op, α, β) = γ        lengths must be equal at run time
 ───────────────────────────────────────────────────
 Γ ⊢ a op b : [γ]

 Γ ⊢ a : [α]   Γ ⊢ b : β       binop(op, α, β) = γ        (and symmetrically for scalar op list)
 ───────────────────────────────────────────────────
 Γ ⊢ a op b : [γ]
```

The rule is recursive, so `[[1,2],[3,4]] * 2` is `[[2,4],[6,8]]`. If two lists differ in
length, the program panics. This applies to all arithmetic, comparisons and `and`/`or`:

- `xs > 3` is a `[bool]`, and `xs[xs > 3]` filters.
- `xs == ys` is element-wise, giving a `[bool]`. It is not list equality and it panics if
  the lengths differ. Use `all(xs == ys)` after checking `len`.
- `and` and `or` on lists evaluate both sides and do not short circuit. On plain bools
  they do.
- `-xs` and `not mask` map over the elements.

### 4.11 Spell definitions

A spell `spell f(x1: τ1, ..., xn: τn) [-> ρ] body` is well formed when:

- parameter names are distinct (the check is done when the body is compiled) and all
  types resolve;
- spell names are distinct (no overloading) and critter names are distinct;
- the body type checks in `Γ = x1 : (τ1, imm), ..., xn : (τn, imm)`;
- if `ρ` is present and is not `!`, then either the body's last statement is an expression
  statement `e` with `Γ' ⊢ e ⇒ ρ` (it is the **implicit return**: the spell returns it), or
  `always_returns(body)` holds.

`yeet` rules:

| spell returns | `yeet` | `yeet e` |
|---|---|---|
| nothing | ok | error |
| `!` | ok (success) | error |
| other `ρ` | error | needs `e ⇒ ρ` |

`always_returns(block)` is a purely syntactic check. It holds if any statement of the
block (not only the last) is one of:

- `yeet` or `oops`;
- a call to `exit` or `skill_issue`;
- an `if` with an `otherwise`, where both branches satisfy `always_returns` (an
  `otherwise perhaps` chain needs a final `otherwise`);
- a `peek` with an `otherwise`, where both blocks satisfy `always_returns`;
- `spin yep { ... }` (the literal `yep`) with no `bail` directly inside its body or inside
  `perhaps`/`peek` blocks in it (a `bail` inside a nested loop does not count).

If it does not hold, the error is "spell might finish without a value to give back".
Statements after a returning statement are not an error (there is no dead-code check).
Loops, other `spin` conditions, and `match`-like sequences never count.

A spell returning `!` that falls off the end returns success. A spell with no return type
that falls off the end returns nothing. An implicit return needs the last statement to be
an expression; a final `perhaps` does not yield a value.

### 4.12 Return type inference for `=>` spells

For `spell f(x1: τ1..) => e` with no `->`:

1. Arrow spells without `->` are processed in source order, after all spells with an
   explicit return type have had their signatures registered.
2. `e` is type checked in the environment of just the parameters, with `try` disabled. The
   resulting type is the return type. If it is `void` (for example `shout(...)`), the spell
   returns nothing and the body is treated as a plain expression statement. If it is the
   type of the bare `nothing`, it is an error (give a `->`).
3. Inside `e`, calling an arrow spell that has no signature yet is an error ("can't tell
   what `f` returns yet"). That includes itself (so recursion needs an explicit
   `-> T`) and spells defined later in the file.

A `=>` body whose type is `!` passes through when the spell returns `!`:
`spell f() => g()` with `g: spell() -> !` is a spell returning `!` (it returns `g()`'s
result unchanged).

### 4.13 Statements: remaining rules

```
 Γ ⊢ c ⇒ bool                                       perhaps c { B1 } [otherwise { B2 }]
 Γ ⊢ c ⇒ bool                                       spin c { B }
 Γ ⊢ a ⇒ int   Γ ⊢ b ⇒ int   Γ, i : (int, imm) ⊢ B  chant i in a..b { B }     (also a..=b)
 Γ ⊢ e : [τ]   Γ, x : (τ, imm) ⊢ B                  chant x in e { B }
 Γ ⊢ e : [τ]   Γ, i : (int, imm), x : (τ, imm) ⊢ B  chant i, x in e { B }
 Γ ⊢ e : str   (as for [str], each x is one character)
 Γ ⊢ e : {κ: τ}   Γ, k : (κ, imm)[, v : (τ, imm)] ⊢ B   chant k[, v] in e { B }
```

Conditions are exactly `bool` (no truthiness). A range with two variables is an error. For
a literal range `a..b` the bounds are evaluated once, before the loop. Any other iterable
expression (including a range stored in a variable) is evaluated once and iterated as a
list. Loop variables are fresh and immutable in each round. `bail` and `skip` are only
legal inside a loop body of the same spell. A block introduces a scope.

Every statement is compiled in order. An expression statement of type `!τ` is an error
(4.7).

---

## 5. Dynamic semantics

### 5.1 Values

Every Aryan value behaves as a plain value. Assignment, passing an argument, capturing,
storing in a field, list or map, and returning all produce an independent value. A change
to one is never visible through another. There are no references, no aliasing and no
identity.

- `int` is a 64-bit two's complement integer; `float` is an IEEE 754 double; `bool`.
- `str` is an immutable UTF-8 byte string with an explicit length. Lengths, indexes and
  slices count characters (a lead byte plus its continuation bytes), not bytes. Strings
  and slices of them share memory freely, since they never change.
- A critter is a C struct of its fields. Copying a critter copies its fields.
- A list is a handle `(buffer, length)` and a map is a handle `(buffer)`. Buffers are
  reference counted and copy-on-write (5.2). Maps iterate in insertion order; removing a
  key and adding it again puts it at the end.
- A spell value is a pair of a code pointer and a snapshot of captured values.
- `?τ` and `!τ` are tagged values.

The runtime never frees list, map or string memory that has become unreachable. The
reference counts exist only for copy-on-write. Programs that create a lot of data in a
loop keep their memory until the process ends. There is no garbage collector.

### 5.2 The copy-on-write model

A list or map buffer carries a count `rc`. A fresh buffer has `rc = 1`. The compiler
inserts "retain" operations (increment `rc`) in specific places and the runtime checks `rc`
before every in-place change. The counts are only ever increased by retains and decreased
by the copy a mutator makes. Nothing decreases a count when a variable goes out of scope,
so a count is a conservative "might be shared" mark, not an exact number of owners.

**R1: retain when a place is copied.** An expression is a *place expression* if it reads an
existing value instead of building a new one:

- a variable, a field access `p.f`, an index `p[i]` or `m[k]`;
- `e1 ?? e2`, `try e`, and `c ? a : b` (treated as places even if their branches are fresh);
- a call to one of `get first last pop fr max min goat flop find nest reduce fold`.

When a place expression is *stored* (bound by `summon`/`brew`, assigned, placed in a list,
map or critter literal, passed to a spell or spell value, pushed with `push`, used as an
initial value for `reduce`/`nest`, returned from a lambda, or iterated with `chant`), the
generated code first retains it. A retain increments the `rc` of every list and map
buffer held directly by the value, descending through critter fields and the payloads of
`?τ` and `!τ`. It does not descend through list or map elements. Instead, when a buffer is
copied, the copy retains each element (so retains are applied one level at a time, lazily).
Fresh values (literals, results of operators and of builtins, spell calls) are not retained:
they have `rc = 1` and a single owner.

**R2: mutation checks the count.** Every in-place change goes through a place: index
assignment, field assignment, `push`, `pop`, `clear`, map set and `remove`. If the buffer
of the list or map on the path has `rc = 1`, it is changed in place (a push may reallocate,
growing the capacity by doubling). If `rc > 1`, the mutator first makes a private copy
(retaining each element), decrements the old count, stores the new handle back into the
place, and changes the copy. Along a nested path (`grid[i][j] = v`) the check happens at
every level. Replacing a whole variable (`xs = ys`) just overwrites the handle and does not
look at counts.

So the observable behaviour is that of full copies. The only effects of sharing are on speed:
because counts are never released, a buffer that was shared once costs one extra copy on its
next mutation by each old holder, after which that holder owns a unique buffer.

**R3: iteration works on a snapshot.** `chant` over a list or map retains the buffer
before the loop starts. Mutating the iterated variable inside the body triggers R2 and
leaves the loop's snapshot alone. The loop sees the contents as they were at the start:

```
brew xs = [1, 2, 3]
chant v in xs { xs.push(v * 10) }     # visits 1, 2, 3 only; xs ends with 6 items
```

**R4: closures.** Capturing retains each captured value at closure creation time.

**R5: returning a local moves it.** In `yeet x`, if `x` is a plain local variable of the
spell that was introduced by `summon`/`brew`/`:=` or is a parameter, the value is returned
without retaining. Loop variables of `chant` and the binders of `peek` are "views": they
refer to a value that something else still holds (an element of the iterated list or map),
so returning one follows R1 and retains it, as for any other place. This is safe because the variable is dying, as long as everything else
that refers to the same buffer holds its own count. Parameters are safe because the caller
retains place arguments (R1). Any other returned expression follows R1.

(In version 1.0 loop variables were moved on `yeet`, so a mutation of the returned list
changed the original list in place. That was fixed in 1.1; see section 6.)

### 5.3 Evaluation order

Statements run in order. Inside expressions the order is left to right except where
noted below.

Defined:

- Binary operands are evaluated left to right. `and` and `or` on bools short circuit
  (the right side runs only if needed). `c ? a : b` evaluates only the chosen branch.
  `a ?? b` evaluates `b` only if needed. `try` returns as soon as it fails.
- The arguments of a user spell, and of a spell value, are evaluated left to right (they
  are bound to temporaries before the call). Checked with clang and with
  `ARYAN_CC=gcc`: `add(p(3), p(4))` prints `p3` then `p4` under both.
- List literal elements and string interpolation parts are evaluated left to right.
- A map literal evaluates its pairs in order, but within each pair the **value is evaluated
  before the key**.
- In an assignment `t = e`, the right side `e` is evaluated **before** any expressions in
  the target `t`. So `xs[f()] = g()` runs `g` first and then `f`. For `t op= e` it is the
  same: `e` first, then the place is located, read and written once.
- A `chant` with a literal range evaluates both bounds once, before the loop. Otherwise the
  iterable is evaluated once.
- Higher-order builtins (`map`, `filter`, `each`, `reduce`, ...) call the spell on elements
  in index order; `any`, `all` and `find` stop at the first decisive element.

- The fields of a critter literal, in the order they are written in the source (not the
  order the critter declares them). `Q { b: p(5), a: p(6) }` runs `p(5)` first. Each field is
  bound to a temporary before the struct is built, so this holds on every C compiler.

Not guaranteed:

- The arguments of builtins are evaluated in the order the builtin's expansion uses. In the
  cases checked (`max`, `clamp`, `replace`, `zip_with`) this is left to right, but the
  language does not promise it. If you need an order, bind the values to variables first.

### 5.4 Numbers

- `int` arithmetic wraps. `+`, `-`, `*`, unary `-` and `abs` wrap on overflow (the C code
  is compiled with `-fwrapv`). `-x` for the minimum value is the minimum value;
  `9223372036854775807 + 1` is `-9223372036854775808`.
- `/` and `%` truncate toward zero, like C and Rust: `-7 / 2 == -3`, `-7 % 3 == -1`,
  `7 % -3 == 1`. The result of `%` has the sign of the left operand.
- `x / 0` and `x % 0` panic ("divided by zero"). `MIN / -1` is defined and wraps to `MIN`;
  `MIN % -1` is `0`.
- `int ^ int` is exponentiation by squaring, wrapping. A negative exponent panics.
  `0 ^ 0 == 1`.
- `float` operations follow IEEE 754. Division by zero gives `inf` or `nan` and does not
  panic. `%` on floats is C `fmod`. Comparisons with `nan` are false (and `!=` is true).
- `to_int(f)` truncates toward zero. `floor`, `ceil` and `round` on a float return an
  `int` (`round` rounds half away from zero). On an `int` they are the identity. For `nan`,
  infinities and values outside the `int` range, the conversion panics (exit 101, "can't turn ... into an int
  (it doesn't fit in 64 bits)"). `--safe` builds also enable `-fsanitize=float-cast-overflow`.
- Int and float never mix. `to_float(i)` and `to_int(f)` are the only conversions, plus the
  builtins that take a float and also accept an int.

### 5.5 Strings and characters

String length, indexing and slicing count Unicode characters as found by their UTF-8
lead bytes, so `len("héllo") == 5` and `"héllo"[1..3] == "él"`. Each of these is linear
time. `chant c in s` yields one-character strings. `ord(s)` is the code point of the first
character and panics on `""`; `chr(n)` makes a one-character string, using U+FFFD for
values that are not Unicode scalar values. The behaviour of the character operations on
text that is not valid UTF-8 (which can come from `read_file` or `input`) is not
specified; the runtime does not read outside the string.

### 5.6 Run time errors and exit codes

A *panic* prints a message to standard error, after flushing standard output, and exits with
status **101**:

```
<blank line>
💥 aryan panic (line N): <message>
```

(the message is preceded by an empty line on standard error). `N` is the source line of the offending operator
token, of the `[` for an index, or of the method or call name. The panics are:

- list or string index out of range, list index assignment out of range;
- mask length different from the list length; element-wise operator on lists of different
  lengths; `dot` of lists of different lengths;
- `/` or `%` by zero; `int ^` negative;
- `to_int`, `floor`, `ceil`, `round` of `nan` or of a float outside the `int` range;
- `chunk` with size `<= 0`; `range` with step `0`; `random_int(lo, hi)` with `lo > hi`;
  `percentile` with `p` outside `0..100`; `ord("")`.

Other ways a program stops:

| event | stderr | exit code |
|---|---|---|
| uncaught failure at the top of `main` (a `!` spell returned an oops) | `💥 main oopsed: <msg>` | 1 |
| `skill_issue(msg)` | `💀 skill issue (line N): msg` | 1 |
| `no_cap(false, msg)` | `🧢 cap detected (line N): msg` | 1 |
| `exit(n)` | none (stdout is flushed) | `n` (modulo 256, as the OS does) |
| out of memory, or a list/map/string size that overflows | `aryan: out of memory` / `aryan: that's too big to fit in memory` | 102 |
| stack overflow (deep recursion) | a panic message | 101 |
| end of `main` | none | 0 |

`bruh(msg)` and `fr(x)` only write to standard error and continue. Standard output is fully
buffered (64 KiB) and is flushed at normal exit, by `exit`, before any panic or oops
message, and before any write to standard error by the runtime. Output from `shout` and
`whisper` is therefore in program order relative to those messages, but a crash that is not
reported by Aryan (a signal other than SIGSEGV/SIGBUS from a stack overflow) can lose
buffered output.

The compiler itself exits with 1 for a compile error, 2 for a usage error, and 3 if the C
compiler fails (which would be a compiler bug).

Stack overflow: a SIGSEGV/SIGBUS handler on an alternate stack prints a panic message and
exits with 101. It is not installed in `--safe` (AddressSanitizer) builds. Whether
unbounded recursion overflows at all depends on the C compiler: clang may turn simple
recursion into a loop. The handler was checked by building a doubly recursive spell and
running it with `ulimit -s 1024`, which printed the panic and exited with 101.

### 5.7 What is defined and what is not

The aim of the design is that no behaviour reachable from a type-correct Aryan program is
undefined in C. The following are defined: integer overflow (wraps), division (panics on
zero, wraps on `MIN / -1`), float to int conversion (panics when it does not fit), indexing
(panics), slicing (clamps), missing map keys (`?τ`), `nothing` (only `?τ` can hold it),
reading a map entry (never reads uninitialised memory; new entries are zeroed), list and map
sizes (checked for overflow, exit 102), and aliasing (there is none).

The exceptions are listed in section 6.

### 5.8 Display formats

`shout(x)`, `str(x)` and interpolation use the same conversion:

- `int`: decimal. `bool`: `yep` or `nope`.
- `float`: the shortest of `%.15g`, `%.16g`, `%.17g` that reads back to the same value, with
  `.0` appended if the text has no `.`, `e`, `n` or `i`. So `3.0`, `0.1`, `2.5`, `1e+20`,
  `1e-05`, `nan`, `inf`, `-0.0`.
- `str` at top level: the raw text. Inside containers and critters: quoted with JSON-style
  escapes.
- list: `[1, 2, 3]`. map: `{"a": 1, "b": 2}` in insertion order. critter:
  `P { x: 1, y: 2 }` (`P {}` with no fields). `?τ`: `nothing` or the value shown as at top
  level for the inner type (so a top-level `?str` shows unquoted, an `?str` inside a critter
  field shows quoted). Spell values inside containers show as `<spell>`.
- `!τ` cannot be shown. Convert it first.

`to_json` uses JSON syntax (`true`/`false`, `null` for `nothing`, `nan` and `inf`, and
spell values; map int keys quoted).

---

## 6. Known gaps and not yet specified

### Fixed in 1.1

These were found while writing the first version of this document and are fixed; the text
above describes the new behaviour.

- Returning a `chant` loop variable or a `peek` binder aliased the original list or map
  (they are now "views" and are retained on `yeet`, 5.2 R5).
- List, map and string sizes could overflow `size_t` and cause a heap overflow
  (`range(0, 2305843009213693952)`); sizes are now checked, exit 102.
- `to_int`, `floor`, `ceil` and `round` on `nan` or out-of-range floats were C undefined
  behaviour; they now panic (5.4).
- `chant i in a..=9223372036854775807` never ended, and `(a..=MAX)` as a list was empty
  (4.9, 5.4).
- Annotated lambda parameter types were not checked against builtins (4.6).
- Operand and call argument evaluation order depended on the C compiler (5.3).
- `=>` spells could not return a bare `!` (4.12).
- Precedence of `not` and `??` (2.4), `parse_float` accepting non-finite values, and stack
  overflow crashing without a message (5.6).
- Critter literal fields ran in an order chosen by the C compiler (5.3).
- Slices ending at `..=9223372036854775807` wrapped and came out empty (4.9).
- The unreachable "`yeet` can't be used inside a lambda" check was removed.

### Still open

1. **Builtin argument order is not promised.** The builtins checked run their arguments
   left to right, but the language does not guarantee it (5.3).
2. **Memory is never freed.** Strings, closure environments and list and map buffers that
   become unreachable stay allocated (5.1).
3. **Stack depth is not limited by the language.** Overflow is reported as a panic only
   where the signal handler is installed (5.6).
4. **Nested optionals.** `??τ` cannot be written, but builtins like `get` on a `[?int]`
   produce one internally. Display, `??` and `peek` work in simple cases but are not
   specified.
5. **No literal for the smallest `int`**, no exponent notation for floats, no hex, no
   character literals (1.3).
6. **Shadowing** in the same scope is silent. `x := 1` then `x := "a"` is legal.
7. **Equality** exists only for int, float, str and bool scalars. There is no `==` on
   lists (element-wise only), critters, maps, optionals or spell values. `in` works only on
   scalar lists, maps (keys) and strings.
8. **Invalid UTF-8** in strings read from files or stdin: not specified (5.5).
9. **Float formatting uses the C library.** The shortest round-trip search assumes
    `strtod` and `snprintf` behave as in glibc.
10. **A bare spell name is a value, not a call.** `hi` on its own line does nothing; you
    need `hi()`. The compiler does not warn.
11. **A line that starts with a binary operator other than `-` continues the previous
    statement** (1.7).
12. **Gaps in the language itself** (by design for now): no modules or imports, no global
    variables or constants, no user generics, no overloading, no recursive lambdas, no
    pattern matching, no methods on critters other than the `x.f(y)` call rewrite, no
    mutation of captured variables, no way to compare two lists for equality in one
    operator.

---

## Appendix A. Typing of the builtins that touch the core rules

Only builtins whose typing involves mutation, optionals, results or higher-order
arguments. For the complete list see `stdlib.md`. `T`, `A`, `R` are element types, `K` is
`int` or `str`.

| builtin | type | notes |
|---|---|---|
| `shout(...)`, `say`, `print`, `whisper` | `any, ..., any -> void` | any number of arguments, none may be `!τ`; shown joined by spaces; `whisper` prints no newline |
| `ask(prompt)` | `any? -> str` | prints the prompt, returns the line read, `""` at end of input |
| `str(x)`, `to_json(x)` | `any -> str` | |
| `len(x)` | `str, [T] or {K:V} -> int` | characters for `str` |
| `push(xs, v)` | `place [T], T -> void` | `v ⇒ T`; `xs` must be a `brew` place |
| `pop(xs)` | `place [T] -> ?T` | removes the last element; `nothing` if empty |
| `clear(p)` | `place [T] or {K:V} -> void` | |
| `remove(m, k)` | `place {K:V}, K -> bool` | whether the key was present |
| `get(xs, i)` | `[T], int -> ?T` | negative from the end; never panics |
| `get(m, k)`, `m[k]` | `{K:V}, K -> ?V` | |
| `first(xs)`, `last(xs)` | `[T] -> ?T` | |
| `keys(m)`, `values(m)` | `{K:V} -> [K]`, `[V]` | insertion order |
| `has(m, k)`, `contains(x, y)` | `-> bool` | list, map or substring test |
| `map(xs, f)` | `[T], spell(T) -> R -> [R]` | `R` not void |
| `filter(xs, f)`, `reject`, `select` | `[T], spell(T) -> bool -> [T]` | |
| `reduce(xs, init, f)`, `fold` | `[T], A, spell(A, T) -> A -> A` | `scan` gives `[A]` |
| `each(xs, f)` | `[T], spell(T) -> void` | |
| `any`, `all`, `count` | `[T], spell(T) -> bool -> bool / bool / int` | |
| `find(xs, f)` | `[T], spell(T) -> bool -> ?T` | `find(s, sub)` on strings gives `?int` |
| `sort_by(xs, key)` | `[T], spell(T) -> S -> [T]` | `S` is int, float, bool or str; stable |
| `sum`, `product` | `[int] -> int`, `[float] -> float` | `sum([bool])` counts `yep`; empty gives 0 / 1 |
| `mean`, `median`, `stddev`, `variance` | `[int] or [float] -> float` | empty list gives `nan` |
| `min(xs)`, `max(xs)` | `[T] -> ?T` | scalar element types; `min(a, b)` takes two values of one numeric or str type |
| `parse_int(s)`, `parse_float(s)` | `str -> !int`, `!float` | failure message names the text; `parse_float` also fails for results that are not finite (`"1e999"`, `"nan"`) |
| `read_file`, `read_lines`, `read_csv`, `write_file`, `append_file` | results | failure message includes the OS error |
| `input()`, `env(name)` | `-> ?str` | |
| `mog(a, b)` | `T, T -> T` | returns the winner and prints `🗿 <w> mogs <l>` to stderr; numbers by size (ties go to `a`), other types by `aura` |

One-argument builtins in the "listable" group (`abs sqrt floor ceil round log log10 exp sin
cos tan even odd upper lower highkey lowkey trim to_float to_int chr ord based parse_int
parse_float is_number Tatted`) apply to each element when given a list and return a list.
