---
title: executables
---

`kyro build` turns a script into a single executable, which runs on computers without `kyro`:

```bash
kyro build main.kyro
```

This creates `main.exe` on Windows and `main` on other systems, in the current directory. Use `-o` to choose another name:

```bash
kyro build main.kyro -o build/app
```

In a [project](projects.md), `kyro build` without a script builds the main script, and `kyro.toml` sets the name of the executable.

Arguments are passed on to the script, which reads them with [`os.args()`](std/os.md#args). A script that fails exits with code 70.

### What is included

The executable is a copy of `kyro` with the script and its modules added to it. Files imported with `use("./helpers")` and `lib:*` modules are found by themselves, also when other modules import them. Syntax errors and missing modules are reported while building.

* The name in `use` must be a plain string. For others, such as `use(name)`, `kyro build` shows a warning, and the module is loaded from the disk when the program runs.
* Other files aren't included, such as those opened with `std:fs` or native libraries loaded with `std:ffi`. Ship them together with the executable.
* The executable works on the operating system and processor it was built on. To support others, run `kyro build` there.
* The source code is stored in the executable as plain text, so don't put secrets into it.
