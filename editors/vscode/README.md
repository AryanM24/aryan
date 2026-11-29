# Aryan for VS Code

Syntax highlighting, snippets and editing support for [Aryan](https://github.com/AryanM24/aryan) (`.aryan` files, and the older `.ary`).

## Features

- TextMate grammar: comments, strings with `{...}` interpolation and escapes, numbers, keywords
  (`spell summon brew yeet perhaps otherwise spin chant in bail skip oops try peek critter and or not`,
  and the plain-English `fn if else elif while for return break continue is`),
  constants (`yep nope true false nothing`), types, function definitions and calls, pipelines (`|>`), `??`, `++`, `^`,
  `:=`, ranges, lambdas (`|x| ...`), the `_` placeholder, and all builtins including `Tatted` and the other joke builtins.
- Language configuration: `#` comments, bracket matching, auto-closing pairs, indentation on `{` / `}`.
- Snippets: `spell`, `perhaps`, `chant`, `peek`, `critter`, `main`, `lambda`, `read_csv`, and more.

## Install

Copy or symlink this folder to `~/.vscode/extensions/aryan-lang` and restart VS Code, or build a package:

```
npx @vscode/vsce package
code --install-extension aryan-lang-1.2.0.vsix
```

## License

MIT. Copyright (c) 2026 Aryan.
