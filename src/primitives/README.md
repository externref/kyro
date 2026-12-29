# kyro primitive methods

this directory contains the native method implementations for kyro's built-in primitive data types: lists, dictionaries, strings, and numbers.

---

## how it works

when dot-notation is accessed on a primitive value (e.g., `list.len()`), the interpreter's `attribute` method delegates to a dispatcher function inside this folder (such as `get_list_method`).

each method is a small struct that holds the primitive's state (a shared `Rc<RefCell<...>>` for lists and dictionaries, a copy for strings and numbers) and implements `KyroCallable`. the dispatcher matches on the method name and returns the struct wrapped in `Value::Callable`.

---

## primitives reference

### lists (`list.rs`)
interacts with dynamic arrays.
* `len()`: returns the number of elements in the list.
* `push(value)`: appends an element to the end of the list.
* `pop()`: removes and returns the last element from the list.
* `insert(index, value)`: inserts an element at an index.
* `remove(index)`: removes and returns the element at an index.
* `clear()`: removes all elements.
* `contains(value)`: returns whether the list has the value.
* `index_of(value)`: returns the index of the value, or `-1`.
* `slice(start, end)`: returns a new list from start (inclusive) to end (exclusive).
* `join(separator)`: joins the elements into a string. the separator defaults to `""`.
* `map(func)`: returns a new list with `func` applied to each element.
* `filter(func)`: returns a new list of the elements `func` accepts.
* `reverse()`: reverses the list in place.
* `sort()`: sorts the list in place: numbers by value, then other values by their text, then nested lists element by element. instances are sorted with `__lt__` if they all have it.

```javascript
var list = [10, 20];
list.push(30);
echo list.len();
echo list.pop();
```

### dictionaries (`dict.rs`)
interacts with key-value map structures. keys are automatically stringified during lookups.
* `len()`: returns the number of key-value pairs in the dictionary.
* `keys()`: returns a list containing all keys present in the dictionary.
* `remove(key)`: deletes a key-value entry and returns the removed value.
* `values()`: returns a list containing all values.
* `entries()`: returns a list of `[key, value]` pairs.
* `get(key, default)`: returns the value for a key, or the default if it is missing.
* `has_key(key)`: returns whether the key exists.
* `merge(other)`: copies all entries of another dictionary into this one.
* `clear()`: removes all entries.

```javascript
var dict = {"name": "alice", "role": "dev"};
echo dict.len();
echo dict.keys();
echo dict.remove("role");
```

### strings (`string.rs`)
interacts with string slices. operations are safe against multi-byte utf-8 characters.
* `len()`: returns the character count of the string.
* `slice(start, end)`: returns a substring from the start index (inclusive) to the end index (exclusive).
* `split(separator)`: splits the string by a separator string and returns a list of parts.
* `trim()`: removes leading and trailing whitespace.
* `contains(substring)`: returns whether the string has the substring.
* `starts_with(prefix)` / `ends_with(suffix)`: checks the start or end of the string.
* `index_of(substring)`: returns the character index of the substring, or `-1`.
* `replace(old, new_str)`: replaces all occurrences of a substring.
* `to_lower()` / `to_upper()`: converts the case.
* `repeat(count)`: repeats the string.
* `to_number()`: parses the string into a number.

```javascript
var text = "a,b,c";
var comma = ",";
var list = text.split(comma);
echo list;
echo text.slice(0, 3);
```

### numbers (`number.rs`)
interacts with double-precision floating-point numbers.
* `floor()`: rounds the number down to the nearest integer.
* `ceil()`: rounds the number up to the nearest integer.
* `round()`: rounds the number to the nearest integer.
* `abs()`: returns the absolute value of the number.
* `round_to(precision)`: rounds to a number of decimal places.
* `clamp(min, max)`: limits the number to a range.
* `sqrt()`: returns the square root.
* `pow(exponent)`: raises the number to a power.
* `to_hex()` / `to_binary()`: converts the number to a hexadecimal or binary string.

```javascript
var num = -3.14;
echo num.abs();
echo num.floor();
```

---

## how to add a new primitive method

to add a new method to a primitive type (for example, adding `.first()` to lists):

1. **create the struct**: open `list.rs`, and implement `KyroCallable` for a struct holding the list pointer:
   ```rust
   pub struct FirstFn {
       pub list: Rc<RefCell<Vec<Value>>>,
   }
   impl KyroCallable for FirstFn {
       fn arity(&self) -> usize {
           0
       }
       fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
           Ok(self.list.borrow().first().cloned().unwrap_or(Value::Nil))
       }
       fn name(&self) -> &str {
           "first"
       }
   }
   ```
   if the method takes arguments, also implement `parameter_names()`, and `default_value()` for optional ones. report bad input with `interpreter.raise_error(...)`.
   it also needs a `trace` that visits the list, like the other structs, so that the garbage collector can see it.

2. **register in the dispatcher**: add an arm to the match block of `get_list_method` in the same file:
   ```rust
   "first" => Ok(Value::Callable(Rc::new(FirstFn { list }))),
   ```
