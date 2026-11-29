# Standard Library Reference

Every builtin can be called as `f(x, ...)` or method-style as `x.f(...)`. When there are no other arguments you can drop the parentheses, so `xs.sum` and `sum(xs)` are the same call. The printing functions (`say`, `print`, `shout`, `whisper`) and `ask` can also drop the parentheses around all of their arguments, as in `say "hi", name`. Each argument is a full expression, so `say xs |> sum` and `say (1 + 2) * 3` work. A `(` after a space starts the arguments, while `say(1)` with no space is an ordinary call. In the signatures below, `T` is the element type, `?T` is an optional, and `!T` is a result.

Every example in the tables was run against the compiler, and the language itself is described in the [guide](guide.md). If a function can fail, its type says so (`!T`) and you must handle it with `try`, `??`, or `peek`. Nothing in this library throws.

- [Output and conversion](#output-and-conversion)
- [Math](#math)
- [Text](#text)
- [Lists](#lists)
- [Stats](#stats)
- [Maps](#maps)
- [Data and IO](#data-and-io)
- [Joke builtins](#joke-builtins)

---

## Output and conversion

| Signature | Description | Example |
|---|---|---|
| `say a, b, ...` | Print the values separated by single spaces, then a newline. It works without brackets, with brackets (`say("hi")`), and with no arguments (a blank line). `print` and `shout` are exactly the same thing. | `say "total:", 3` prints `total: 3` |
| `whisper a, b, ...` | Like `say`, with no newline at the end. | `whisper "a"` |
| `ask(prompt="") -> str` | Print the prompt (no newline) and read one line from stdin, without the line ending. At end of input it gives back `""`, so it never fails. It works without brackets. | `name = ask "Name? "` |
| `str(x) -> str` | Convert any value to its display string. | `str(3.0)` is `"3.0"` |
| `to_json(x) -> str` | Serialize a value as JSON text. | `to_json({"a": 1})` returns the JSON text of the map |
| `parse_int(s) -> !int` | Parse an integer. Surrounding whitespace is trimmed and `_` separators are allowed. It fails on anything that is not a whole number that fits in 64 bits, including an empty string, a lone `_`, and a value that would overflow. | `parse_int("42") ?? 0` is `42` |
| `parse_float(s) -> !float` | Parse a float. Only digits, signs, a point, and `e` or `E` are accepted, up to 300 characters, so it fails on the words `nan` and `inf`, hex floats, and embedded NUL bytes. A value that overflows, like `1e999`, is a failure too. | `parse_float("2.5") ?? 0.0` is `2.5` |
| `to_float(i: int) -> float` | Convert an int to a float. | `to_float(3)` is `3.0` |
| `to_int(f: float) -> int` | Convert a float to an int, truncating. A `nan` or a value that does not fit in 64 bits panics. | `to_int(3.9)` is `3` |
| `is_number(s) -> bool` | Is the string a number? | `is_number("3.5")` is `yep` |
| `type_of(x) -> str` | Name of the value's type. | `type_of([1])` is `"[int]"` |
| `its_giving(x) -> str` | Same as `type_of`, with more attitude. | `its_giving(1.5)` is `"float"` |

## Math

The "listable" functions map over a list when given one, so `sqrt([1.0, 4.0])` is `[1.0, 2.0]`.

| Signature | Description | Example |
|---|---|---|
| `abs(x)` | Absolute value (listable). | `abs(-3)` is `3` |
| `sqrt(x: float) -> float` | Square root (listable). | `sqrt(9.0)` is `3.0` |
| `floor(x: float) -> int` | Round down (listable). | `floor(2.7)` is `2` |
| `ceil(x: float) -> int` | Round up (listable). | `ceil(2.1)` is `3` |
| `round(x: float) -> int` | Round to nearest (listable). | `round(2.5)` is `3` |
| `log(x: float) -> float` | Natural logarithm (listable). | `log(1.0)` is `0.0` |
| `log10(x: float) -> float` | Base-10 logarithm (listable). | `log10(1000.0)` is `3.0` |
| `exp(x: float) -> float` | e to the power x (listable). | `exp(0.0)` is `1.0` |
| `sin(x: float) -> float` | Sine (listable). | `sin(0.0)` is `0.0` |
| `cos(x: float) -> float` | Cosine (listable). | `cos(0.0)` is `1.0` |
| `tan(x: float) -> float` | Tangent (listable). | `tan(0.0)` is `0.0` |
| `even(n: int) -> bool` | Is `n` even? (listable) | `even(4)` is `yep` |
| `odd(n: int) -> bool` | Is `n` odd? (listable) | `odd(4)` is `nope` |
| `pow(a, b)` | Power, same as `a ^ b`. | `pow(2, 8)` is `256` |
| `min(a, b)` | Smaller of two values. (`min(xs)` is in Stats.) | `min(3, 9)` is `3` |
| `max(a, b)` | Larger of two values. (`max(xs)` is in Stats.) | `max(3, 9)` is `9` |
| `clamp(x, lo, hi)` | Limit `x` to the range `[lo, hi]`. | `clamp(15, 0, 10)` is `10` |
| `gcd(a, b) -> int` | Greatest common divisor. | `gcd(12, 18)` is `6` |
| `lcm(a, b) -> int` | Least common multiple. | `lcm(4, 6)` is `12` |
| `pi() -> float` | The constant pi. | `pi()` is `3.141592653589793` |
| `random() -> float` | Random float in `[0, 1)`. | `random()` |
| `random_int(lo, hi) -> int` | Random int, both ends inclusive. Any pair of bounds works, including the full 64-bit range. | `random_int(1, 6)` |
| `seed(n)` | Seed the random generator for repeatable runs. | `seed(42)` |

## Text

Strings are UTF-8 and immutable. Lengths, indexes, and slices count characters, which means that `s[i]` and `len(s)` take O(n) time because the string has to be decoded from the start.

| Signature | Description | Example |
|---|---|---|
| `len(s) -> int` | Number of characters. | `"héllo".len` is `5` |
| `upper(s) -> str` | Uppercase. | `"hi".upper` is `"HI"` |
| `lower(s) -> str` | Lowercase. | `"HI".lower` is `"hi"` |
| `trim(s) -> str` | Strip leading and trailing whitespace. | `"  a ".trim` is `"a"` |
| `split(s, sep) -> [str]` | Split on a separator. `split(s)` splits into words. | `"a,b".split(",")` is `["a", "b"]` |
| `words(s) -> [str]` | Split on whitespace. | `"a  b".words` is `["a", "b"]` |
| `lines(s) -> [str]` | Split into lines. | `"a\nb".lines` is `["a", "b"]` |
| `chars(s) -> [str]` | One-character strings. | `"abc".chars` is `["a", "b", "c"]` |
| `join(xs, sep="") -> str` | Join strings with an optional separator. | `["a", "b"].join("-")` is `"a-b"` |
| `contains(s, sub) -> bool` | Does the string contain `sub`? | `"hello".contains("ell")` is `yep` |
| `starts_with(s, p) -> bool` | Prefix test. | `"hello".starts_with("he")` is `yep` |
| `ends_with(s, p) -> bool` | Suffix test. | `"hello".ends_with("lo")` is `yep` |
| `replace(s, from, to) -> str` | Replace all occurrences. | `"aXa".replace("X", "-")` is `"a-a"` |
| `find(s, sub) -> ?int` | Character index of first match. | `"hello".find("l")` is `2` |
| `repeat(s, n) -> str` | Repeat `n` times. | `"ab".repeat(2)` is `"abab"` |
| `reverse(s) -> str` | Reverse the characters. | `"abc".reverse` is `"cba"` |
| `pad_left(s, n, fill=" ") -> str` | Left-pad to width `n`. | `"7".pad_left(3, "0")` is `"007"` |
| `pad_right(s, n, fill=" ") -> str` | Right-pad to width `n`. | `"7".pad_right(3, ".")` is `"7.."` |
| `ord(s) -> int` | Code point of the first character. | `ord("A")` is `65` |
| `chr(i) -> str` | Character for a code point. A value that is not a valid code point (a surrogate, or out of range) gives the replacement character, so the result is always valid UTF-8. | `chr(97)` is `"a"` |
| `fixed(x: float, digits) -> str` | Format with a fixed number of decimals. | `fixed(3.14159, 2)` is `"3.14"` |

## Lists

`T` is the element type. The mutating functions (`push`, `pop`, `clear`) need a `brew` list. Everything else returns a new list and leaves the original alone, and because lists are copy-on-write that costs nothing until one of the two copies is changed. Indexing with `xs[i]` is bounds-checked and panics when `i` is out of range, so use `get(xs, i)` when you want a `?T`.

### Access and mutation

| Signature | Description | Example |
|---|---|---|
| `len(xs) -> int` | Number of elements. | `[1, 2, 3].len` is `3` |
| `push(xs, v)` | Append in place. | `xs.push(4)` |
| `pop(xs) -> ?T` | Remove and return the last element. | `xs.pop()` |
| `clear(xs)` | Remove everything in place. | `xs.clear()` |
| `get(xs, i) -> ?T` | Safe index. | `[1, 2].get(5)` is `nothing` |
| `first(xs) -> ?T` | First element. | `[7, 8].first` is `7` |
| `last(xs) -> ?T` | Last element. | `[7, 8].last` is `8` |
| `contains(xs, v) -> bool` | Is `v` in the list? | `[1, 2].contains(2)` is `yep` |
| `index_of(xs, v) -> ?int` | Index of first match. | `[5, 6].index_of(6)` is `1` |

### Higher-order

| Signature | Description | Example |
|---|---|---|
| `map(xs, f) -> [U]` | Apply `f` to each element. | `xs.map(_ * 2)` |
| `filter(xs, f) -> [T]` | Keep elements where `f` is `yep`. Alias: `select`. | `xs.filter(_ > 2)` |
| `reject(xs, f) -> [T]` | Drop elements where `f` is `yep`. | `xs.reject(_ > 2)` |
| `reduce(xs, init, f) -> A` | Fold left. Alias: `fold`. | `reduce(xs, 0, _ + _)` |
| `scan(xs, init, f) -> [A]` | Running results of a fold. | `[1, 2, 3].scan(0, _ + _)` is `[1, 3, 6]` |
| `each(xs, f)` | Call `f` on each element for its effect. | `xs.each(say(_))` |
| `any(xs, f) -> bool` | Does any element match? | `xs.any(_ > 2)` |
| `all(xs, f) -> bool` | Do all elements match? | `xs.all(_ > 0)` |
| `find(xs, f) -> ?T` | First element matching `f`. | `[1, 4, 9].find(_ > 3)` is `4` |
| `count(xs, f) -> int` | How many match? | `[1, 4, 9].count(_ > 3)` is `2` |
| `zip_with(xs, ys, f) -> [U]` | Combine two lists element-wise. | `zip_with([1, 2], [3, 4], _ + _)` is `[4, 6]` |
| `nest(x, n, f) -> A` | Apply `f` to `x`, `n` times. | `nest(1, 10, _ * 2)` is `1024` |
| `nest_list(x, n, f) -> [A]` | All `n + 1` values of repeated application. | `nest_list(1, 3, _ * 2)` is `[1, 2, 4, 8]` |

### Ordering and shaping

| Signature | Description | Example |
|---|---|---|
| `sort(xs) -> [T]` | Ascending. A merge sort, with typed fast paths for `[int]` and `[float]`. | `[3, 1, 2].sort` is `[1, 2, 3]` |
| `sort_desc(xs) -> [T]` | Descending. | `[3, 1, 2].sort_desc` is `[3, 2, 1]` |
| `sort_by(xs, key) -> [T]` | Ascending by a key function. | `people.sort_by(_.age)` |
| `sort_by_desc(xs, key) -> [T]` | Descending by a key function. | `people.sort_by_desc(_.age)` |
| `reverse(xs) -> [T]` | Reversed copy. | `[1, 2, 3].reverse` is `[3, 2, 1]` |
| `unique(xs) -> [T]` | Remove duplicates, keep first occurrences. | `[1, 1, 2].unique` is `[1, 2]` |
| `take(xs, n) -> [T]` | First `n` elements. | `[1, 2, 3].take(2)` is `[1, 2]` |
| `drop(xs, n) -> [T]` | Everything after the first `n`. | `[1, 2, 3].drop(1)` is `[2, 3]` |
| `flatten(xss) -> [T]` | Flatten one level. | `flatten([[1], [2, 3]])` is `[1, 2, 3]` |
| `chunk(xs, n) -> [[T]]` | Split into pieces of size `n`. | `[1, 2, 3, 4, 5].chunk(2)` is `[[1, 2], [3, 4], [5]]` |

### Construction and grouping

| Signature | Description | Example |
|---|---|---|
| `range(n) -> [int]` | `0..n`. Also `range(a, b)` and `range(a, b, step)`. | `range(0, 10, 5)` is `[0, 5]` |
| `fill(n, v) -> [T]` | List of `n` copies of `v`. | `fill(3, 0)` is `[0, 0, 0]` |
| `linspace(a, b, n) -> [float]` | `n` evenly spaced floats from `a` to `b`. | `linspace(0.0, 1.0, 3)` is `[0.0, 0.5, 1.0]` |
| `tally(xs) -> {T: int}` | Count occurrences. | `["a", "b", "a"].tally` is `{"a": 2, "b": 1}` |
| `group_by(xs, key) -> {K: [T]}` | Group elements by a key function. | `(1..=6).group_by(_ % 2)` |

## Stats

These work on `[int]` and `[float]`.

| Signature | Description | Example |
|---|---|---|
| `sum(xs)` | Total. For `[bool]`, counts the `yep`s. | `[1, 2, 3].sum` is `6` |
| `product(xs)` | Product of all elements. | `[2, 3, 4].product` is `24` |
| `mean(xs) -> float` | Average. | `[1, 2, 3, 4].mean` is `2.5` |
| `median(xs) -> float` | Middle value. | `[1, 3, 2].median` is `2.0` |
| `stddev(xs) -> float` | Population standard deviation. | `[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0].stddev` is `2.0` |
| `variance(xs) -> float` | Population variance. | `[1.0, 3.0].variance` is `1.0` |
| `percentile(xs, p) -> float` | The `p`th percentile, with `p` from 0 to 100. A `p` outside that range, or `nan`, panics. | `[1.0, 2.0, 3.0, 4.0, 5.0].percentile(90.0)` is `4.6` |
| `min(xs) -> ?T` | Smallest element. | `[3, 1, 2].min` is `1` |
| `max(xs) -> ?T` | Largest element. | `[3, 1, 2].max` is `3` |
| `argmin(xs) -> ?int` | Index of the smallest element. | `[3, 1, 2].argmin` is `1` |
| `argmax(xs) -> ?int` | Index of the largest element. | `[3, 1, 2].argmax` is `0` |
| `cumsum(xs) -> [T]` | Running totals. | `[1, 2, 3].cumsum` is `[1, 3, 6]` |
| `diff(xs) -> [T]` | Differences of neighbors. | `[1, 4, 9].diff` is `[3, 5]` |
| `normalize(xs) -> [float]` | Min-max scale to `0..1`. | `[0.0, 5.0, 10.0].normalize` is `[0.0, 0.5, 1.0]` |
| `dot(xs, ys)` | Dot product. | `dot([1, 2], [3, 4])` is `11` |

## Maps

Keys must be `int` or `str`. Iteration is in insertion order.

| Signature | Description | Example |
|---|---|---|
| `len(m) -> int` | Number of entries. | `{"a": 1}.len` is `1` |
| `keys(m) -> [K]` | Keys in insertion order. | `m.keys` |
| `values(m) -> [V]` | Values in insertion order. | `m.values` |
| `has(m, k) -> bool` | Is the key present? | `m.has("a")` |
| `get(m, k) -> ?V` | Safe lookup (same as `m[k]`). | `m.get("a") ?? 0` |
| `remove(m, k) -> bool` | Remove a key in place. Returns whether it existed. | `m.remove("a")` |
| `m[k]` | Lookup returning `?V`. | `m["a"] ?? 0` |
| `m[k] = v` | Set a key. | `m["b"] = 2` |
| `m[k] += 1` | Update; a missing key starts at the zero value. | `m["c"] += 1` |

## Data and IO

File operations return results, so pair them with `try` or `??`. Remember that file contents, command-line arguments, environment variables, and stdin all come from outside the program. Aryan checks their types, not what they contain, so validate them before you trust them (see [safety.md](safety.md)).

| Signature | Description | Example |
|---|---|---|
| `read_file(path) -> !str` | Read a whole file. | `text := try read_file("a.txt")` |
| `write_file(path, s) -> !` | Write (overwrite) a file. | `try write_file("a.txt", "hi")` |
| `append_file(path, s) -> !` | Append to a file. | `try append_file("a.txt", "more")` |
| `read_lines(path) -> ![str]` | Read a file as lines. | `ls := try read_lines("a.txt")` |
| `read_csv(path) -> ![[str]]` | Read a CSV file into rows of strings. | `rows := try read_csv("d.csv")` |
| `parse_csv(s) -> [[str]]` | Parse CSV text. | `parse_csv("a,b\n1,2")` |
| `to_csv(rows) -> str` | Render rows as CSV text, quoting fields when needed. A row with one empty field survives a round trip through `parse_csv`. | `to_csv([["a", "b"], ["1", "2"]])` |
| `table(rows)` | Print a box-drawn table, with numbers right-aligned. Rows can be `[[str]]` (the first row is the header), a list of critters (the columns come from the fields), or `[[T]]`. | `table(rows)` |
| `bars(labels, values)` | Print a text bar chart. | `bars(["a", "b"], [3, 5])` |
| `exists(path) -> bool` | Does the path exist? | `exists("a.txt")` |
| `input() -> ?str` | Read a line from stdin, `nothing` at end of input. `ask` is the friendlier version that gives `""` instead. | `input() ?? ""` |
| `args() -> [str]` | Command-line arguments passed to the program. | `args()` |
| `env(name) -> ?str` | Read an environment variable. | `env("HOME") ?? "?"` |
| `exit(code)` | Exit the program with a status code. | `exit(0)` |
| `now() -> float` | Unix time in seconds. | `now()` |
| `clock() -> float` | Monotonic seconds, good for timing. | `t := clock()` |
| `sleep(ms)` | Sleep for `ms` milliseconds. | `sleep(250)` |

## Joke builtins

All of these are real and tested. The stories behind them are in [jokes.md](jokes.md).

| Signature | Description | Example |
|---|---|---|
| `Tatted()` | Prints `bzzzzzzzt 🖋️` to stderr, then a random piece of ASCII-art tattoo flash and `(it's permanent now. no takebacks.)` to stdout. | `Tatted()` |
| `Tatted(x) -> str` | `str(x)` in blackletter unicode. | `Tatted("aryan")` is `𝔞𝔯𝔶𝔞𝔫` |
| `fr(x) -> T` | Debug-print `🔍 fr fr (line N): <value>` to stderr, return `x` unchanged. | `y := fr(2 + 2)` |
| `no_cap(cond)` / `no_cap(cond, msg)` | Assertion. On failure prints `🧢 cap detected (line N): msg` and exits with status 1. | `no_cap(1 + 1 == 2, "math broke")` |
| `skill_issue(msg)` | Crash on purpose: `💀 skill issue (line N): msg`, exit status 1. | `skill_issue("nope")` |
| `bruh(msg)` | Warning to stderr: `😑 bruh (line N): msg`. | `bruh("that looks off")` |
| `mid(xs)` | Median. Same as `median`. | `[1, 3, 2].mid` |
| `sigma(xs)` | Sum. Same as `sum`. | `[1, 2, 3].sigma` |
| `goat(xs)` | Max. Same as `max`. | `[1, 9, 3].goat` |
| `flop(xs)` | Min. Same as `min`. | `[1, 9, 3].flop` |
| `highkey(s) -> str` | Uppercase. Same as `upper`. | `"hi".highkey` |
| `lowkey(s) -> str` | Lowercase. Same as `lower`. | `"HI".lowkey` |
| `based(s) -> str` | Base64-encode. | `based("hi")` is `"aGk="` |
| `unbased(s) -> !str` | Base64-decode. It fails on malformed input, including a leftover single character. | `unbased("aGk=") ?? ""` |
| `sus(xs) -> [T]` | The outliers: values more than 2 standard deviations from the mean. | `sus([1, 2, 1, 2, 1, 2, 100])` is `[100]` |
| `cook(xs) -> [T]` | A shuffled copy. | `[1, 2, 3].cook` |
| `vibe_check() -> bool` | Random `yep` or `nope`. | `vibe_check()` |
| `mog(a, b) -> T` | Returns whichever value mogs the other and prints `🗿 X mogs Y` to stderr. Numbers are compared by size, anything else by `aura`. | `mog(3, 7)` is `7` |
| `yap(n) -> str` | `n` words of filler. | `yap(5)` |
| `aura(x) -> int` | Deterministic aura score from -9999 to 9999. | `aura("aryan")` |
| `bet() -> bool` | Prints `bet.` and returns `yep`. | `bet()` |
| `ratio(a, b) -> float` | `a / b * 100`, as a percentage. | `ratio(1, 4)` is `25.0` |
| `touch_grass(ms)` | Sleeps, printing `🌱 touching grass...` to stderr. | `touch_grass(500)` |
