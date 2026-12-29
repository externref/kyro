# kyro standard library (stdlib)

this directory contains the native system modules for the kyro language. 

unlike standard interpreters that clutter the global environment by default, kyro isolates all standard library functions inside dedicated namespaces. you must explicitly import a module using the `use()` function to access its capabilities.

---

## how it works

when you call `use("std:name")` in a script, the interpreter intercepts the import in `mod.rs`. instead of reading a file from disk, it invokes a rust function inside the corresponding module file (e.g., `io::get_module()`) which returns a class instance. the public functions of that module are bound as fields on this instance, allowing you to invoke them using standard dot-notation.

---

## available modules

this is an overview of the common functions. see `docs/std/` for the full reference.

### std:io
handles terminal input and output operations.
* `print(format)`: prints a formatted string without a trailing newline.
* `println(format)`: prints a formatted string with a trailing newline.
* `input(prompt)`: displays a prompt, flushes stdout, and reads a line of input.

```javascript
var io = use("std:io");
var name = io.input("enter name: ");
io.println("hello ${name}!");
```

### std:task
functions to run and wait for async tasks. each returns a task to `await`. work that waits runs in a tokio runtime, started by `Interpreter::spawn_outside`.

```javascript
var task = use("std:task");
await task.sleep(100);
```

### std:json
* `parse(text)`: converts JSON to a kyro value.
* `stringify(value, indent)`: converts a kyro value to JSON.

### std:crypto
hashes, passwords, encryption and signatures, with `ring`, `argon2` and `chacha20poly1305`.
* `hash_password(password)`, `verify_password(password, hash)`: store and check passwords.
* `encrypt(data, key, context)`, `decrypt(encrypted, key, context)`: keep data secret.
* `random_token(size)`: creates a secure random string.

### std:net
sockets, DNS and URLs, and the native part of `lib:http`. functions that wait return a task to `await`.
* `connect(host, port)`, `listen(port, host)`, `udp(port, host)`, `websocket(url, headers)`: open connections.
* `resolve(host)`: looks up IP addresses.

### std:canvas
* `open(title, width, height, scale, fps)`, `create(width, height)`, `load(path)` and `sound(path)`: windows, images and sounds for small games. it is behind the cargo feature `canvas`, which is on by default.

### std:sqlite
* `open(path, readonly, timeout)`: opens an SQLite database, which has `run()`, `all()`, `get()`, `value()`, `script()`, `transaction()` and `close()`. SQLite is compiled into the binary.

### std:time
handles clock cycles and calendar dates.
* `clock()`: returns a fractional number representing seconds since the unix epoch.
* `now()`: returns a dictionary containing `"year"`, `"month"`, `"day"`, `"hour"`, `"minute"`, and `"second"` fields (utc).
* `format(timestamp, format_str)`: formats a numeric timestamp into a string using specifiers like `%Y-%m-%d %H:%M:%S`.

```javascript
var io = use("std:io");
var time = use("std:time");

var date = time.now();
var year = date["year"];
io.println("current year: ${year}");

var formatted = time.format(time.clock(), "%Y-%m-%d");
io.println("today: ${formatted}");
```

### std:fs
handles local file storage operations.
* `exists(path)`: returns a boolean representing whether a file exists.
* `read_file(path)`: reads a text file and returns its contents.
* `write_file(path, content)`: writes a string to a file, overwriting existing contents.
* `remove_file(path)`: deletes a file from the disk.

```javascript
var io = use("std:io");
var fs = use("std:fs");

if (fs.exists("log.txt")) {
  var data = fs.read_file("log.txt");
  io.println(data);
}
```

### std:util
contains casting and inspection helpers.
* `to_string(value)`: converts any value type to a string.
* `to_number(value)`: parses strings, booleans, or nil values into numbers.
* `info()`: returns a dictionary containing the `"language"` name and `"version"`.

```javascript
var io = use("std:io");
var util = use("std:util");

var parsed = util.to_number("123.45");
io.println("type of conversion: ${parsed}");
```

### std:ffi
calls functions from native shared libraries.
* `load(path)`: loads a shared library. call `bind(name, return_type, param_types)` on the result to get a callable function.

### std:os
contains operating-system and runtime execution context utilities.
* `args()`: returns a list of string arguments used to run the current process.

```javascript
var io = use("std:io");
var os = use("std:os");

var params = os.args();
io.println("total arguments: ${params.len()}");
```

---

## how to add a new system module

to add a new built-in module (e.g., `"std:sys"`):

1. **create the file**: add `src/stdlib/sys.rs`.
2. **define the module structure**: implement your functions as structs conforming to `KyroCallable` (from `crate::interpreter::callable`), and expose a public `get_module()` function returning a `Value`:
   ```rust
   pub fn get_module() -> Value {
       let class = Rc::new(KyroClass {
           name: "sys".to_string(),
           superclasses: Vec::new(),
           methods: HashMap::new(),
           class_variables: RefCell::new(Map::new()),
           doc: Some("System module.".to_string()),
       });
       let mut fields = Map::new();
       fields.insert("__name__".to_string(), Value::String("std:sys".to_string()));
       fields.insert("my_fn".to_string(), Value::Callable(Rc::new(MyFn)));

       let instance = KyroInstance { class, fields };
       Value::Instance(Rc::new(RefCell::new(instance)))
   }
   ```
3. **register in mod.rs**: open `src/stdlib/mod.rs` and:
   * declare the submodule: `pub mod sys;`
   * add a branch to the `if` chain in `Use::call`:
     ```rust
     } else if filename == "sys" || filename == "std:sys" {
         sys::get_module()
     ```
4. **document it**: add `docs/std/sys.md` and list it in the `mkdocs.yml` nav.
