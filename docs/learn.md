# Learn Aryan in a day

This page teaches you Aryan from nothing. You do not need to have programmed before. There are 11 lessons, each one takes about 20 minutes, and each one builds on the one before it, so go in order. Every example is a real file in [`examples/learn/`](../examples/learn), and the output under each one is what the compiler printed when I ran that file.

My goal for the language is that you can learn all of it in a day and then figure out the rest on your own, while still being able to do a lot with very little code. If a lesson makes you feel lost, that is a bug in the lesson, so please [open an issue](https://github.com/AryanM24/aryan/issues).

## Before you start

You need the `aryan` program, which the [README](../README.md#install-and-usage) explains how to build. Then there are three ways to try code.

**1. The prompt.** Type `aryan` with nothing after it. You can type a line, press enter, and see the answer, which makes it the fastest way to test an idea. Type `:quit` to leave.

```
$ aryan
aryan 1.2.0 repl. type code, `:reset` to start over, `:quit` to leave.
aryan> x = 4
aryan> x * 2
8
aryan> :quit
```

**2. A file.** Make a starter program with `aryan new hello`. It writes `hello.aryan`, and you run it with `aryan hello.aryan`. Change the file, run it again, and see what changed. This is how you will do most of the lessons.

**3. One line.** `aryan -e 'say sum(1 to 100)'` runs a single line and exits. It prints `5050`.

If you type a command wrong, for example `aryan rnu hello.aryan`, Aryan tells you that there is no file called `rnu` and points you to `aryan help`. Nothing breaks, so you can experiment without worrying.

## Lesson 1: say

`say` prints something on the screen. You can give it several values separated by commas, and it puts a space between them. A `#` starts a comment, which is a note for you that Aryan ignores.

```aryan
# Lesson 1: say prints things. Anything after a # is a comment.

say "Hello, world!"
say "I am learning Aryan"
say "one plus one is", 1 + 1
say 2 * 3, "and", 10 - 4
```

```
Hello, world!
I am learning Aryan
one plus one is 2
6 and 6
```

Notice that `say` has no brackets, and that `1 + 1` was worked out before it was printed. Text goes inside double quotes and numbers do not.

**Try it:** make `say` print your name, and then your age plus 10.

## Lesson 2: variables and math

A variable is a name for a value, so you can use the value again later. Writing `age = 16` creates a variable called `age`, and writing `age = age + 1` changes it. Inside a piece of text, `{age}` is replaced by the value. If you want a value that must never change, write `:=` instead of `=`, and Aryan will stop you if you try to change it later.

```aryan
# Lesson 2: variables hold values, and math works the way you expect.

age = 16
say "age is", age
age = age + 1
say "next year:", age

name = "Aryan"
say "Hi, {name}! You are {age} years old."

pi := 3.14159
say "pi is", pi

apples = 7
apples += 3
say "apples:", apples

say 7 + 2, 7 - 2, 7 * 2
say 7 / 2
say 7 % 2
say 2 ^ 10
say 7.0 / 2.0
say to_float(7) / 2.0
```

```
age is 16
next year: 17
Hi, Aryan! You are 17 years old.
pi is 3.14159
apples: 10
9 5 14
3
1
1024
3.5
3.5
```

Two things here are worth slowing down for. First, `7 / 2` is `3` and not `3.5`, because both numbers are whole numbers (an `int`), so the answer is a whole number too. When you want the decimal answer, use numbers with a point (a `float`), like `7.0 / 2.0`, or turn one into a float with `to_float`. Second, `%` gives the remainder, so `7 % 2` is `1`, and `^` is a power, so `2 ^ 10` is `1024`.

Aryan will not mix whole numbers and decimals without telling you, because a silent conversion is a place where a number can change without you noticing. If you try, the compiler stops and explains:

```text
say 1 + 1.5
```

```
💀 skill issue: can't `+` a `int` and a `float`
 --> mix.aryan:1:7
  |
1 | say 1 + 1.5
  |       ^
  = hint: aryan will never mix ints and floats secretly - use `to_float(x)` or `to_int(x)`
```

**Try it:** work out how many seconds are in a day, using variables for hours, minutes, and seconds.

## Lesson 3: text

Text in Aryan is called a string. You can ask the person running your program for some text with `ask`, which prints a question and waits for them to type an answer. If nobody types anything, `ask` gives back an empty string `""`, so it is a good habit to check for that, as the second line does.

```aryan
# Lesson 3: text. If you type nothing when it asks, the program still works.

name = ask "What's your name? "
if name = "": name = "friend"
say "Hi, {name}!"

word = "Aryan"
say word.len
say word.upper
say word.lower
say word[0..2]
say word ++ " rocks"
say "ab".repeat(3)
say "hello world".replace("world", "there")
say "a,b,c".split(",")
say "the quick brown fox".words
say "Aryan" in "I like Aryan"
```

```
What's your name? Ada
Hi, Ada!
5
ARYAN
aryan
Ar
Aryan rocks
ababab
hello there
["a", "b", "c"]
["the", "quick", "brown", "fox"]
yep
```

The `Ada` after the question is what I typed. Everything else is Aryan.

After that come the things you can do with text. `word.len` is the number of characters, and `word[0..2]` takes characters 0 and 1 (a slice stops just before its last number, and counting starts at 0). `++` glues two pieces of text together, and `{name}` inside quotes does the same job in a more readable way. `"Aryan" in "I like Aryan"` asks whether one piece of text is inside another.

**Try it:** ask for a name, and print it backwards. (`"abc".reverse` is `cba`.)

## Lesson 4: making decisions

`if` runs some code only when a condition is true. You can write it on one line, with a colon, or you can put the code on the following lines, indented a little. `else if` and `else` cover the other cases. Inside a condition a single `=` means "is equal to", so `if name = "Ada":` reads the way you would say it out loud. `is` and `is not` work too, and so do `and`, `or`, and `not`.

```aryan
# Lesson 4: if, else if, else. Inside a condition, one = means "is equal to".

score = 93
if score >= 90: say "A"

temp = 14
if temp > 25:
    say "hot"
else if temp > 15:
    say "nice"
else:
    say "cold"

name = "Ada"
if name = "Ada": say "hi Ada"
if name is not "Bob": say "you are not Bob"

age = 17
if age >= 16 and age < 18: say "old enough to drive, too young to vote"
if not (age = 17): say "this line never prints"

# a variable made inside an if is gone when the if ends,
# so make it first and change it inside
message = "no"
if score > 50:
    message = "pass"
say message
```

```
A
cold
hi Ada
you are not Bob
old enough to drive, too young to vote
pass
```

The last part of the file shows a rule that catches nearly everybody once. A variable that you create inside an `if` (or inside a loop) disappears when that block ends. That is why `message` is created before the `if` and changed inside it. If you forget, the compiler tells you what happened:

```text
total = 0
for i in 1 to 5:
    total += i
    inner = i
say inner
```

```
💀 skill issue: unknown name `inner`
 --> scope.aryan:5:5
  |
5 | say inner
  |     ^
  = hint: `inner` was created inside a block (like an `if` or a loop), so it disappeared when the block ended.
          create it before the block, for example `inner = 0` or `inner = ""`, then change it inside
```

**Try it:** write a program that sets a number and prints `negative`, `zero`, or `positive`.

## Lesson 5: loops

A loop repeats code. `repeat 3 times:` is the simplest one. `for i in 1 to 5:` counts, and the range includes both ends, so it gives 1, 2, 3, 4, 5. `for color in [...]:` goes through a list one item at a time, and `while` keeps going as long as its condition is true. Inside any loop, `break` leaves the loop early and `continue` jumps to the next round.

```aryan
# Lesson 5: loops do the same thing again and again.

repeat 3 times: say "hip hip hooray"

for i in 1 to 5:
    say "number", i

total = 0
for n in 1 to 100:
    total += n
say "1 to 100 adds up to", total

for color in ["red", "green", "blue"]:
    say "I like", color

count = 3
while count > 0:
    say count
    count -= 1
say "liftoff"

for i in 1 to 10:
    if i % 2 = 0: continue
    if i > 7: break
    say "odd:", i
```

```
hip hip hooray
hip hip hooray
hip hip hooray
number 1
number 2
number 3
number 4
number 5
1 to 100 adds up to 5050
I like red
I like green
I like blue
3
2
1
liftoff
odd: 1
odd: 3
odd: 5
odd: 7
```

Look at `total` in the middle of that file. It starts at 0, and every round adds the next number to it, which is how you build up a result in a loop.

**Try it:** print the multiplication table for 7, from `7 * 1` up to `7 * 10`.

## Lesson 6: lists

A list holds several values in order, and it is written with square brackets. The first item is number 0, and a negative number counts from the end, so `scores[-1]` is the last one. `scores[1..4]` is a slice, which means items 1, 2, and 3.

```aryan
# Lesson 6: a list holds many values in order.

scores = [72, 95, 88, 61, 79]
say scores
say "how many:", scores.len
say "first:", scores[0]
say "last:", scores[-1]
say "middle three:", scores[1..4]

scores.push(100)
say "after push:", scores

say "sorted:", scores.sort
say "biggest:", scores.max ?? 0
say "total:", scores.sum
say "average:", fixed(scores.mean, 1)

for s in scores:
    if s >= 90: say s, "is an A"

names: [str] = []
names.push("Ada")
names.push("Alan")
say names
say names.join(" and ")
```

```
[72, 95, 88, 61, 79]
how many: 5
first: 72
last: 79
middle three: [95, 88, 61]
after push: [72, 95, 88, 61, 79, 100]
sorted: [61, 72, 79, 88, 95, 100]
biggest: 100
total: 495
average: 82.5
95 is an A
100 is an A
["Ada", "Alan"]
Ada and Alan
```

Most list operations are one word: `sort`, `sum`, `mean`, `len`. In `scores.max ?? 0`, the `?? 0` is there because a list can be empty, and an empty list has no biggest item, so it says "use 0 if there is none". Lesson 11 explains this properly. An empty list needs a type so Aryan knows what it will hold, which is why the file says `names: [str] = []`.

**Try it:** make a list of five numbers and print only the ones that are bigger than the average.

## Lesson 7: spells

A function is a named recipe, and in Aryan you can call it either `fn` or `spell`. You give it ingredients (parameters) and it gives back a result. Each parameter needs a type, such as `x: int`, so the compiler can catch mistakes for you. There are three ways to write one. The one-line form `fn double(x: int) = x * 2` works for small things. The colon form uses `return`. The brace form returns whatever its last line is.

```aryan
# Lesson 7: a spell (fn) is a named recipe you can use again.

fn double(x: int) = x * 2
say double(21)

fn greet(name: str) -> str:
    return "Hello, " ++ name ++ "!"
say greet("Ada")
say greet("Alan")

fn grade(score: int) -> str:
    if score >= 90: return "A"
    if score >= 80: return "B"
    return "keep going"
say grade(95), grade(85), grade(40)

fn area(width: float, height: float) -> float {
    width * height
}
say "area:", area(2.0, 3.5)

# any spell can also be called with a dot, as if it belonged to the value
say 5.double
```

```
42
Hello, Ada!
Hello, Alan!
A B keep going
area: 7.0
10
```

Once you have a spell, you can also call it with a dot, so `5.double` is the same as `double(5)`. This is the same reason `scores.sum` works in lesson 6, because `sum` is a spell too.

**Try it:** write a spell `is_even` that says whether a number is even, and use it on 10 and 7.

## Lesson 8: maps

A map connects a key to a value, like a phone book connects a name to a number. It is written with curly braces. You read a value with `ages["bob"]`, you add or change one by assigning to it, and `for name, age in ages:` loops over both parts at once. A map remembers the order that you added things in.

```aryan
# Lesson 8: a map connects keys to values.

ages = {"ann": 31, "bob": 25}
say ages
say ages["bob"]

ages["cy"] = 40
ages["ann"] += 1
say ages

say "dee" in ages
say ages["dee"] ?? 0

for name, age in ages:
    say name, "is", age

say ages.keys
say ages.values

counts: {str: int} = {}
for word in "the cat saw the dog and the bird".words:
    counts[word] += 1
say counts

say "to be or not to be".words.tally
```

```
{"ann": 31, "bob": 25}
25
{"ann": 32, "bob": 25, "cy": 40}
nope
0
ann is 32
bob is 25
cy is 40
["ann", "bob", "cy"]
[32, 25, 40]
{"the": 3, "cat": 1, "saw": 1, "dog": 1, "and": 1, "bird": 1}
{"to": 2, "be": 2, "or": 1, "not": 1}
```

A key that is not in the map gives back "maybe nothing", so you add `?? 0` to say what to use instead. Counting is the classic job for a map. `counts[word] += 1` works even for a word that has not been seen before, because a missing key starts at zero. An empty map needs a type for the same reason an empty list does: `{str: int}` means keys are text and values are whole numbers. The last line shows that counting words is so common that there is a one-word version, `tally`.

**Try it:** count how many times each letter appears in a word. (`"hello".chars` gives a list of letters.)

## Lesson 9: data

Real programs read data from files. This lesson writes a small CSV file (a table saved as text, with commas between the columns), reads it back, and reports on it. The file creates its own data so that it runs anywhere, and it leaves a `sales.csv` in the folder you ran it from.

```aryan
# Lesson 9: data. This writes a small CSV file, reads it back, and reports on it.

csv = "region,item,amount\nnorth,widget,12.50\nsouth,widget,9.00\nnorth,gadget,30.25\nsouth,gadget,14.75\neast,widget,8.00\n"
try write_file("sales.csv", csv)

rows = try read_csv("sales.csv")
table(rows)

totals: {str: float} = {}
for row in rows.drop(1):
    totals[row[0]] += parse_float(row[2]) ?? 0.0

say totals
bars(totals.keys, totals.values)

amounts = rows.drop(1).map(|r| parse_float(r[2]) ?? 0.0)
say "orders:", amounts.len
say "average order:", fixed(amounts.mean, 2)
say "biggest order:", amounts.max ?? 0.0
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
{"north": 42.75, "south": 23.75, "east": 8.0}
north │████████████████████████████████████████ 42.75
south │██████████████████████ 23.75
east  │███████ 8.0
orders: 5
average order: 14.90
biggest order: 30.25
```

`write_file` and `read_csv` can fail, because the file might not exist, so they need `try`. If one does fail, the program stops and says why instead of carrying on with bad data. For example, `try read_csv("missing.csv")` stops with this message and exit status 1:

```
💥 main oopsed: can't open `missing.csv`: No such file or directory
```

`read_csv` gives a list of rows, and each row is a list of text. The first row is the header, so `rows.drop(1)` skips it. The numbers are still text at that point, so `parse_float` turns them into numbers, and `?? 0.0` covers a cell that is not a number. `table` prints the rows as a table, and `bars` draws a bar chart from a list of names and a list of numbers. `|r| ...` is a small unnamed spell, which is explained in the next lesson.

**Try it:** change the file so that it also prints the total for the `widget` item only.

## Lesson 10: the shortcuts

This is where Aryan gets short. Each line below replaces a loop that you could have written with what you already know, and you can see how much smaller they are.

```aryan
# Lesson 10: shortcuts. Each of these replaces a loop.

# _ stands for "each item"
say [1, 2, 3, 4].map(_ * 10)
say [1, 2, 3, 4, 5, 6].filter(_ % 2 == 0)

# |> passes the result of one step into the next one
(1 to 100) |> filter(_ % 3 == 0) |> map(_ ^ 2) |> sum |> say

# math works on whole lists at once
say sum((1 to 100) ^ 2)
say 10 * (1 to 5)
say 10 + (1 to 3)

# a comparison gives yep or nope for every item, and that can pick items out
temps = [21.5, 30.1, 18.2, 35.0, 27.4]
say temps > 25.0
say temps[temps > 25.0]
say "days over 25:", sum(temps > 25.0)
say "average:", fixed(temps.mean, 1)
```

```
[10, 20, 30, 40]
[2, 4, 6]
112761
338350
[10, 20, 30, 40, 50]
[11, 12, 13]
[nope, yep, nope, yep, yep]
[30.1, 35.0, 27.4]
days over 25: 3
average: 26.4
```

- `_` stands for "each item". `[1, 2, 3, 4].map(_ * 10)` multiplies every item by 10, and `.filter(_ % 2 == 0)` keeps the items where the test is true. Inside `filter` you can write `=` or `==` for equals, because nothing can be assigned inside the brackets of a call.
- `|>` hands the result of one step to the next, so a long chain reads from left to right. `say` takes the whole pipeline, so `say xs |> sum` prints the sum.
- Math works on whole lists. `(1 to 100) ^ 2` squares every number, and `10 + (1 to 3)` adds 10 to each. A comparison like `temps > 25.0` gives a yep or nope for every item, and putting that in square brackets, `temps[temps > 25.0]`, keeps only the items that got a yep. That is called a mask.

If you want to name your own small function in the middle of an expression, write it like `|x| x * 2`. When Aryan cannot work out what `x` is, it asks you to write the type, like `|x: int| x * 2`.

**Try it:** with `temps` from the file, print the temperatures that are below 20, multiplied by 2.

## Lesson 11: when things go wrong

Some values might not exist, and some actions might fail. Many languages hide this and then crash later. Aryan makes you decide at the moment it can happen. A value that might be missing has a `?` in its type, and a result that might fail has a `!`. The easiest way to deal with either one is `??`, which means "use this instead".

```aryan
# Lesson 11: things that can be missing, and things that can fail.

# a value that might not exist is a ?type, and ?? gives a fallback
xs = [5, 6, 7]
say xs.first ?? 0
empty: [int] = []
say empty.first ?? -1

ages = {"ann": 31}
say ages["ann"] ?? 0
say ages["zed"] ?? 0

# parse_int can fail, because "abc" is not a number
say parse_int("42") ?? 0
say parse_int("abc") ?? 0

# a spell can fail on purpose with oops
fn safe_div(a: int, b: int) -> !int {
    if b = 0: oops "can't divide {a} by zero"
    a / b
}

peek v = safe_div(10, 2) {
    say "got", v
} otherwise why {
    say "failed:", why
}

peek v = safe_div(1, 0) {
    say "got", v
} otherwise why {
    say "failed:", why
}

say safe_div(1, 0) ?? -1
```

```
5
-1
31
0
42
0
got 5
failed: can't divide 1 by zero
-1
```

`peek v = safe_div(10, 2) { ... } otherwise why { ... }` is the careful version. It runs the first block with the answer if there was one, and the second block with the reason if there was not. Inside a spell that can fail, `oops "message"` is how you fail on purpose, and `try` passes someone else's failure up to whoever called you, which is what lesson 9 did.

There is one more kind of problem that you cannot catch, because it is a bug in your program and not a normal event. If you read past the end of a list, Aryan stops right there and tells you where, so the bug does not turn into a wrong answer later:

```
💥 aryan panic (line 2): index 10 is out of bounds (length is 3) - use get(xs, i) for a safe `?T`
```

**Try it:** write a spell that takes a list of numbers and gives back the first one doubled, or `-1` if the list is empty.

## Things to remember

These are the things that tripped me up while writing the lessons, so I am putting them in one place.

- `say (1 + 2) * 3` prints 9, because a bracket after a space starts the thing to print. `say(1)` with no space is an ordinary call, so `say(1 + 2) * 3` would not work.
- A single `=` means equals inside a condition and inside the brackets of a call, so `xs.filter(_ = 2)` works. On its own line, `x = 5` still assigns, and `ok = x = 4` is an error. Write `ok = x == 4`.
- An empty `[]` or `{}` needs a type, as in `xs: [int] = []`.
- A variable created inside a block is gone after the block. Create it first.
- When a function gets one value at a time, every `_` is that same value, so `xs.map(_ * _)` squares. When it gets two (as `reduce` does), each `_` is a different one, so `reduce(xs, 0, _ + _)` adds.

## Where to go next

- [The guide](guide.md) covers every part of the language, including critters (your own kinds of values), with more examples than fit here.
- [The standard library](stdlib.md) lists every built-in function and its type.
- Aryan also has a playful set of keywords, `spell`, `chant`, `perhaps`, `yeet`, and more, which mean exactly the same as `fn`, `for`, `if`, and `return`. You can mix them freely, and [the design notes](design.md#a-plain-english-layer-and-why-both-stay) explain why both exist.
- Run `aryan check` on any file to look for mistakes without running it, and read the error messages, because they are written to help.
- Look at [`examples/`](../examples) for longer programs, and make your own. The best way to finish learning a language is to build something you actually want.
