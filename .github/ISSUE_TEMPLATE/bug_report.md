---
name: Bug report
about: Something in Aryan is broken or surprising
title: "[bug] "
labels: bug
---

If this is a memory error or undefined behaviour that you think could be exploited, please do not file it here. Use the "Report a vulnerability" button on the Security tab instead (see SECURITY.md).

## What happened

A clear description of the bug.

## Program

```aryan
# the smallest .aryan program that shows the problem
```

## Expected

What you expected to happen.

## Actual

What happened instead. Please paste the whole error output.

## Does it happen with `--safe`?

Run `aryan run --safe file.aryan` and say whether the output is different or a sanitizer report appears. Paste the report if there is one.

## Environment

- Aryan version (`aryan version`):
- OS:
- C compiler (`clang --version` or `cc --version`):
- Rust version (`rustc --version`):
