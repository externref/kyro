Run this command in a terminal. It downloads Kyro for your computer, so nothing else is needed.

Kyro is built from source on your computer, which can take a few minutes. Install these first:

* [Rust](https://rust-lang.org/tools/install/). On Windows, its installer also offers the Visual Studio C++ Build Tools, which are needed too.
* On Linux, a C compiler and the headers for windows and sounds, such as `sudo apt install build-essential pkg-config libasound2-dev libwayland-dev libxkbcommon-dev`.
* On macOS, the command line tools, with `xcode-select --install`.

Then run this command:

/// tab | linux/macos

```bash
curl -fsSL https://raw.githubusercontent.com/externref/kyro/main/install.sh | sh
```
///

/// tab | windows

```powershell
irm https://raw.githubusercontent.com/externref/kyro/main/install.ps1 | iex
```
///

Then restart your terminal. To update Kyro, run the command again.

!!! note "What does this do?"

    * It downloads the latest source code from the `main` branch and builds it with `cargo`.
    * It puts the `kyro` binary and the `lib/` directory into the `.kyro` folder in your home folder.
    * It sets the `KYRO_HOME` environment variable and adds the folder to `PATH`.

### Install from a Clone

In a clone of the repository, the scripts build the code in that folder instead of downloading it. This is useful for working on Kyro itself:

/// tab | linux/macos

```bash
git clone https://github.com/externref/kyro
cd kyro
sh install.sh
```
///

/// tab | windows

```powershell
git clone https://github.com/externref/kyro
cd kyro
powershell -ExecutionPolicy Bypass -File install.ps1
```
///

### Uninstall

Close the editors and programs that use Kyro, then run this command:

/// tab | linux/macos

```bash
curl -fsSL https://raw.githubusercontent.com/externref/kyro/main/uninstall.sh | sh
```
///

/// tab | windows

```powershell
irm https://raw.githubusercontent.com/externref/kyro/main/uninstall.ps1 | iex
```
///

It removes the `kyro` binary and the whole `lib/` directory from the `.kyro` folder, including modules you added there, and the environment variables. Other files in the folder are kept. In a clone, run `sh uninstall.sh` or `powershell -ExecutionPolicy Bypass -File uninstall.ps1` instead.

If you installed Kyro in another folder, add `--directory <path>`, or `-Directory <path>` on Windows, to the command for a clone. Extensions for editors are removed in the editor.

### Test the Installation

Create a test file with any name, for this example we'll use `main.kyro`:

```kyro
var io = use("std:io");

fn main() {
    io.println("hello, world!");
}

main();
```

Run this command:

```bash
kyro main.kyro
```

Expected Output:
```text
externref@MSI:~/projects/kyro$ kyro main.kyro
hello, world!
externref@MSI:~/projects/kyro$ 
```
