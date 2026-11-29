# The Joke Builtins

Aryan has three goals, which are speed, terseness, and fun, and the joke builtins are how I take the third one seriously. They are real functions. They compile, they run, and they are covered by `tests/cases/jokes.aryan`. They are also not necessary, and I am not going to pretend otherwise.

The examples on this page are written with the playful keywords (`shout`, `perhaps`, `otherwise`) on purpose, because this is the page where they belong. Since 1.2 every one of them also works with the plain words, so `perhaps vibe_check() { ... }` can be written `if vibe_check() { ... }` and `shout(x)` can be written `say x`. Nothing on this page changes if you do that.

Like every builtin, each of them works as `f(x)` or `x.f()`. I keep the list short on purpose. A joke only stays funny if there are a few good ones, so in 1.1 I removed three of them (`npc`, `delulu`, and `rizz`) because I did not like them, and I added `mog` in their place.

---

## `Tatted()` and `Tatted(x)`: the star of the show

### `Tatted()`

Call it with no arguments and Aryan makes a decision for you. It prints `bzzzzzzzt 🖋️` to stderr, then a random piece of ASCII-art tattoo flash to stdout, then the line `(it's permanent now. no takebacks.)`. This is the output from one run:

```aryan
Tatted()
```

```
        .-"""-.
       /  _ _  \        “ MOM ”
       | (o)(o) |   <3 forever <3
        \  ^   /
         '---'
(it's permanent now. no takebacks.)
```

The picture is different from run to run unless you call `seed(n)` first. There is no reason to call it, which is the point. Putting it in a loop says something about who you are as a person.

### `Tatted(x)`

Give it any value and it returns a `str` of `str(x)` written in 𝔣𝔯𝔞𝔨𝔱𝔲𝔯 blackletter, the way it would look across a neck:

```aryan
shout(Tatted("aryan"))          # 𝔞𝔯𝔶𝔞𝔫
shout(Tatted("no regrets"))     # 𝔫𝔬 𝔯𝔢𝔤𝔯𝔢𝔱𝔰
shout(Tatted(2026))             # 2026
```

Numbers have no blackletter form, so they come back unchanged. The result is an ordinary string, which means it works anywhere a string does:

```aryan
ink := Tatted("aryan")
shout("name: {ink}")            # name: 𝔞𝔯𝔶𝔞𝔫
```

Every language has a hello world. Aryan has a hello world and a tattoo parlor.

---

## Debugging, but with attitude

### `fr(x)`: "for real"

`fr` prints `🔍 fr fr (line N): <value>` to stderr and returns `x` unchanged, so you can put it in the middle of a pipeline without changing what the pipeline does. It is Rust's `dbg!` with a different attitude. Because it writes to stderr, it never mixes into your program's output.

```aryan
total := (1..=10) |> map(_ * 2) |> fr |> sum
shout(total)                    # 110
```

The `fr` line, on stderr, is `🔍 fr fr (line 1): [2, 4, 6, 8, 10, 12, 14, 16, 18, 20]`.

### `no_cap(cond)` and `no_cap(cond, msg)`: the assertion

If the condition is false, `no_cap` prints `🧢 cap detected (line N): msg` and exits with status 1. "No cap" means "I'm not lying", and now the compiler checks.

```aryan
no_cap(1 + 1 == 2, "arithmetic is broken")
```

### `skill_issue(msg)`: crash on purpose

Prints `💀 skill issue (line N): msg` and exits with status 1. Compile errors start with the same skull, because eventually everyone gets one.

```aryan
perhaps args().len == 0 { skill_issue("pass at least one argument") }
```

### `bruh(msg)`: a mild warning

Prints `😑 bruh (line N): msg` to stderr and keeps going. It is for things that are not errors, only disappointing.

```aryan
bruh("this config looks suspicious")
```

---

## Statistics, renamed

These are the same functions as the real ones, with better names. Pick whichever you can say with a straight face.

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
shout("goat {scores.goat ?? 0}, flop {scores.flop ?? 0}, sigma {scores.sigma}")   # goat 9, flop 3, sigma 23
```

### `sus(xs)`

Returns the outliers, which are all the values more than 2 standard deviations from the mean. It is the data point that looks a little off, with a formal definition attached.

```aryan
shout([10, 11, 9, 10, 12, 10, 11, 10, 9, 400].sus)       # [400]
```

---

## Encoding

### `based(s)` and `unbased(s)`

`based(s)` base64-encodes a string (it is "based64"). `unbased(s)` decodes it and returns a `!str`, because not everything on the internet is based, and a malformed input is reported as a failure instead of guessed at.

```aryan
secret := based("aryan")
shout(secret)                                # YXJ5YW4=
shout(unbased(secret) ?? "not based")        # aryan
```

---

## Randomness and chaos

### `cook(xs)`

Returns a shuffled copy. Let him cook.

```aryan
shout((1..=5).cook)             # a different order on each run, for example [5, 1, 2, 3, 4]
```

### `vibe_check()`

Returns a random `yep` or `nope`, which is how a surprising number of real decisions get made.

```aryan
perhaps vibe_check() { shout("we ship it") } otherwise { shout("we do not ship it") }
```

### `yap(n)`

Gives you `n` words of meaningless corporate and internet filler. It turns out to be useful as fake test data.

```aryan
shout(yap(12))
words := yap(100).words
shout(words.len)                # 100
```

---

## Social

### `mog(a, b)`

`mog` puts two values head to head and returns whichever one mogs the other. It announces the result on stderr, for example `🗿 7 mogs 3`, so the winner is returned as a value and the announcement never mixes into your output. Numbers are judged by size. Everything else (strings, lists, critters) is judged by `aura`, which means the outcome is deterministic and has nothing to do with merit.

```aryan
shout(mog(3, 7))                           # prints 7, and 🗿 7 mogs 3 goes to stderr
winner := mog("aryan", "everyone else")    # 🗿 aryan mogs everyone else
```

### `aura(x)`

A deterministic, scientifically meaningless aura score from -9999 to 9999 for any value. The same input always gets the same aura, which is more consistency than most things offer.

```aryan
shout(aura("aryan"))            # 2495
shout(aura([1, 2, 3]))          # -6840
```

### `bet()`

Prints `bet.` and returns `yep`.

### `ratio(a, b)`

Returns `a / b * 100` as a float. It is a percentage, or an insult on social media, depending on the mood.

```aryan
shout(ratio(1, 4))              # 25.0
```

### `touch_grass(ms)`

Sleeps for `ms` milliseconds and prints `🌱 touching grass...` to stderr while it does. I recommend it after a long session of compile errors.

```aryan
touch_grass(1000)
```

---

## The keywords are jokes too

The builtins are not the only joke in the language. `spell`, `chant`, `spin`, `perhaps`, `otherwise`, `yeet`, `bail`, `skip`, `yep`, `nope`, `brew`, and `critter` came first, and I kept them when I added the plain-English words in 1.2 (`fn`, `for`, `while`, `if`, `else`, `return`, `break`, `continue`, `true`, `false`). They are the same words to the compiler, so a program can use either set or mix both. The reasons for keeping them are in [design.md](design.md#the-playful-keywords).

---

## A note on seriousness

Each of these is deterministic where it says it is (`aura`, `based`, `mid`) and random where it says it is (`cook`, `vibe_check`, `yap`, the tattoo flash), and `seed(n)` makes the random ones repeatable. The jokes also go through the same safety checks as everything else, since they live in the same C runtime and run under the same sanitizers. A funny function that corrupts memory would not be funny.
