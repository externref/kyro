Run this command in a terminal. It downloads Kyro for your computer, so nothing else is needed.

/// tab | linux/macos

```bash
curl -fsSL https://github.com/externref/kyro/releases/latest/download/install.sh | sh
```
///

/// tab | windows

```powershell
irm https://github.com/externref/kyro/releases/latest/download/install.ps1 | iex
```
///

Then restart your terminal. To update Kyro, run the command again.

!!! note "What does this do?"

    * It downloads the latest [release](https://github.com/externref/kyro/releases) and compares its checksum.
    * It puts the `kyro` binary and the `lib/` directory into the `.kyro` folder in your home folder.
    * It sets the `KYRO_HOME` environment variable and adds the folder to `PATH`.

### Supported Systems

| System | Processors |
| :--- | :--- |
| Windows | x64 |
| Linux with glibc 2.35 or newer, such as Ubuntu 22.04 | x64, ARM64 |
| macOS | Intel, Apple silicon |

Linux also needs the ALSA library for sounds, which most desktops have. Otherwise, install it, such as with `sudo apt install libasound2`.

### Install a Specific Version

Set `KYRO_VERSION` before running the command above:

/// tab | linux/macos

```bash
export KYRO_VERSION=2.0.0
```
///

/// tab | windows

```powershell
$env:KYRO_VERSION = "2.0.0"
```
///

### Build from Source

This is for other systems, or for working on Kyro itself. It needs [Rust](https://rust-lang.org/tools/install/), and on Linux the ALSA headers, such as `sudo apt install libasound2-dev`.

/// tab | linux/macos

```bash
git clone https://github.com/externref/kyro
cd kyro
sh install.sh --source
```
///

/// tab | windows

```powershell
git clone https://github.com/externref/kyro
cd kyro
powershell -ExecutionPolicy Bypass -File install.ps1 -Source
```
///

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
