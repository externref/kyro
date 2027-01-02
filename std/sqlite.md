---
title: sqlite
---

This module stores data in SQLite databases, which are single files that need no server. SQLite itself is part of Kyro, so there is nothing to install.

**Include using**

```kyro
var sqlite = use("std:sqlite");
```

```kyro
var db = sqlite.open(":memory:");

db.script("
    CREATE TABLE users (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        email TEXT NOT NULL UNIQUE
    );
");

var added = db.run("INSERT INTO users (name, email) VALUES (?, ?)", ["Ada", "ada@example.com"]);
echo added["last_id"]; // 1

var user = db.get("SELECT * FROM users WHERE id = ?", [1]);
echo user["name"]; // Ada

for (var user in db.all("SELECT * FROM users ORDER BY name")) {
    echo user["email"]; // ada@example.com
}
```

!!! warning "Never put values into the SQL"
    Write `?` in the SQL and give the values as a list. With `"... WHERE name = '${name}'"`, anyone who picks the name can change what the statement does, and read or delete your data.

---

## Functions

### open

```kyro
open(path, readonly = false, timeout = 5000)
```

Opens a database file, and creates it if it doesn't exist. Throws `DatabaseError` if that fails. The result is a [`Database`](#database).

* **Parameters:**
    * `path` *(String)*: The path of the file, or `":memory:"` for a database that only exists until it is closed.
    * `readonly` *(Bool, optional)*: Whether to prevent changes. The file must exist.
    * `timeout` *(Number, optional)*: How many milliseconds to wait while another program is writing to the database.

---

## Database

A connection to a database. These functions aren't async, so other tasks wait until they are done.

| Member | Description |
| :--- | :--- |
| `run(sql, params = [])` | Runs a statement that changes something. Gives a dictionary with `changes`, the number of rows it changed, and `last_id`, the ID of the last row that was added |
| `all(sql, params = [])` | Gives all rows of a query as a list of dictionaries |
| `get(sql, params = [])` | Gives the first row of a query as a dictionary, or `nil` if there is none |
| `value(sql, params = [])` | Gives the first column of the first row, or `nil` if there is none |
| `script(sql)` | Runs any number of statements separated by `;`, such as to create tables |
| `transaction(function)` | Calls a function and keeps all of its changes, or none if it throws an error. Gives the result of the function |
| `close()` | Closes the database. This also happens when nothing uses it any more |
| `path` | The path that was given to `open()` |

Problems with the SQL or the data throw `DatabaseError`.

### Parameters

Give a list of values for `?`, or a dictionary for names that start with `:`.

```kyro
db.run("INSERT INTO users (name, email) VALUES (:name, :email)", {
    "name": "Grace",
    "email": "grace@example.com"
});
echo db.value("SELECT count(*) FROM users"); // 2
```

Only values can be parameters, and not the names of tables or columns.

### Transactions

Use a transaction for changes that belong together. It is also much faster than adding many rows one by one.

```kyro
fn rename(id, name) {
    if (db.run("UPDATE users SET name = ? WHERE id = ?", [name, id])["changes"] == 0) {
        throw ValueError("There is no user ${id}.");
    }
}

try {
    db.transaction(fn() {
        rename(1, "Ada Lovelace");
        rename(99, "Nobody");
    });
} catch (e) {
    echo e; // ValueError: There is no user 99.
}
echo db.value("SELECT name FROM users WHERE id = 1"); // Ada
```

The function can't be async. A transaction inside another one only takes back its own changes if it fails.

### Errors

```kyro
try {
    db.run("INSERT INTO users (name, email) VALUES (?, ?)", ["Eve", "ada@example.com"]);
} catch (e) {
    echo e; // DatabaseError: UNIQUE constraint failed: users.email.
}
```

### Types

| Kyro | SQLite |
| :--- | :--- |
| Number | `INTEGER` if it is whole, otherwise `REAL` |
| BigInt | `INTEGER`, or `ValueError` if it needs more than 64 bits |
| String | `TEXT` |
| Bool | `INTEGER`, so it is read as `1` or `0` |
| `nil` | `NULL` |
| List of bytes from 0 to 255 | `BLOB` |

* Store other lists and dictionaries as text, with `stringify()` and `parse()` of [`std:json`](./json.md).
* SQLite accepts any type in any column, unless the table is created with `STRICT`.
* Integers are read as a Number, or as a [BigInt](../core.md#bigints) if they are beyond 2^53 and a Number wouldn't be exact.
* If two columns of a row have the same name, only the last one is kept. Rename one with `AS`.
* Foreign keys are checked.

---

## Web Apps

This [`lib:http`](../lib/http.md) app keeps its notes in a file:

```kyro
var http = use("lib:http");
var sqlite = use("std:sqlite");

var db = sqlite.open("notes.db");
db.script("CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, text TEXT NOT NULL)");

class Note < http.Model {
    var text = String;
}

var app = http.App("Notes");

fn list_notes() {
    return db.all("SELECT * FROM notes ORDER BY id");
} |> app.get("/notes");

fn read_note(id = Number) {
    var note = db.get("SELECT * FROM notes WHERE id = ?", [id]);
    if (note == nil) {
        throw http.HttpException(404, "There is no such note.");
    }
    return note;
} |> app.get("/notes/{id}");

fn add_note(note = Note) {
    var id = db.run("INSERT INTO notes (text) VALUES (?)", [note.text])["last_id"];
    return {"id": id, "text": note.text};
} |> app.post("/notes", status = 201);

await app.start(8000);
```
