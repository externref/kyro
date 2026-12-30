---
title: editors
---

`kyro` includes a language server, which editors start with `kyro lsp`. [Install](installation.md) the latest version of `kyro` first, then the extension for your editor.

It provides:

* Errors and warnings while typing, such as undefined variables and missing modules
* Completion for variables, members, modules and named arguments
* Documentation and signatures on hover and inside of calls
* Go to definition, find references, rename and symbol search, also across files
* Formatting, with the same result as `kyro fmt`

`kyro` has no type annotations, so the server guesses types from values such as `var x = [1, 2];` or `var user = User();`. Where it can't, for example for most parameters, there are no suggestions after a `.`

## VS Code

Build the extension in the folder of the repository and install it:

```bash
cd editors/vscode
npm install
npx @vscode/vsce package
code --install-extension kyro-0.4.0.vsix
```

The command palette has these commands:

* **Kyro: Format File** formats the current file.
* **Kyro: Initialize Project** creates a [`kyro.toml`](projects.md), a `main.kyro` and a copy of `kyro` and its libraries in the open folder, like `kyro init`. A file that already exists is kept.
* **Kyro: Restart Language Server** starts the server again.

If `kyro` isn't in its usual place, set `kyro.server.path`. After updating `kyro`, restart the language server.

## Zed

Zed builds the extension by itself, which needs [Rust installed with rustup](https://rust-lang.org/tools/install/). Run **zed: install dev extension** from the command palette and choose the `editors/zed` folder.

The server is found through `PATH`. To use another one, add this to the settings:

```json
{
  "lsp": {
    "kyro": {
      "binary": { "path": "/path/to/kyro", "arguments": ["lsp"] }
    }
  }
}
```

## Formatting

Without a `.kyrofmt.json` file, the indentation set in the editor is used. To format on save, set `"editor.formatOnSave": true` in VS Code or `"format_on_save": "on"` in Zed.
