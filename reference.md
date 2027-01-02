# Kyro API & Module Index

A complete index of all built-in globals, core classes, native standard modules (`std:*`), and Kyro library modules (`lib:*`).


## 1. Core Globals & Reflection

Functions available globally in every script without needing imports.

| Name | Kind | Description | Doc Link |
| :--- | :--- | :--- | :--- |
| `type_of(value)` | Function | Returns the class object of a value | [`core.md`](core.md#type_ofvalue) |
| `range(start, end, step)` | Function | Generates a sequential list of numbers | [`core.md`](core.md#rangestart-end-step-1) |
| `is_instance(item, class)` | Function | Checks if an item inherits from a target class | [`core.md`](core.md#is_instanceitem-class) |
| `dir(item)` | Function | Returns a list of attribute/method names on an item | [`core.md`](core.md#diritem) |
| `id(item)` | Function | Returns the unique memory address of an item | [`core.md`](core.md#iditem) |
| `use(module)` | Function | Imports a native `std:*` or library `lib:*` module | [`core.md`](core.md#usemodule) |

---

## 2. Built-In Type & Exception Classes

All types and exceptions inherit from the base `Object` class.

| Class Name | Type Category | Superclass | Doc Link |
| :--- | :--- | :--- | :--- |
| `Object` | Base Root Class | None | [`OOP.md`](OOP.md#1-type-hierarchy-base-object) |
| `Number` | Primitive | `Object` | [`core.md`](core.md#numbers) |
| `BigInt` | Primitive | `Object` | [`core.md`](core.md#bigints) |
| `String` | Primitive | `Object` | [`core.md`](core.md#strings) |
| `List` | Primitive Collection | `Object` | [`core.md`](core.md#lists) |
| `Dict` | Primitive Map | `Object` | [`core.md`](core.md#dictionaries) |
| `Bool` | Primitive | `Object` | [`core.md`](core.md#built-in-types-the-base-object-class) |
| `Nil` | Primitive | `Object` | [`core.md`](core.md#built-in-types-the-base-object-class) |
| `Callable` | Invokable Type | `Object` | [`core.md`](core.md#built-in-types-the-base-object-class) |
| `Class` | Class Object Type | `Object` | [`core.md`](core.md#built-in-types-the-base-object-class) |
| `Task` | Async Call | `Object` | [`core.md`](core.md#tasks) |
| `Exception` | Base Exception | `Object` | [`core.md`](core.md#exception) |
| `ValueError` | Exception | `Exception` | [`core.md`](core.md#valueerror-inherits-from-exception) |
| `TypeError` | Exception | `Exception` | [`core.md`](core.md#typeerror-inherits-from-exception) |
| `AttributeError` | Exception | `Exception` | [`core.md`](core.md#attributeerror-inherits-from-exception) |
| `IndexError` | Exception | `Exception` | [`core.md`](core.md#indexerror-inherits-from-exception) |
| `TimeoutError` | Exception | `Exception` | [`core.md`](core.md#timeouterror-inherits-from-exception) |
| `CancelledError` | Exception | `Exception` | [`core.md`](core.md#cancellederror-inherits-from-exception) |
| `IOError` | Exception | `Exception` | [`core.md`](core.md#ioerror-inherits-from-exception) |
| `NetworkError` | Exception | `Exception` | [`core.md`](core.md#networkerror-inherits-from-exception) |
| `DatabaseError` | Exception | `Exception` | [`core.md`](core.md#databaseerror-inherits-from-exception) |

---

## 3. Native Standard Library Modules (`std:*`)

Modules written natively in Rust. Import via `use("std:<module>")`.

### `std:fs` (Filesystem Operations)
* **Documentation**: [`std/fs.md`](std/fs.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `read_file(path)` | String | Reads file content as text |
| `write_file(path, content)` | Nil | Overwrites text to a file |
| `append_file(path, content)` | Nil | Appends text to a file |
| `read_bytes(path)` | List | Reads binary data as a byte list |
| `write_bytes(path, bytes_list)` | Nil | Writes a byte list to a binary file |
| `exists(path)` | Bool | Checks if file or directory exists |
| `is_file(path)` | Bool | Checks if path is a regular file |
| `is_dir(path)` | Bool | Checks if path is a directory |
| `is_absolute(path)` | Bool | Checks if path is absolute |
| `remove_file(path)` | Nil | Deletes a file |
| `copy(src, dest)` | Nil | Copies a file |
| `rename(old_path, new_path)` | Nil | Renames/moves a file or folder |
| `create_dir(path, recursive)` | Nil | Creates a directory |
| `remove_dir(path, recursive)` | Nil | Deletes a directory |
| `read_dir(path)` | List | Lists file/directory names in a folder |
| `file_size(path)` | Number | Returns file size in bytes |
| `canonicalize(path)` | String | Resolves absolute path |
| `parent_dir(path)` | String | Returns parent folder path |
| `filename(path)` | String | Extracts filename |
| `extension(path)` | String | Extracts file extension |
| `temp_dir()` | String | Returns OS temporary folder path |
| `temp_file(prefix)` | String | Creates unique temp file path |
| `modified_time(path)` | Number | Returns last modified epoch timestamp |
| `metadata(path)` | Dict | Returns full file system metadata dictionary |

### `std:io` (Console I/O & Terminal Controls)
* **Documentation**: [`std/io.md`](std/io.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `print(value)` | Nil | Prints value to stdout without newline |
| `println(value)` | Nil | Prints value to stdout with newline |
| `input(prompt)` | String | Reads line of input from stdin |
| `read_secret(prompt)` | String | Masked input reading for passwords |
| `color(text, color_name)` | String | Applies ANSI colors (`green`, `red`, `bold`, etc.) |
| `clear()` | Nil | Clears terminal screen |
| `flush()` | Nil | Flushes stdout buffer |
| `is_tty(stream)` | Bool | Checks if a stream is an interactive terminal |
| `set_cursor(x, y)` | Nil | Positions terminal cursor at col x, row y |
| `write_err(value)` | Nil | Prints value directly to stderr |

### `std:os` (Operating System & Processes)
* **Documentation**: [`std/os.md`](std/os.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `args()` | List | Returns process command-line arguments |
| `load_dotenv(path)` | Nil | Loads environment variables from `.env` |
| `get_env(key)` | String \| Nil | Gets environment variable value |
| `set_env(key, value)` | Nil | Sets process environment variable |
| `get_envs()` | List | Returns all process environment variables |
| `exit(code)` | Nil | Immediately terminates current process |
| `get_pid()` | Number | Returns current Process ID |
| `platform()` | String | Returns target OS (`windows`, `linux`, `macos`) |
| `arch()` | String | Returns host CPU architecture |
| `current_dir()` | String | Returns current working directory |
| `set_current_dir(path)` | Nil | Changes process working directory |
| `execute(command, args)` | Dict | Runs subprocess and captures stdout/stderr/exit_code |

### `std:canvas` (Windows, Drawing & Sound)
* **Documentation**: [`std/canvas.md`](std/canvas.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `open(title, width, height, scale, fps)` | `Window` | Opens a window to draw in |
| `create(width, height)` | `Image` | Creates an empty image to draw on |
| `load(path)` | `Image` | Reads a picture file |
| `sound(path)` | `Sound` | Reads a sound file |

### `std:crypto` (Cryptography)
* **Documentation**: [`std/crypto.md`](std/crypto.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `hash_password(password)` | String | Hashes a password to store it |
| `verify_password(password, hash)` | Bool | Checks a password |
| `derive_key(password, salt)` | String | Turns a password into an encryption key |
| `generate_key()` | String | Creates an encryption key |
| `encrypt(data, key, context)` | String | Encrypts data |
| `decrypt(encrypted, key, context)` | String | Decrypts text |
| `decrypt_bytes(encrypted, key, context)` | List | Decrypts data that isn't text |
| `random_token(size)` | String | Creates a random string for secrets |
| `random_bytes(count)` | List | Creates random bytes |
| `random_integer(min, max)` | Number | Picks a random whole number |
| `hash(data, algorithm, format)` | String | Calculates a SHA hash |
| `hash_file(path, algorithm, format)` | String | Calculates the hash of a file |
| `hmac(data, key, algorithm, format)` | String | Calculates a hash with a secret key |
| `equal(first, second)` | Bool | Compares two secrets safely |
| `generate_key_pair()` | Dict | Creates keys for signatures |
| `sign(data, private_key)` | String | Signs data |
| `verify(data, signature, public_key)` | Bool | Checks a signature |
| `encode(data, format)` | String | Converts data to Base64 or hex |
| `decode(text, format)` | List | Converts Base64 or hex to bytes |
| `to_text(data)` | String | Converts UTF-8 bytes to a string |

### `std:inspect` (Reflection)
* **Documentation**: [`std/inspect.md`](std/inspect.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `parameters(function)` | List | Describes the parameters of a function |
| `signature(function)` | String | Describes how to call a function |
| `call(function, arguments)` | Any | Calls a function with a list or dictionary of arguments |
| `is_async(function)` | Bool | Checks if a function is async |
| `type_name(value)` | String | Name of the type of a value |
| `fields(value)` | Dict | Fields of an instance, or variables of a class |
| `methods(value)` | Dict | Methods of a class or instance |
| `properties(value)` | List | Names of the properties |
| `has(value, name)` | Bool | Checks if a member exists |
| `get(value, name, default)` | Any | Reads a member by its name |
| `set(instance, name, value)` | Any | Changes a field by its name |
| `copy(instance)` | Any | Copies an instance without calling `__init__` |
| `superclasses(class)` | List | Direct superclasses |
| `is_subclass(class, parent)` | Bool | Checks if a class inherits from another |

### `std:json` (JSON Conversion)
* **Documentation**: [`std/json.md`](std/json.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `parse(text)` | Any | Converts JSON to a Kyro value |
| `stringify(value, indent)` | String | Converts a Kyro value to JSON |

### `std:net` (Sockets & Networking)
* **Documentation**: [`std/net.md`](std/net.md)

The first five and `http_listen()` return a `Task`; the table shows the result of awaiting it.

| Function | Result Type | Description |
| :--- | :--- | :--- |
| `connect(host, port)` | `TcpStream` | Opens a TCP connection |
| `listen(port, host)` | `TcpListener` | Waits for TCP connections |
| `udp(port, host)` | `UdpSocket` | Opens a UDP socket |
| `websocket(url, headers)` | `WebSocket` | Connects to a WebSocket server |
| `resolve(host)` | List | Looks up the IP addresses of a host |
| `http_client(redirects, cookies, verify, proxy)` | `HttpClient` | Sends HTTP requests |
| `http_listen(port, host, max_body)` | `HttpListener` | Accepts HTTP requests |
| `parse_url(url, base, params)` | Dict | Splits a URL into its parts |
| `encode(text)`, `decode(text)` | String | Escapes text for URLs, and back |
| `encode_query(params)` | String | Creates a query string |
| `decode_query(text)` | List | Splits a query string into `[name, value]` pairs |

### `std:sqlite` (Databases)
* **Documentation**: [`std/sqlite.md`](std/sqlite.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `open(path, readonly, timeout)` | `Database` | Opens an SQLite database |

### `std:task` (Async Tasks)
* **Documentation**: [`std/task.md`](std/task.md)

All of these return a `Task`; the table shows the result of awaiting it.

| Function | Result Type | Description |
| :--- | :--- | :--- |
| `sleep(ms)` | Nil | Waits while other tasks run |
| `all(tasks)` | List | Waits for all tasks |
| `race(tasks)` | Any | Waits for the first task and cancels the others |
| `timeout(task, ms)` | Any | Throws `TimeoutError` if the task takes too long |
| `read_file(path)` | String | Reads file content as text |
| `write_file(path, content)` | Nil | Overwrites text to a file |
| `execute(command, args)` | Dict | Runs subprocess and captures stdout/stderr/exit_code |

### `std:time` (Clocks & Benchmarking)
* **Documentation**: [`std/time.md`](std/time.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `clock()` | Number | Current Unix timestamp in seconds |
| `clock_ms()` | Number | Current Unix timestamp in milliseconds |
| `now()` | Dict | Calendar components dict (`year`, `month`, `day`, etc.) |
| `format(timestamp, format)` | String | Formats epoch timestamp as date-time string |
| `sleep(ms)` | Nil | Pauses thread execution for milliseconds |
| `is_leap_year(year)` | Bool | Checks if a given year is a leap year |
| `time_execution(func)` | Number | Benchmarks function execution time in ms |

### `std:util` (Conversions & Info)
* **Documentation**: [`std/util.md`](std/util.md)

| Function | Return Type | Description |
| :--- | :--- | :--- |
| `to_string(value)` | String | Converts any value to its string representation |
| `to_number(value)` | Number | Converts string, bool, BigInt, or nil to a number |
| `to_bigint(value)` | BigInt | Converts string, bool, whole number, or nil to a BigInt |
| `info()` | Dict | Returns runtime parameters (`language`, `version`) |

### `std:ffi` (C Dynamic Library Invocation)
* **Documentation**: [`std/ffi.md`](std/ffi.md)

| Class / Function | Return Type | Description |
| :--- | :--- | :--- |
| `load(path)` | `FfiLibrary` | Dynamically loads `.dll` / `.so` shared library |
| `FfiLibrary.bind(name, ret, params)` | Callable | Binds C function symbol to Kyro callable |

---

## 4. Kyro Library Modules (`lib:*`)

Modules written in Kyro. Import via `use("lib:<module>")`.

### `lib:http` (HTTP Client & Web Apps)
* **Documentation**: [`lib/http.md`](lib/http.md)

| Class / Function | Description |
| :--- | :--- |
| `request(method, url)`, `get(url)`, `head(url)`, `post(url)`, `put(url)`, `patch(url)`, `delete(url)` | Send a request and give a `Response` |
| `download(url, path)` | Saves a file |
| `Client` | Sends requests with shared settings and cookies |
| `Response` | Status, headers and content of an answer |
| `App`, `Router` | Connect functions to paths with pipelines |
| `Model`, `Field` | Describe and check data |
| `Query`, `Path`, `Header`, `Cookie`, `Form`, `Body`, `Depends` | Say where parameters come from |
| `Request`, `Reply` | What an app receives and sends |
| `html(text)`, `json(value)`, `file(path)`, `redirect(url)` | Create common replies |
| `HttpException` | Answers a request with an error |
| `ValidationError`, `RequestError` | Thrown when data or a request doesn't fit |
| `Url`, `Headers` | Work with URLs and headers |
| `HttpError` | Thrown by `raise_for_status()` and `download()` |

### `lib:json` (JSON Encoding & Decoding)
* **Documentation**: [`lib/json.md`](lib/json.md)

| Function / Class | Description |
| :--- | :--- |
| `JSONDecodeError(message)` | Exception class thrown on malformed JSON |
| `loads(json_str)` | Parses JSON string into Kyro dict/list/value |
| `dumps(value, indent)` | Serializes Kyro dict/list/value to JSON string |
| `load(filepath)` | Reads file and parses JSON content |
| `dump(value, filepath, indent)` | Serializes Kyro value and writes to JSON file |

### `lib:log` (Logging)
* **Documentation**: [`lib/log.md`](lib/log.md)

| Function / Class | Description |
| :--- | :--- |
| `debug(message, fields)` | Writes details that help to find a problem |
| `info(message, fields)` | Writes that something normal happened |
| `warn(message, fields)` | Writes that something unexpected happened |
| `error(message, fields)` | Writes that something failed |
| `configure(level, file, format, fields, console, color, max_size, keep)` | Changes how messages are written |
| `child(name, fields)` | Creates a logger for a part of a program |
| `use_logger(logger)` | Makes the functions of the module use another logger |
| `Logger(name, level, file, format, fields, console, color, max_size, keep)` | A logger with its own settings |

### `lib:math` (Trigonometry & Math Utilities)
* **Documentation**: [`lib/math.md`](lib/math.md)

| Name | Kind | Description |
| :--- | :--- | :--- |
| `PI` | Constant | π, `3.141592653589793` |
| `TWO_PI` | Constant | 2π, `6.283185307179586` |
| `sin(x)` | Function | Calculates sine in radians |
| `cos(x)` | Function | Calculates cosine in radians |
| `tan(x)` | Function | Calculates tangent in radians |
| `min(a, b)` | Function | Returns smaller of two numbers |
| `max(a, b)` | Function | Returns larger of two numbers |
| `sum(args)` | Function | Sums all numbers in a list |
| `sqrt(x)` | Function | Calculates square root |
| `pow(base, exp)` | Function | Calculates exponentiation |
| `deg_to_rad(deg)` | Function | Converts degrees to radians |
| `rad_to_deg(rad)` | Function | Converts radians to degrees |

### `lib:datetime` (Date & Time Operations)
* **Documentation**: [`lib/datetime.md`](lib/datetime.md)

| Class / Function | Description |
| :--- | :--- |
| `now()` | Returns current local `DateTime` object |
| `from_timestamp(ts)` | Constructs `DateTime` from Unix timestamp |
| `date_to_epoch(year, month, day, hour, minute, second)` | Converts a date and time to a Unix timestamp |
| `epoch_to_date(timestamp)` | Converts a Unix timestamp to a dictionary |
| `DateTime` | Class representing calendar date/time (supports `+ TimeDelta`) |
| `TimeDelta` | Class representing time duration in days, hours, minutes, seconds |

### `lib:path` (Object-Oriented Filesystem Path)
* **Documentation**: [`lib/path.md`](lib/path.md)

| Property / Method | Kind | Description |
| :--- | :--- | :--- |
| `Path(raw_path)` | Class | Object-oriented path (supports `/` operator joining) |
| `.name` | Property | Filename with extension |
| `.stem` | Property | Filename without extension |
| `.extension` | Property | File extension (e.g. `.kyro`) |
| `.parent` | Property | Parent `Path` object |
| `.size` | Property | File size in bytes |
| `.metadata` | Property | Dictionary of full file system metadata |
| `.modified_time` | Property | Time of the last change |
| `.exists()` | Method | Checks if path exists |
| `.is_file()` | Method | Checks if path is a file |
| `.is_dir()` | Method | Checks if path is a directory |
| `.is_absolute()` | Method | Checks if path is absolute |
| `.absolute()` | Method | Returns the absolute `Path` |
| `.read_text()` | Method | Reads file contents as text |
| `.write_text(content)` | Method | Overwrites file with text |
| `.append_text(content)` | Method | Appends text to file |
| `.read_bytes()` | Method | Reads file contents as a byte list |
| `.write_bytes(bytes_list)` | Method | Overwrites file with a byte list |
| `.copy_to(dest)` | Method | Copies the file |
| `.rename_to(new_path)` | Method | Renames or moves the file or directory |
| `.remove()` | Method | Deletes the file |
| `.create_dir(recursive)` | Method | Creates a directory |
| `.remove_dir(recursive)` | Method | Deletes a directory |
| `.read_dir()` | Method | Returns list of child `Path` objects |
| `.glob(pattern)` | Method | Searches directory for matching files |

### `lib:websocket` (WebSocket Client & Server)
* **Documentation**: [`lib/websocket.md`](lib/websocket.md)

| Class / Function | Description |
| :--- | :--- |
| `connect(url, headers, protocols)` | Connects to a server and gives a `WebSocket` |
| `WebSocket` | Sends and receives messages |
| `Server` | Accepts connections and passes them to your functions |
| `Room` | Sends messages to a group of connections |
