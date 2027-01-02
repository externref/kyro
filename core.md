---
title: core
---

The core global functions, reflection utilities, and built-in literal types available in `kyro`.

**Also look at:**

* [`std`](std/index.md): built-in standard library (native in rust).
* [`lib`](lib/index.md): modules under `lib/` written in kyro.

## Built-in Types & The Base `Object` Class

Every value and built-in type in `kyro` inherits from a root base class named **`Object`**.

* **`Object`**: The base class of every value and built-in type.
* **`Bool`**: The type of `true` and `false`.
* **`Nil`**: The type of `nil`.
* **`Callable`**: The type of functions, methods and everything else that can be called, apart from classes.
* **`Class`**: The type of classes.

Each built-in literal type has a corresponding global class object in the namespace (such as `Object`, `List`, `Dict`, `String`, `Number`, `BigInt`, `Bool`, `Nil`, `Callable`, `Class`, and `Task`) which can be used for runtime type-checking and reflections using `is_instance()`.

```
                  Object
                 /  |   \
            Class  List  Number ... (All Built-in & User Classes)
```

### Lists (`[...]`)
Lists are ordered, mutable collections of values.
* **Internal Representation:** `Value::List` variant wrapping a heap-allocated `Rc<RefCell<Vec<Value>>>`.
* **Namespace Class:** `List < Object`

#### Syntax & Manipulation
```kyro
// Dynamic literal construction
var list = [1.0, 2.0, 3.0];

// Subscript indexing & slicing
var first = list[0];
var slice = list[1:3]; // [2.0, 3.0]

// Index assignment
list[1] = 100.0;
```

#### Bound Methods
* **`.len()`**: Returns the number of elements in the list.
* **`.push(value)`**: Appends a value to the end of the list.
* **`.pop()`**: Removes and returns the last element of the list.
* **`.clear()`**: Removes all elements from the list.
* **`.remove(index)`**: Removes and returns the item at the specified index.
* **`.join(separator)`**: Joins list elements into a single string using a separator.
* **`.map(func)`**: Transforms each element using a callback function/lambda and returns a new list.
* **`.filter(func)`**: Returns a new list containing elements that satisfy a predicate function.
* **`.contains(value)`**: Returns `true` if the list contains the given item.
* **`.index_of(value)`**: Returns the index of the first occurrence of the item, or `-1`.
* **`.insert(index, value)`**: Inserts an element at a specific index.
* **`.slice(start, end)`**: Returns a sub-list slice from `start` up to `end`.
* **`.reverse()`**: Reverses the list elements in place.
* **`.sort()`**: Sorts the list elements in place. Numbers are ordered by value and strings alphabetically. In a mixed list, numbers come first and nested lists last. A list of instances is sorted with their `__lt__` method.

### Dictionaries (`{...}`)
Dictionaries are mutable key-value maps, which keep their entries in the order they were added.
* **Internal Representation:** `Value::Dict` variant wrapping an `Rc<RefCell<IndexMap<String, Value>>>`.
* **Namespace Class:** `Dict < Object`

#### Syntax & Manipulation
```kyro
// Dynamic literal construction
var dict = {"key": "val"};

// Subscript indexing
var value = dict["key"];

// Index assignment
dict["new_key"] = "new_val";
```

#### Bound Methods
* **`.len()`**: Returns the number of key-value pairs.
* **`.keys()`**: Returns a list of all keys in the dictionary.
* **`.values()`**: Returns a list of all values in the dictionary.
* **`.clear()`**: Removes all entries from the dictionary.
* **`.remove(key)`**: Removes the specified key and returns its associated value. The other entries keep their order.
* **`.get(key, default)`**: Safely retrieves value for `key`, or returns `default` (or `nil`) if not found.
* **`.has_key(key)`**: Returns `true` if the dictionary contains the given key.
* **`.entries()`**: Returns a list of `[key, value]` pairs.
* **`.merge(other)`**: Merges another dictionary into the current dictionary, and returns `nil`.

### Strings
Strings represent UTF-8 encoded text sequences.
* **Internal Representation:** `Value::String` variant.
* **Namespace Class:** `String < Object`

#### Syntax & String Interpolation
Strings support inline interpolation via `${expr}` and bracket indexing/slicing (`str[0:5]`):
```kyro
var name = "kyro";
var greeting = "Hello, ${name}!";
var sub = greeting[0:5]; // "Hello"
```

#### Bound Methods
* **`.len()`**: Returns the character length of the string.
* **`.slice(start, end)`**: Returns a substring from the `start` index up to `end`.
* **`.split(separator)`**: Splits the string into a list of substrings.
* **`.trim()`**: Removes leading and trailing whitespace.
* **`.contains(substring)`**: Returns `true` if the string contains the given substring.
* **`.to_lower()`**: Converts string characters to lowercase.
* **`.to_upper()`**: Converts string characters to uppercase.
* **`.replace(old, new_str)`**: Replaces all occurrences of the substring `old` with `new_str`.
* **`.starts_with(prefix)`**: Returns `true` if the string starts with `prefix`.
* **`.ends_with(suffix)`**: Returns `true` if the string ends with `suffix`.
* **`.index_of(substring)`**: Returns the starting character index of a substring, or `-1`.
* **`.repeat(count)`**: Repeats the string `count` times.
* **`.to_number()`**: Parses and converts string into a numeric value.
* **`.to_bigint()`**: Parses a whole decimal number of any size as a [BigInt](#bigints). Throws `ValueError` for other text.

### Numbers
Numbers represent double-precision floating point numeric values in kyro.
* **Internal Representation:** `Value::Number` variant wrapping `f64`.
* **Namespace Class:** `Number < Object`

#### Bound Methods
* **`.floor()`**: Rounds the number down to the nearest integer.
* **`.ceil()`**: Rounds the number up to the nearest integer.
* **`.round()`**: Rounds the number to the nearest integer.
* **`.abs()`**: Returns the absolute value of the number.
* **`.clamp(min, max)`**: Clamps the numeric value between `min` and `max` bounds.
* **`.round_to(precision)`**: Rounds the number to specified decimal precision.
* **`.sqrt()`**: Returns the square root of the number.
* **`.pow(exponent)`**: Raises the number to the specified power.
* **`.to_hex()`**: Formats an integer number as a hexadecimal string.
* **`.to_binary()`**: Formats an integer number as a binary string.
* **`.to_bigint()`**: Converts a whole number to a [BigInt](#bigints). Throws `ValueError` for fractions, infinity and `NaN`.

### BigInts
BigInts are whole numbers of any size, which are always exact. Numbers are only exact up to 2^53.
* **Internal Representation:** `Value::BigInt` variant wrapping an `Rc<BigInt>`.
* **Namespace Class:** `BigInt < Object`

#### Syntax & Arithmetic
Write an `n` after a decimal or hexadecimal whole number:
```kyro
echo 9007199254740992 + 1;   // 9007199254740992
echo 9007199254740992n + 1n; // 9007199254740993
echo 2n.pow(100);            // 1267650600228229401496703205376
echo 0xFFn;                  // 255
echo -7n / 2n;               // -3
echo -7n % 2n;               // -1
```

* All operators of Numbers work. `/` drops the fraction, and dividing by `0n` throws `ValueError`.
* Arithmetic with a BigInt and a Number throws `TypeError`, as the result might not be exact. Convert one of them with `to_bigint()` or `to_number()` first.
* Comparisons accept both, so `1n == 1` and `1n < 1.5` are `true`.
* `<<` and `>>` throw `ValueError` for negative counts. Bitwise operators treat negative BigInts as two's complement with endless leading ones.
* Indexes, slices, `range()` and other functions that ask for a Number don't accept a BigInt.
* Results of more than about 2^30 bits throw `ValueError`.

#### Bound Methods
* **`.abs()`**: Returns the absolute value of the BigInt.
* **`.pow(exponent)`**: Raises the BigInt to a power, which can be a BigInt or a whole Number. Throws `ValueError` for negative exponents.
* **`.sqrt()`**: Returns the square root, rounded down to a whole BigInt. Throws `ValueError` for negative BigInts.
* **`.to_number()`**: Converts the BigInt to the nearest Number, or infinity if it is too large.
* **`.to_hex()`**: Formats the BigInt as a hexadecimal string, with a `-` in front if it is negative.
* **`.to_binary()`**: Formats the BigInt as a binary string, with a `-` in front if it is negative.

### Tasks
Tasks are calls of async functions, and other work that runs in the background. See [Async Functions & Tasks](syntax.md#async-functions-tasks).
* **Namespace Class:** `Task < Object`

#### Bound Methods
* **`.cancel()`**: Stops the task, so that awaiting it throws `CancelledError`. Returns `false` if there was nothing to cancel, for example because it was already done.
* **`.is_done()`**: Returns `true` if the task has finished, failed or been cancelled.

---

## Built-in Exception Classes

kyro features a structured, object-oriented exception hierarchy inheriting from `Exception` and `Object`.

```
Object -> Exception -> ValueError
                    -> AttributeError
                    -> TypeError
                    -> IndexError
                    -> TimeoutError
                    -> CancelledError
                    -> IOError
                    -> NetworkError
                    -> DatabaseError
```

### Exception
The base class of the entire exception hierarchy. All built-in and user-defined exception structures inherit from `Exception`.
* **Properties:**
    * `message`: A message describing the cause of the error.
* **Methods:**
    * `__init__(self, message = "")`: Automatically assigns the provided message.
    * `__str__(self)`: Formats and returns the exception message as `ClassName: Message`.

### ValueError (inherits from `Exception`)
Thrown when an operation receives an argument of the correct type but an inappropriate value (e.g. invalid string parsing using `to_number()`).

### TypeError (inherits from `Exception`)
Thrown when an operation is applied to an object of an inappropriate type (e.g., trying to execute math on non-numbers, or calling a non-callable value).

### AttributeError (inherits from `Exception`)
Thrown when an attribute reference fails on an object or class instance.

### IndexError (inherits from `Exception`)
Thrown when a subscript index is out of bounds.

### TimeoutError (inherits from `Exception`)
Thrown when a task takes longer than the limit given to `timeout()` in [`std:task`](std/task.md#timeout), or an HTTP request takes too long.

### CancelledError (inherits from `Exception`)
Thrown when awaiting a task that was cancelled.

### IOError (inherits from `Exception`)
Thrown when a file or folder can't be read or changed, such as when it doesn't exist, or when a program can't be started.

### NetworkError (inherits from `Exception`)
Thrown by [`std:net`](std/net.md) and [`lib:http`](lib/http.md) when a connection can't be made, breaks, or was closed.

### DatabaseError (inherits from `Exception`)
Thrown by [`std:sqlite`](std/sqlite.md) when a statement fails, such as when a value has to be unique but isn't.

---

## String Representation (`__str__`) Protocol

Whenever a class instance is printed using `echo` or `print()`, interpolated into a string with `${...}`, or converted via `use("std:util").to_string()`, the interpreter checks if the instance defines a `__str__()` magic method. If present, it executes `__str__()` and uses the returned string representation.

```kyro
class CustomItem {
    fn __init__(self, val) {
        self.val = val;
    }
    
    fn __str__(self) {
        return "CustomItem(" + use("std:util").to_string(self.val) + ")";
    }
}

var item = CustomItem(100.0);
echo item; // Output: CustomItem(100)
```

---

## Core Globals & Reflection

### `id(item)`
Returns the unique memory address of the given item. 
* **Backend Implementation:** `IdFn` Rust struct in `stdlib/mod.rs`.

**Usage:**
```kyro
var x = [1.0, 2.0, 3.0];
echo id(x); // Prints memory address
```

### `dir(item)`
Returns a list of strings containing all keys, methods, and attributes associated with the specified item.
* **Backend Implementation:** `DirFn` Rust struct in `stdlib/mod.rs`.

**Usage:**
```kyro
var list = [1.0, 2.0];
echo dir(list); // ["clear", "contains", "filter", "index_of", "insert", "join", "len", "map", "pop", "push", "remove", "reverse", "slice", "sort"]
```

### `is_instance(item, class)`
Checks whether the provided item is an instance of the specified class (or inherits from it). Supports both custom class structures and native built-in types (`Object`, `String`, `Number`, `BigInt`, `List`, `Dict`, `Bool`, `Nil`, `Callable`, `Class`, `Task`).
* **Backend Implementation:** `IsInstanceFn` Rust struct in `stdlib/mod.rs`.

**Usage:**
```kyro
// Checking primitive types using namespace classes
echo is_instance(42.0, Number);     // true
echo is_instance(42n, BigInt);      // true
echo is_instance(42n, Number);      // false
echo is_instance("hello", String);  // true
echo is_instance("hello", Object);  // true

// Checking custom OOP hierarchies
class Animal {}
class Dog < Animal {}

var poppy = Dog();
echo is_instance(poppy, Dog);      // true
echo is_instance(poppy, Animal);   // true (honors inheritance)
echo is_instance(poppy, Object);   // true (all instances inherit from Object)
echo is_instance(poppy, List);     // false
```

### `type_of(value)`
Inspects the provided value and returns its corresponding namespace class object (type constructor).
* **Backend Implementation:** `TypeOfFn` Rust struct in `stdlib/mod.rs`.

**Usage:**
```kyro
echo type_of("hello") == String; // true
echo type_of(42.0) == Number;    // true
echo type_of([1.0, 2.0]) == List; // true

class Hello {}
var h = Hello();
echo type_of(h) == Hello;        // true
echo type_of(Hello) == Class;    // true
```

### `range(start, end, step = 1)`
Generates a sequential list of numbers from the `start` value up to (but excluding) the `end` value, progressing by the `step` size.
* **Backend Implementation:** `RangeFn` Rust struct in `stdlib/mod.rs`.

**Usage:**
```kyro
// Range from 0 to 5 using default step size of 1
var r1 = range(0, 5); 
echo r1; // [0, 1, 2, 3, 4]

// Range with custom step size
var r2 = range(0, 10, step = 2);
echo r2; // [0, 2, 4, 6, 8]

// Reverse range using negative step size
var r3 = range(5, 0, step = -1);
echo r3; // [5, 4, 3, 2, 1]
```

### `use(module)`
Loads a standard library or external module. All modules in kyro are namespace-isolated and must be explicitly imported. Calling `use` returns a module instance containing its native functions and values.
If used on a folder, the `main.kyro` or `main.ky` file is included instead.

Paths such as `use("./helpers")` are relative to the script that calls `use`, or else to the current directory. The extension is optional. Each file runs only once, however often it is imported, and modules can't import each other in a circle.

**Usage:**
```kyro
var util = use("std:util");
echo util.to_number("123.45");
```

### `__name__`
A pre-loaded global variable storing the current module's name. For the primary entrypoint script, this evaluates to `"__main__"`.

**Usage:**
```kyro
if (__name__ == "__main__") {
    echo "Running as main script";
}
```

### `__version__`
A pre-loaded global variable storing the version of Kyro as a string.

**Usage:**
```kyro
echo __version__;
```

### `instance.__class__`
Accessing `__class__` on any class instance returns its underlying class definition as a class object.

**Usage:**
```kyro
var class_name = my_instance.__class__.__name__;
```

### `callable.__name__`
Accessing `__name__` on any callable object (such as a class or function) returns its string identifier.

**Usage:**
```kyro
echo my_function.__name__; // "my_function"
```

---

## Memory Management

Memory is managed automatically. A value is freed as soon as nothing refers to it, and a variable stops referring to its value when its block or function ends. A variable captured by a closure lasts as long as the closure does. Top-level variables last until the script ends.

Values that refer to each other in a circle, such as a parent and child object, are freed by a garbage collector. It runs from time to time as a script creates lists, dicts, objects and closures, so these values may stay in memory for a while after their last use.

```kyro
class Node < Object {
    fn __init__(self, parent = nil) { self.parent = parent; self.children = []; }
}

fn build() {
    var parent = Node();
    parent.children.push(Node(parent)); // The parent and child refer to each other
}

build(); // Both are freed later by the garbage collector
```

To free the value of a top-level variable early, assign `nil` to it.

**Limits:**

* The collector pauses the script while it runs. The pause grows with the number of live values, and can reach about half a second with a million of them.
* Tasks that wait for each other and can never finish are not freed until the script ends.
