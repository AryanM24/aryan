# Bugs Found by the Test Tooling

A language that claims to be safe should show its mistakes. This page lists the real bugs that my tests and sanitizers have caught in Aryan, what broke, which tool found it, and how I fixed it. Every one of them was in the C runtime that sits underneath the compiler, and none of them was a mistake in the type checker, which says something about where the risk lives when you compile to C: the compiler can be careful and the runtime can still hold undefined behaviour.

The tools are described in [safety.md](safety.md). In short, `tests/runtime/` holds 575 unit tests that run under AddressSanitizer (ASan) and UndefinedBehaviorSanitizer (UBSan), `tests/robustness.rs` mutates programs to make sure the compiler never crashes, and the benchmarks in `bench/` catch speed problems. Each fix below has a unit test that fails without it.

## Summary

| # | Where | Class | Found by |
|---|---|---|---|
| 1 | `random_int` | signed overflow | UBSan |
| 2 | `ar_copy_buf`, `ar_print`, `ar_write_file`, `starts_with`, `ends_with`, `to_csv` | `memcpy` and `fwrite` with a null pointer and zero length | UBSan |
| 3 | `range` | element-count overflow | unit test |
| 4 | `chunk` | size overflow | unit test |
| 5 | `parse_int` | wrapped on overflow | unit test |
| 6 | `parse_int` | accepted `_` as `0` | unit test |
| 7 | `parse_float` | accepted `nan`, `inf`, hex floats, embedded NUL | unit test |
| 8 | `fixed` | buffer truncation and over-read | unit test, ASan |
| 9 | `chr` | encoded surrogates as invalid UTF-8 | unit test |
| 10 | `unbased` | accepted a lone leftover character | unit test |
| 11 | `percentile` | `nan` bypassed the range check | unit test |
| 12 | `to_csv` | dropped a row with one empty field | round-trip unit test |
| 13 | `Tatted(x)` | read past the end of truncated UTF-8 | ASan |
| 14 | `sort` | 5x slower than needed (not a safety bug) | benchmark |

## Found by the runtime unit tests and sanitizers

### 1. `random_int(INT64_MIN, INT64_MAX)` overflowed a signed integer

**What broke.** `random_int(lo, hi)` computed the size of the range as `hi - lo + 1` in signed arithmetic. With the widest possible range, `hi - lo` is bigger than any `int64_t`, so the subtraction overflowed, which is undefined behaviour in C even though `-fwrapv` hides it in generated programs.

**How it was found.** UBSan, in a unit test that asked for the full 64-bit range.

**Fix.** The span is computed in `uint64_t`, where wrapping is defined. When the span wraps to zero (the range covers all 2^64 values) the function returns a raw random word. Any pair of bounds with `lo <= hi` is now valid, and a backwards range panics.

### 2. `memcpy` and `fwrite` with a null pointer and a zero length

**What broke.** The runtime represents an empty string or list with a null pointer. Calls like `memcpy(dst, NULL, 0)` and `fwrite(NULL, 1, 0, f)` look harmless, but the C standard says the pointer arguments must be valid even when the length is zero, so they are undefined behaviour and the compiler is allowed to assume the pointer is non-null afterwards. This affected `ar_copy_buf`, `ar_print`, `ar_write_file`, `starts_with`, `ends_with`, and `to_csv`.

**How it was found.** UBSan, which reports "null pointer passed as argument" for these calls, while running the unit tests on empty inputs.

**Fix.** Each call is guarded with a length check (`if (n > 0) memcpy(...)`), which is why you can see lines like `if (s.len > 0) fwrite(...)` in `core.c`. The unit tests include the empty string and the empty list for every function that copies.

### 3. `range` overflowed its element count

**What broke.** `range(a, b)` works out how many elements to allocate from `b - a`. With extreme bounds such as `range(INT64_MIN, INT64_MAX)` that subtraction overflowed in signed arithmetic, so the element count was wrong.

**How it was found.** A unit test that called `range` with extreme bounds.

**Fix.** The count is computed in `uint64_t` (the comment in `ar_range` says "so extreme bounds can't overflow"), for positive and negative steps. A range that is too big to hold now fails in the allocator, which prints `aryan: out of memory` and exits with status 102, instead of computing a nonsense size.

### 4. `chunk` overflowed for huge sizes

**What broke.** `xs.chunk(n)` added `n` to an index to find the end of each piece, and a very large `n` made that addition overflow.

**How it was found.** A unit test with a chunk size near `INT64_MAX`.

**Fix.** The end of a piece is now `l.len - i > size ? i + size : l.len`, which never adds when the piece would reach the end, and the number of pieces is `len / size` plus one if there is a remainder. `(1..=3).chunk(9223372036854775807)` returns `[[1, 2, 3]]`.

### 5. `parse_int` wrapped on overflow

**What broke.** `parse_int("18446744073709551624")` returned `4`. That number is 2^64 + 8, and the parser multiplied and added in 64 bits without checking for overflow, so the digits wrapped around. A program that validates a number by parsing it could accept a value that is nothing like what the user typed.

**How it was found.** A unit test that parsed the first number above 2^64.

**Fix.** The parser accumulates in `uint64_t` and checks `v > (limit - d) / 10` before each step, where the limit is `INT64_MAX`, or one more for a negative number. Anything that does not fit in an `int64_t` fails, and `-9223372036854775808` is still accepted. Now `parse_int("18446744073709551624")` returns the failure ``18446744073709551624` isn't a whole number``.

### 6. `parse_int` accepted `_` as `0`

**What broke.** The parser skips underscores so that `1_000` works, but it did not require a digit to be present, so the string `"_"` parsed as `0`.

**How it was found.** A unit test of malformed inputs.

**Fix.** A `digits` flag records whether at least one real digit was seen, and the parse fails without it. `parse_int("_")` now reports ``_` isn't a whole number``.

### 7. `parse_float` accepted `nan`, `inf`, hex floats, and embedded NUL

**What broke.** `parse_float` leaned on `strtod`, which understands more than a decimal number. It accepts `nan`, `inf`, and hex floats like `0x1p3`, and because the string was handed over as a C string, an embedded NUL byte ended the parse early and let the rest of the input be ignored.

**How it was found.** A unit test with strings that `strtod` is known to accept.

**Fix.** Every character must be one of `0123456789+-.eE` (a NUL is not), the input may be at most 300 characters, and `strtod` must consume the whole string. The words `nan` and `inf` are no longer accepted. One sharp edge remains: `parse_float("1e999")` succeeds and returns `inf`, because `strtod` overflows to infinity, so a program that needs a finite number should check for that itself.

### 8. `fixed(x, digits)` truncated and over-read for huge values

**What broke.** `fixed(10.0 ^ 300.0, 30)` needs about 332 characters (301 digits, the point, and 30 decimals), but the output buffer was smaller than that. `snprintf` returns the length it wanted and not the length it wrote, so the function copied more bytes than the buffer held.

**How it was found.** A unit test with a very large value and the maximum number of digits, with ASan watching the buffer.

**Fix.** The buffer is 512 bytes, the number of digits is limited to 30, and the length is clamped to the buffer if `snprintf` reports more. `fixed(10.0 ^ 300.0, 30).len` is `332`.

### 9. `chr(i)` encoded surrogates as invalid UTF-8

**What broke.** The code points `U+D800` to `U+DFFF` are not characters, but `chr(55296)` encoded one anyway and produced a three-byte sequence that is not valid UTF-8. Aryan strings are supposed to always be valid UTF-8, and the decoder in `len` and indexing assumes it.

**How it was found.** A unit test that called `chr` on every boundary of the Unicode range.

**Fix.** Surrogates, negative numbers, and values above `0x10FFFF` give the replacement character `U+FFFD`, so the result is always valid UTF-8.

### 10. `unbased` accepted a lone leftover character

**What broke.** Base64 packs 3 bytes into 4 characters, so a valid input can leave 2 or 3 characters at the end but never exactly 1. The decoder accepted a single trailing character and decoded it into bits that did not exist, which meant `unbased("a")` succeeded.

**How it was found.** A unit test of malformed base64.

**Fix.** The decoder counts the base64 characters it has consumed, and a count that leaves a remainder of 1 modulo 4 is a failure, so `unbased("a")` reports `that's not base64 (not based)`.

### 11. `percentile(xs, nan)` skipped the range check

**What broke.** The check that `p` lies between 0 and 100 was written as `if (p < 0 || p > 100) panic`, and every comparison with `nan` is false, so a `nan` went straight through and was used to compute an array index.

**How it was found.** A unit test that passed `nan` as the percentile.

**Fix.** The check is written as `!(p >= 0 && p <= 100)`, so a `nan` fails it, and it panics with `percentile must be between 0 and 100, got nan`.

### 12. `to_csv` dropped a row whose only field was empty

**What broke.** A row containing a single empty field, `[""]`, was written as an empty line, and an empty line is ignored when you parse the text back, so the row disappeared. Data did not survive `parse_csv(to_csv(rows))`.

**How it was found.** A round-trip unit test (write, parse, compare) over awkward rows.

**Fix.** `to_csv` now quotes a field that is empty and alone in its row (the source says "a lone empty field must be written "" or the row vanishes"), and `""` parses back to `[""]`. `parse_csv(to_csv([[""]]))` is now `[[""]]`.

### 13. `Tatted(x)` read past the end of truncated UTF-8

**What broke.** The blackletter conversion decodes each character from UTF-8 and trusts the lead byte to say how many bytes follow. If a string ended in the middle of a character, the decoder read bytes that were past the end of the string.

**How it was found.** ASan, on a test that fed the function a truncated sequence.

**Fix.** The length of the character is clamped to what is left (`if (i + n > s.len) n = s.len - i`), so the truncated bytes are passed through and nothing past the end is read.

## Found by a benchmark

### 14. `sort` was 5x slower than it needed to be

**What broke.** This was not a safety bug, but it is a bug in a language that sells speed. `sort` used one generic comparator that was called through a function pointer for every comparison, so the compiler could not inline it or keep numbers in registers.

**How it was found.** The data pipeline benchmark in `bench/dataproc.ary` was well behind Rust, and profiling showed that the sort was most of the time.

**Fix.** `sort` on `[int]` and `[float]` now uses a merge sort that is written for the element type (`ar_msort_i64` and `ar_msort_f64`). The data benchmark went from 0.50 s to 0.19 s. The remaining gap to Rust (0.09 s) is the intermediate lists, which are described in the [README](../README.md#benchmarks).

## Found by the differential fuzzer

Results are added as the fuzzer runs.
