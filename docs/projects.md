---
title: projects
---

A `kyro.toml` file describes a project: its name, the version of `kyro` it needs, its main script and the libraries it may use. Create a project in the current folder with:

```bash
kyro init
```

This creates:

* `kyro.toml` with the settings, and a `main.kyro`.
* `.kyro`, with a copy of `kyro` and of all `lib:*` modules, which only this project uses.
* `.gitignore`, which leaves `.kyro` out of git.

Files that already exist are kept. Then use these commands in the folder of the project, or in any folder inside it:

```bash
kyro run      # run the main script
kyro build    # build an executable from it
```

Arguments after `kyro run` are passed on to the script.

### Example

```toml
[project]
name = "my-app"
kyro = "2.0.0"
version = "1.2.0"
description = "Sends reminders by email"
main = "src/main.kyro"

[build]
output = "dist/my-app"

[libraries]
disabled = ["std:ffi", "lib:websocket"]
```

### Settings

Only `name` is required. Paths are relative to the folder of `kyro.toml`. Unknown settings are errors, so that typing mistakes are noticed.

| Section | Setting | Meaning |
| --- | --- | --- |
| `[project]` | `name` | The name of the project |
| `[project]` | `kyro` | The version of `kyro` that the project needs. Without it, any version works |
| `[project]` | `version` | The version, such as `"1.2.0"` |
| `[project]` | `description` | What the project does, in one line |
| `[project]` | `main` | The script to run and build. The default is `"main.kyro"` |
| `[build]` | `output` | The executable to create, where `.exe` is added on Windows. The default is `name` |
| `[libraries]` | `disabled` | Modules that can't be used |
| `[libraries]` | `enabled` | The only modules that your own files can use. Without it, all are enabled |

On Windows, the name, version and description also appear in the properties of the [executable](executables.md).

### Libraries

`enabled` and `disabled` contain `std:*` and `lib:*` modules. Your own files, such as `use("./helpers")`, are always available.

* A module in `disabled` can't be used anywhere, also not by other libraries. `lib:http` needs `std:net`, for example, so it stops working when `std:net` is disabled.
* `enabled` only applies to your own files, so you don't have to list what the libraries themselves need.
* `disabled` wins when a module is in both.

The rules also apply to `kyro file.kyro`, which looks for `kyro.toml` in the folder of the script and the folders above it. Using such a module throws a `ValueError`. `kyro build` and editors report it before the script runs, and executables keep the rules of their project.

### The .kyro folder

Each project has its own `kyro`, like a virtual environment in Python, but there is nothing to activate. When you run `kyro` in a project, or run a script that is in one, the installed `kyro` starts the one in `.kyro` instead. Updating the installed `kyro` therefore doesn't change your projects. Only `kyro init`, `kyro sync`, `kyro help` and the language server of editors always use the installed one.

`lib:*` modules are only loaded from `.kyro/lib`. The folder in `KYRO_HOME` is just what `kyro init` and `kyro sync` copy them from, so scripts outside of a project can't use `lib:*` modules. `std:*` modules are part of `kyro` itself, and work everywhere.

### Set up a project again

After cloning or copying a project from someone else, run this in it:

```bash
kyro sync
```

It creates `.kyro` again from your installed `kyro`, which must be the version in `kyro.toml`. The previous `kyro` and libraries in it are replaced, so modules that you added to `.kyro/lib` or changed there are lost. Your own files and `kyro.toml` stay as they are.

### Change the version

The `kyro` setting is the version that the project needs, and other versions refuse to run it. To change it:

1. Install the version, such as with the `--version` option of the [install script](installation.md).
2. Change `kyro` in `kyro.toml`.
3. Run `kyro sync`.

### Safety

These settings help to keep a project tidy, but they don't make it safe to run code that you don't trust. Running `kyro` in a project runs the program in its `.kyro` folder, so if a project from someone else already contains one, run `kyro sync` first to replace it.
