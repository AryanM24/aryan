# The Joke Builtins

Aryan's goals are speed, terseness, and fun, and the joke builtins cover the third one. They are real functions. They compile, they run, and they are tested. They are just, shall we say, *not necessary*.

Like every builtin, each works as `f(x)` or `x.f()`.

---

## `Tatted()` and `Tatted(x)`: the star of the show

### `Tatted()`

Call it with no arguments and Aryan makes a decision on your behalf. It prints:

```
bzzzzzzzt 🖋️
```

then a random piece of ASCII-art tattoo flash (a different one each time), then:

```
(it's permanent now. no takebacks.)
```

There is absolutely no reason to call it. That is the whole point. Putting it in a loop is a statement about who you are as a person.

```aryan
Tatted()
```

### `Tatted(x)`

Hand it any value and it returns a `str` of `str(x)` inked in 𝔣𝔯𝔞𝔨𝔱𝔲𝔯 blackletter unicode, the way it would look scrawled across a neck.

```aryan
shout(Tatted("aryan"))          # 𝔞𝔯𝔶𝔞𝔫
shout(Tatted("no regrets"))
shout(Tatted(2026))
```

Because the result is an ordinary string, it composes with everything else:

```aryan
ink := Tatted("aryan")
shout("name: {ink}")
```

Lore: every language has a hello world. Aryan has a hello world and a tattoo parlor.

---

## Debugging, but with attitude

### `fr(x)`: "for real"

Prints `🔍 fr fr (line N): <value>` to stderr and returns `x` unchanged, so you can wrap it around any expression mid-pipeline. It is Rust's `dbg!` with better vibes.

```aryan
total := (1..=10) |> map(_ * 2) |> fr |> sum
```

### `no_cap(cond)` / `no_cap(cond, msg)`: the assertion

If the condition is false, prints `🧢 cap detected (line N): msg` and exits with status 1. "No cap" means "I'm not lying", and now the compiler checks.

```aryan
no_cap(1 + 1 == 2, "arithmetic is broken")
```

### `skill_issue(msg)`: crash on purpose

Prints `💀 skill issue (line N): msg` and exits 1. Compile errors use the same skull because everyone gets one eventually.

```aryan
perhaps args().len == 0 { skill_issue("pass at least one argument") }
```

### `bruh(msg)`: a mild warning

Prints `😑 bruh (line N): msg` to stderr and carries on. For things that are not an error, just disappointing.

```aryan
bruh("this config looks suspicious")
```

---

## Statistics, renamed

Same functions, better names. Pick whichever you can say with a straight face.

| Joke | Real thing | Why |
|---|---|---|
| `mid(xs)` | `median` | The middle. Mid. |
| `sigma(xs)` | `sum` | Σ, the sigma grindset. |
| `goat(xs)` | `max` | Greatest of all time. |
| `flop(xs)` | `min` | The worst performer. |
| `highkey(s)` | `upper` | Loud on purpose. |
| `lowkey(s)` | `lower` | Subtle on purpose. |

```aryan
scores := [3, 9, 4, 7]
shout("goat {scores.goat ?? 0}, flop {scores.flop ?? 0}, sigma {scores.sigma}")
```

### `sus(xs)`

Returns the outliers: every value more than 2 standard deviations from the mean. The data point that looks a little off, now with a formal definition.

```aryan
shout([10, 11, 9, 10, 12, 10, 11, 10, 9, 400].sus)       # [400]
```

---

## Encoding

### `based(s)` and `unbased(s)`

`based(s)` base64-encodes a string ("based64"). `unbased(s)` decodes it and returns a `!str`, since not everything on the internet is based.

```aryan
secret := based("aryan")
shout(secret)
shout(unbased(secret) ?? "not based")
```

---

## Randomness and chaos

### `cook(xs)`

Returns a shuffled copy. Let him cook.

```aryan
shout((1..=5).cook)
```

### `vibe_check()`

Returns a random `yep` or `nope`. Industry-standard decision making.

```aryan
perhaps vibe_check() { shout("we ship it") } otherwise { shout("we do not ship it") }
```

### `yap(n)`

`n` words of meaningless corporate/gen-z filler. Surprisingly useful as fake test data.

```aryan
shout(yap(12))
words := yap(100).words
shout(words.len)
```

---

## Social

### `mog(a, b)`

Puts two values head to head and returns whichever one mogs the other. It also announces the result on stderr (`🗿 7 mogs 3`). Numbers are judged by size. Everything else (strings, lists, critters) is judged by `aura`, so the outcome is deterministic and has nothing to do with merit.

```aryan
shout(mog(3, 7))                       # 🗿 7 mogs 3   then prints 7
winner := mog("aryan", "everyone else")
```

### `aura(x)`

A deterministic, scientifically meaningless aura score from -9999 to 9999 for any value. The same input always gets the same aura, which is more consistency than most things in life.

```aryan
shout(aura("aryan"))
shout(aura([1, 2, 3]))
```

### `bet()`

Prints `bet.` and returns `yep`.

### `ratio(a, b)`

`a / b * 100` as a float. A percentage, or a Twitter insult, depending on mood.

```aryan
shout(ratio(1, 4))              # 25.0
```

### `touch_grass(ms)`

Sleeps for `ms` milliseconds while printing `🌱 touching grass...` to stderr. Recommended after long compile-error sessions.

```aryan
touch_grass(1000)
```

---

## A note on seriousness

All of these are deterministic where they say they are (`aura`, `based`, `mid`, ...) and random where they say they are (`cook`, `vibe_check`, `yap`, the tattoo flash). Use `seed(n)` for repeatable chaos.
