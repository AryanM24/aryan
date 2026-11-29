# Security Policy

Aryan is a compiler, so a security bug here is usually a way to make a program that is written in safe Aryan do something that safe Aryan should never allow. [docs/safety.md](docs/safety.md) lists exactly what the language promises and what it does not.

## Supported versions

| Version | Supported |
|---|---|
| 1.1.x | yes |
| 1.0.x | no, please upgrade to 1.1 |

## How to report a vulnerability

Please report it privately. Go to the **Security** tab of [AryanM24/aryan](https://github.com/AryanM24/aryan), choose **Report a vulnerability**, and open a security advisory. Please do not open a public issue for something that could be exploited.

It helps a lot if you include the smallest `.aryan` program that shows the problem, the output you got, the version (`aryan version`), your C compiler and its version, and whether the same program also fails with `aryan run --safe`.

I will reply as soon as I can, add a regression test, fix it, and credit you in [docs/bugs-found.md](docs/bugs-found.md) if you would like that.

## What counts as a security bug

These are bugs, and I want to hear about them:

- A safe Aryan program that reads or writes memory out of bounds, uses freed memory, or dereferences a null pointer.
- A safe Aryan program that triggers undefined behaviour in the generated C (anything AddressSanitizer or UndefinedBehaviorSanitizer reports under `--safe`).
- A string, identifier, or other piece of source text that ends up as C code or as a format string instead of data.
- An input that makes the compiler itself crash, hang, or run code while it only parses and type-checks (`aryan check`).
- A runtime function whose result can be made to disagree with its documentation in a way that matters for security, for example a parser that accepts input it says it rejects.

## What does not count

These are known and documented, so they are not vulnerabilities, although I am happy to discuss them as ordinary issues:

- Running out of memory, because version 1 never frees memory.
- A stack overflow from unbounded recursion. It is caught and reported with exit status 101, but it is still a crash.
- Bugs in `clang`, `gcc`, or the C library.
- An Aryan program doing something its user has permission to do, such as reading a file. Aryan is not a sandbox.
- Integer overflow wrapping around, which is defined behaviour.
