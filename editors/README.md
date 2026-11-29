# Aryan editor support

Syntax highlighting and editing support for [Aryan](https://github.com/AryanM24/aryan) (`.ary` files).

## VS Code

Folder: `editors/vscode`

Option 1: copy or symlink the folder into your extensions directory, then restart VS Code.

```
ln -s "$(pwd)/editors/vscode" ~/.vscode/extensions/aryan-lang
# or: cp -r editors/vscode ~/.vscode/extensions/aryan-lang
```

Option 2: build and install a `.vsix` package.

```
cd editors/vscode
npx @vscode/vsce package
code --install-extension aryan-lang-1.0.0.vsix
```

## Vim / Neovim

Copy the files into your Vim runtime directory:

```
mkdir -p ~/.vim/syntax ~/.vim/ftdetect
cp editors/vim/syntax/aryan.vim ~/.vim/syntax/
cp editors/vim/ftdetect/aryan.vim ~/.vim/ftdetect/
```

For Neovim, use `~/.config/nvim` instead of `~/.vim`.

Files ending in `.ary` are detected automatically.
