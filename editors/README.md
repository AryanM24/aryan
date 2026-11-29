# Aryan editor support

Syntax highlighting and editing support for [Aryan](https://github.com/AryanM24/aryan) (`.aryan` files, and the older `.ary`). This is highlighting and snippets only. There is no language server yet, so errors still come from `aryan check`, which you can run from your editor's terminal. A language server is on the [roadmap](../docs/roadmap.md).

## VS Code

The extension is in `editors/vscode`.

Option 1: link or copy the folder into your extensions directory, then restart VS Code.

```
ln -s "$(pwd)/editors/vscode" ~/.vscode/extensions/aryan-lang
# or: cp -r editors/vscode ~/.vscode/extensions/aryan-lang
```

Option 2: build a `.vsix` package and install it. The file name uses the version from `editors/vscode/package.json`, which is currently 1.2.0.

```
cd editors/vscode
npx @vscode/vsce package
code --install-extension aryan-lang-1.2.0.vsix
```

## Vim and Neovim

Copy the two files into your Vim runtime directory:

```
mkdir -p ~/.vim/syntax ~/.vim/ftdetect
cp editors/vim/syntax/aryan.vim ~/.vim/syntax/
cp editors/vim/ftdetect/aryan.vim ~/.vim/ftdetect/
```

For Neovim, use `~/.config/nvim` instead of `~/.vim`. Files that end in `.aryan` (or `.ary`) are detected automatically.

## Running Aryan from your editor

Whatever editor you use, these two commands are the useful ones:

```
aryan check file.aryan        # type-check only, fast, no C compiler needed
aryan run --safe file.aryan   # run with AddressSanitizer and UndefinedBehaviorSanitizer on
```
