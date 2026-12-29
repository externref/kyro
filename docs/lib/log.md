---
title: log
---

This module writes log messages with a level, a time and named values, to the console and to files.

**Include using**

```kyro
var log = use("lib:log");
```

```kyro
log.info("Server started", {"port": 8000});
log.warn("Disk almost full", {"free": "2 GB"});
```

```text
2026-12-30 09:15:02 INFO  Server started port=8000
2026-12-30 09:15:02 WARN  Disk almost full free="2 GB"
```

Put values in the fields rather than in the message. The message stays the same each time, which makes it easy to search for.

* The levels are `debug`, `info`, `warn` and `error`. `debug` messages are hidden by default.
* Times are in UTC.
* The console output goes to the error stream, so `kyro script.kyro > result.txt` doesn't mix it with the output of the script.
* The lines of a message after the first are indented, so text from users can't look like another log message.

!!! warning "Secrets"
    Don't log passwords, tokens or keys, as log files are often shared and kept for a long time.

---

## Functions

### debug

```kyro
debug(message, fields = {})
```

Writes details that help to find a problem. They are hidden unless the level is `"debug"`.

### info

```kyro
info(message, fields = {})
```

Writes that something normal happened.

### warn

```kyro
warn(message, fields = {})
```

Writes that something unexpected happened, but the program can go on.

### error

```kyro
error(message, fields = {})
```

Writes that something failed. The message can be an exception.

```kyro
try {
    "abc".to_number();
} catch (e) {
    log.error("Failed to read the price", {"error": e});
}
```

### configure

```kyro
configure(level = "info", file = nil, format = "text", fields = {}, console = true, color = nil, max_size = nil, keep = 3)
```

Changes how the functions of this module write messages, and the loggers from `child()`. Call it once, when the program starts.

* **Parameters:**
    * `level` *(String, optional)*: The lowest level to write: `"debug"`, `"info"`, `"warn"`, `"error"`, or `"off"` for nothing.
    * `file` *(String, optional)*: A file to add the messages to.
    * `format` *(String, optional)*: `"text"`, or `"json"` for one JSON object per line.
    * `fields` *(Dict, optional)*: Values to add to every message.
    * `console` *(Bool, optional)*: Whether to write to the console.
    * `color` *(Bool, optional)*: Whether to use colors in the console.
    * `max_size` *(Number, optional)*: The largest size of the file in bytes.
    * `keep` *(Number, optional)*: How many renamed files to keep.

```kyro
log.configure(level = "debug", file = "app.log", max_size = 1000000);
```

With `max_size`, a full `app.log` is renamed to `app.log.1`, the previous `app.log.1` to `app.log.2`, and so on. The oldest one is removed.

### child

```kyro
child(name = nil, fields = {})
```

Creates a logger for a part of a program. It uses the settings from `configure()`, also when they change later.

* **Parameters:**
    * `name` *(String, optional)*: The name of the logger.
    * `fields` *(Dict, optional)*: Values to add to every message.
* **Returns:** *(Logger)* The new logger.

```kyro
var db = log.child("db", {"host": "localhost"});
db.info("Connected"); // 2026-12-30 09:15:02 INFO  [db] Connected host=localhost
```

### use_logger

```kyro
use_logger(logger)
```

Makes the functions of this module use another logger, such as one of your own class. Call it before `child()` and `configure()`.

* **Parameters:**
    * `logger` *(Logger)*: The logger to use.

See [Your Own Logger](#your-own-logger) for an example.

---

## Logger (Class)

```kyro
Logger(name = nil, level = "info", file = nil, format = "text", fields = {}, console = true, color = nil, max_size = nil, keep = 3)
```

Writes messages that are at least as important as its level. The console output goes to the error stream, so it doesn't mix with the output of the script.

* **Parameters:**
    * `name` *(String, optional)*: A name to show with each message.
    * `level` *(String, optional)*: The lowest level to write: `"debug"`, `"info"`, `"warn"`, `"error"`, or `"off"` for nothing.
    * `file` *(String, optional)*: A file to add the messages to.
    * `format` *(String, optional)*: `"text"`, or `"json"` for one JSON object per line.
    * `fields` *(Dict, optional)*: Values to add to every message.
    * `console` *(Bool, optional)*: Whether to write to the console.
    * `color` *(Bool, optional)*: Whether to use colors in the console. By default, they are used in a terminal unless the environment variable `NO_COLOR` is set.
    * `max_size` *(Number, optional)*: The largest size of the file in bytes. A file that would get larger is renamed to end with `.1`, and a new one is started.
    * `keep` *(Number, optional)*: How many renamed files to keep.

Most programs only need the functions above. Create a `Logger` to write some messages to a separate file.

| Member | Description |
| :--- | :--- |
| `level` | The lowest level that is written. A logger from `child()` uses the level of its parent until it gets its own. |
| `set_level(level)` | Changes the lowest level to write: `"debug"`, `"info"`, `"warn"`, `"error"`, or `"off"` for nothing. |
| `is_enabled(level)` | Checks if messages of a level are written. Use it to skip slow work that is only needed for a message. |
| `debug(message, fields = {})` | Writes details that help to find a problem. |
| `info(message, fields = {})` | Writes that something normal happened. |
| `warn(message, fields = {})` | Writes that something unexpected happened, but the program can go on. |
| `error(message, fields = {})` | Writes that something failed. The message can be an exception. |

#### child

```kyro
child(name = nil, fields = {})
```

Creates a logger that writes to the same places, for a part of a program. It has the same class and copies of the fields of this logger, but `__init__` isn't called.

* **Parameters:**
    * `name` *(String, optional)*: The name of the logger, or `nil` for the same name.
    * `fields` *(Dict, optional)*: Values to add to every message, along with those of this logger.
* **Returns:** *(Logger)* The new logger.

#### write

```kyro
write(record)
```

Writes a message to the console and the file. Override it to send messages somewhere else. It is only called for messages that the level allows, and messages of loggers from `child()` arrive at the logger they came from.

* **Parameters:**
    * `record` *(Dict)*: The message, with `time` as a timestamp, `level`, `logger` with the name or `nil`, `message` and `fields`.

#### format_line

```kyro
format_line(record, color = false)
```

Creates the text of a message. Override it to change how messages look.

* **Parameters:**
    * `record` *(Dict)*: The message, as in `write()`.
    * `color` *(Bool, optional)*: Whether to use colors. This is `false` for files.
* **Returns:** *(String)* The text, without a new line at the end.

---

## Your Own Logger

Inherit from `Logger` to add methods, or to change how and where messages are written:

```kyro
class AppLogger < log.Logger {
    fn __init__(self, name = nil) {
        super.__init__(name, level = "debug");
        self.errors = [];
    }

    fn success(self, message, fields = {}) {
        self.info("OK: ${message}", fields);
    }

    fn format_line(self, record, color = false) {
        return record["level"] + ": " + record["message"];
    }

    fn write(self, record) {
        if (record["level"] == "error") {
            self.errors.push(record["message"]);
        }
        super.write(record);
    }
}

var logger = AppLogger("shop");
log.use_logger(logger);

logger.child("orders").success("Order saved"); // info: OK: Order saved
log.error("Payment failed");                   // error: Payment failed
echo logger.errors;                            // [Payment failed]
```

Don't log messages with the same logger inside `write()`, as that calls `write()` again.

---

## JSON

With `format = "json"`, each message is one line of JSON, which other programs can read:

```text
{"time":"2026-12-30T09:15:02.481Z","level":"info","message":"Server started","port":8000}
```

Fields called `time`, `level`, `logger` or `message` get a `_` at the end.

---

## Requests of a Web App

This logs each request of a [`lib:http`](./http.md) app:

```kyro
var http = use("lib:http");
var log = use("lib:log");
var time = use("std:time");

var app = http.App("Shop");

async fn log_requests(request, next) {
    var start = time.clock_ms();
    var reply = await next(request);
    log.info("Request", {
        "method": request.method,
        "path": request.path,
        "status": reply.status,
        "ms": (time.clock_ms() - start).round()
    });
    return reply;
} |> app.middleware;
```
