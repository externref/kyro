# AGENTS.md

Kyro is a dynamically typed, Lox-inspired scripting language: a bytecode compiler and stack-based VM written in Rust (edition 2024), with a small library written in Kyro itself.

## Commands

```sh
cargo build                          # debug binary at target/debug/kyro
cargo run -- path/to/script.kyro     # run a script
cargo run                            # REPL
cargo run -- fmt file.kyro           # format a Kyro file in place
cargo run -- run                     # run the project of kyro.toml
cargo run -- build file.kyro         # build an executable from a script
cargo run -- lsp                     # language server on stdin and stdout, for editors
cargo test                           # integration tests in tests/cli.rs and tests/lsp.rs
cargo fmt --check                    # must stay clean
cargo clippy                         # has existing warnings; don't add new ones
uv run mkdocs serve                  # preview the docs site
```

`tests/` is gitignored, so it only exists on machines that already have it. `tests/cli.rs` runs the built binary against small Kyro scripts and checks the output. `tests/scripts/` has larger scripts with their expected output in `.out` files, run as `script.kyro`. Only change an `.out` file when a behaviour change is intended. Add a case for any behaviour you change, including the error path. For quick experiments, `test.kyro` and `test.ky` in the repo root are gitignored. A script that fails exits with code 70.

**Testing changes to `lib/`:** `use("lib:name")` only loads from the `.kyro/lib` of a project, and `kyro` in a project starts the copy in its `.kyro`. The tests set this up by themselves. To try something by hand, create a project outside of the repository with your build, and run `kyro sync` with your build in the same way after each change to `lib/` or `src/`:

```sh
KYRO_HOME=/path/to/kyro /path/to/kyro/target/debug/kyro init      # bash
$env:KYRO_HOME = "C:\path\to\kyro"; C:\path\to\kyro\target\debug\kyro init      # PowerShell
```

## Architecture

Source goes through `Scanner` → `Parser` → `Compiler` → `Interpreter::run_script`, wired together in `src/kyro.rs`.

| Path | Role |
| --- | --- |
| `src/main.rs`, `src/help.rs` | CLI dispatch; `help`, `init`, `fmt`, version |
| `src/kyro.rs` | Runs the pipeline and the REPL |
| `src/bundle.rs` | `kyro build`: finds the modules of a script and appends them to a copy of the `kyro` binary, which runs them when it starts |
| `src/project.rs` | Reads `kyro.toml`, and decides which modules a project may use |
| `src/launch.rs` | Runs the `kyro` of a project in place of this one |
| `src/version_info.rs` | Writes the name and version of a project into executables, on Windows |
| `src/diagnostics.rs` | Prints errors, source snippets and stack traces |
| `src/parser/` | Tokens, scanner, recursive-descent parser, `Expr`/`Stmt` AST |
| `src/interpreter/chunk.rs` | Bytecode: the `Op` enum, with stack effects, and `Proto` (a compiled function) |
| `src/interpreter/compiler.rs` | AST to bytecode; resolves variables and reports static errors |
| `src/interpreter/interpreter.rs` | The VM: dispatch loop, calls, operators, attribute access, dunder dispatch |
| `src/interpreter/function.rs` | `KyroFunction` (closures) and upvalues |
| `src/interpreter/task.rs` | Tasks of `async fn` calls and the event loop |
| `src/interpreter/gc.rs` | Collects values that refer to each other in a circle |
| `src/interpreter/value.rs` | The `Value` enum |
| `src/primitives/` | Methods on lists, dicts, strings and numbers |
| `src/stdlib/` | Native `std:*` modules; `mod.rs` has `use()` and global builtins |
| `src/stdlib/native.rs` | `Object` builder and `Arguments` reader for writing native modules with little code |
| `src/stdlib/canvas/` | `std:canvas`: `surface.rs` draws in memory, `window.rs` shows it and reads input, `sound.rs` plays files. Behind the cargo feature `canvas`, which is on by default |
| `src/stdlib/net/` | `std:net`: sockets, WebSocket, URLs, and the HTTP client and server that `lib/http/` and `lib/websocket/` wrap |
| `src/lsp/mod.rs` | `kyro lsp`: the language server's messages, and formatting |
| `src/lsp/analysis.rs` | What each name in a file refers to, and where it is visible |
| `src/lsp/workspace.rs` | Loaded files, and guesses the type of expressions |
| `src/lsp/features.rs` | Completion, hover, diagnostics, rename and other requests |
| `src/lsp/builtins.rs` | Built-in names, read from the native modules and the text in `docs/` |
| `src/bootstrap.kyro` | `Object`, `Exception` and other core classes, run at startup |
| `src/formatter.kyro` | The `kyro fmt` implementation, written in Kyro |
| `tests/cli.rs`, `tests/lsp.rs` | Integration tests |
| `lib/` | `lib:*` modules written in Kyro |
| `lib/http/` | `main.kyro` exports the names of `lib:http`; `app.kyro` runs requests, `params.kyro` finds the arguments of handlers, `models.kyro` checks values |
| `lib/websocket/` | `socket.kyro` is also used by `lib/http/app.kyro`, so it must not import `lib:http` |
| `docs/`, `mkdocs.yml` | Documentation site |
| `editors/vscode/` | VS Code extension, with a TextMate grammar. `extension.js` starts `kyro lsp` |
| `editors/zed/`, `editors/tree-sitter-kyro/` | Zed extension, and the tree-sitter grammar it uses. `src/lib.rs` starts `kyro lsp` |

`bootstrap.kyro`, `formatter.kyro`, `src/.version` and most of `docs/` are embedded with `include_str!`, so rebuild after editing them. 

**Documentation:** each function, class, method and property has one text, which the website and the language server both show.

- `std:*`, globals and primitive methods: write it in `docs/`. The server reads the section or table row that names the function.
- `lib:*` and `bootstrap.kyro`: write a docstring in the code, and repeat the same text and signature in `docs/`, where links may be added. Everything in `lib/` needs a docstring. Names that start with `_` are private and stay out of `docs/`.
- List each function in `docs/reference.md` too.
- Lines such as ``* `name` *(Type, optional)*: text`` under `* **Parameters:**` appear next to the arguments in editors.

The tests in `src/lsp/builtins.rs` (`cargo test docs_match`, `cargo test is_documented`) list everything that is missing or differs.

## Things to know before editing

- **Variables:** locals live in numbered slots on the VM stack, and top-level variables are globals looked up by name in an `Environment`. Slots are never reused within a function, because `CloseUpvalues(slot)` detaches closures from everything at or above a slot. A scope that ends must also free its values with `clear_locals`, on every path; the test in `src/kyro.rs` checks this.
- **Undefined locals:** `Value::Undefined` marks a local that has no value yet. Reading one falls back to a global of the same name. It must never reach a script or native function.
- **Leaving a scope early:** `break` and `continue` must emit `PopHandler` for each `try` they leave, and loops must close captured variables on every path. See `loop_body`.
- **Two ways to call:** `begin_call` pushes a frame, and the result arrives on the stack later. `call_function` runs nested and returns the result, but uses native stack and is limited by `MAX_NATIVE_DEPTH`. Prefer `begin_call` inside the VM; native functions get `call_function` through `KyroCallable::call`.
- **Tasks:** each async call runs on its own stack, which `Interpreter::switch` swaps in. `await` is only allowed in the async function itself, so a suspended task has one frame and no native calls. At the top level of a script, `await` runs the event loop in `block_on` instead.
- **Waiting:** a native function that waits blocks all tasks. Use `spawn_outside` to do the work in the tokio runtime and return a task; its future can't hold a `Value`, because they aren't `Send`.
- **Open connections:** objects in `std:net` keep their socket in a `Handle`. Start work on it with `Handle::spawn`, so that closing the object also ends the tasks that wait for it.
- **Error positions:** each instruction has a token to blame. Use `emit_at` for instructions that can fail; `emit` reuses the previous position. Tokens carry their source file, line and column, so to blame something that has no token, use `token.replaced(...)` on a nearby one.
- **Bootstrap:** any error in `bootstrap.kyro` panics at startup.
- **`RefCell` borrows:** instances, lists and dicts are `Rc<RefCell<_>>`. Drop any borrow before calling back into Kyro code; clone what you need first, as `find_operator` does.
- **Garbage collection:** `Rc` frees most values, and `gc.rs` finds the circles it can't. Create lists, dicts, instances and upvalues with `Value::list`, `Value::dict`, `KyroInstance::create` and `Upvalue::create`, which track them. A `KyroCallable` that holds values needs a `trace` that visits each `Rc` exactly once: missing one can only leak, but visiting one too often empties values that are in use.
- **Language server:** `Resolver` in `src/lsp/analysis.rs` follows the scope rules of `compiler.rs`, so change both. Nothing may print to stdout while it runs, as that is where its messages go.
- **Syntax errors:** the server relies on `Parser::synchronize` to keep the code around a half-typed statement. It must not skip the `}` that ends the surrounding block or class.
- **Executables:** `find_imports` in `src/bundle.rs` recognises `use("...")` by its instructions, so update it when calls compile differently. `use` looks in `interpreter.bundle` before the disk.
- **Library folder:** find it with `library_folder(importer)`. Only `kyro init` and `kyro sync` may read `KYRO_HOME`, to copy from it.
- **Entering a project:** `Project::enter` replaces this process with the `kyro` of the project, so call it before anything with an effect. The language server must not call it, because opening a folder in an editor shouldn't run a program from that folder.
- **Projects:** `use()`, `kyro build` and the language server all ask `Libraries::problem` whether a module is allowed. A new setting in `kyro.toml` goes in `Project::parse` and `docs/projects.md`. Change the version resource of an executable before adding the bundle, because Windows drops data after the end of the program.
- **Displaying values:** use `interpreter.stringify(&value)`, which honours `__str__`. `Value::to_string()` does not.

## Releases

`install.sh` and `install.ps1` build Kyro from source: your working copy when run from the repository, or else the `main` branch, which they download. They only use a GitHub release with `--version` or `-Version`, such as `latest`, or with an archive, as the release workflow does.

`uninstall.sh` and `uninstall.ps1` undo what the install scripts do, so change them together. They remove only the files, profile lines and variables that the install scripts create.

To publish a release, set the version in `src/.version`, commit it, and push a tag with the same version, such as `v2.0.0`. `.github/workflows/release.yml` then builds each system with `scripts/package.sh`, tests the install scripts, and publishes the archives with their checksums. Start the workflow by hand to build without publishing.

## Editor grammars

After changing `editors/tree-sitter-kyro/grammar.js`, run this in its folder and commit the generated files:

```sh
npx tree-sitter-cli generate --abi 14
npx tree-sitter-cli build --wasm -o ../zed/grammars/kyro.wasm .
npx tree-sitter-cli parse -q ../../lib/*.kyro ../../lib/*/*.kyro ../../src/*.kyro    # prints only files that fail
```

Zed reads colours from `editors/zed/languages/kyro/highlights.scm`, where later matches win. When it builds the extension, it downloads the grammar from the GitHub branch in `extension.toml`, so grammar changes must be pushed first.

## Conventions

- Raise errors with `interpreter.raise_error("TypeError", "message", token)` so scripts can catch a real exception instance. Use `interpreter.current_token()` when no better token is available. Don't panic on bad user input.
- Native functions are structs implementing `KyroCallable`. Implement `parameter_names()` whenever there are arguments.
- All numbers are `f64`; dict keys are strings.

## Common changes

**New syntax**
1. Add the token in `tokens.rs` and `scanner.rs`.
2. Add the AST node in `expr.rs` or `stmt.rs`, and parse it in `parser.rs`.
3. Compile it in `compiler.rs`. If existing instructions aren't enough, add an `Op` in `chunk.rs` and run it in `Interpreter::execute`.
4. Update `formatter.kyro` if the formatter mishandles it.
5. Handle new AST nodes in `src/lsp/analysis.rs` and `workspace.rs`.
6. Update `docs/GRAMMAR.md`, `docs/syntax.md`, `docs/kyro_lexer.py` and the grammars in `editors/`.

**New primitive method:** add a `KyroCallable` struct in the relevant `src/primitives/*.rs` file and register it in that file's `get_*_method` match.

**New `std:` module:** create `src/stdlib/<name>.rs` with `get_module()`, then declare it and add it to `NATIVE_MODULES` in `src/stdlib/mod.rs`. Document it in `docs/std/`, and add the page to the `mkdocs.yml` nav and to `MODULE_DOCS` in `src/lsp/builtins.rs`. `src/stdlib/json.rs` is a small example to copy, using the helpers in `native.rs`.

**New async function in `std:task`:** add a `KyroCallable` in `src/stdlib/task.rs` that returns `Value::Task(...)` from `spawn_outside`, as `ReadFile` does.

**New dunder operator:** add it to `BinaryOp` and `operator_method`. Dispatch is on the left operand only.

## Kyro syntax quick reference

```kyro
var math = use("lib:math");

class Vec < Object {
    fn __init__(self, x = 0) { self.x = x; }
    fn __add__(self, other) { return Vec(self.x + other.x); }
    fn __str__(self) { return "Vec(${self.x})"; }
    property doubled(self) { return self.x * 2; }
}

fn double(x) { return x * 2; }

echo Vec(1) + Vec(2);
echo 4 |> double;                              // pass a callable, not double()
echo [x * 2 for var x in [1, 2, 3] if (x > 1)];

try { throw ValueError("bad"); } catch (e) { echo e; }
```

Semicolons are required, methods declare `self` explicitly, and there are no type annotations.
