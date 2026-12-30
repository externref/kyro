---
title: json
---

This module reads and writes JSON text and files.

**Include using**

```kyro
var json = use("lib:json");
```

JSON objects become dictionaries, arrays become lists, and `null` becomes `nil`.

### loads

```kyro
loads(json_str)
```

Converts JSON text to a Kyro value. Throws `JSONDecodeError` if the text isn't valid JSON.

* **Parameters:**
    * `json_str` *(String)*: The JSON text.
* **Returns:** *(Any)* The value.

```kyro
var json = use("lib:json");

var user = json.loads("{\"name\": \"Ada\", \"age\": 36}");
echo user["name"]; // Ada
```

### dumps

```kyro
dumps(value, indent = nil)
```

Converts a value to JSON text. Throws `TypeError` for values that JSON doesn't have, such as class instances, and `ValueError` for infinite numbers or values nested more than 128 levels deep.

* **Parameters:**
    * `value` *(Any)*: A dictionary, list, string, number, boolean, or `nil`.
    * `indent` *(Number, optional)*: The spaces per level. By default, everything is on one line.
* **Returns:** *(String)* The JSON text.

```kyro
var json = use("lib:json");

echo json.dumps({"ok": true, "items": [1, 2]}); // {"ok":true,"items":[1,2]}
```

### load

```kyro
load(filepath)
```

Reads a JSON file and converts it like `loads()`. Throws `IOError` if the file can't be read.

* **Parameters:**
    * `filepath` *(String)*: The file to read.
* **Returns:** *(Any)* The value.

### dump

```kyro
dump(value, filepath, indent = nil)
```

Converts a value like `dumps()` and writes it to a file.

* **Parameters:**
    * `value` *(Any)*: The value.
    * `filepath` *(String)*: The file to write. It is replaced if it exists.
    * `indent` *(Number, optional)*: The spaces per level. By default, everything is on one line.

```kyro
var json = use("lib:json");

json.dump({"theme": "dark"}, "settings.json", indent = 2);
echo json.load("settings.json")["theme"]; // dark
```

### JSONDecodeError

```kyro
JSONDecodeError(message)
```

Thrown by `loads()` and `load()` for text that isn't valid JSON. It inherits from `Exception`.

* **Parameters:**
    * `message` *(String)*: What is wrong with the text.
