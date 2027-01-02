The language uses a dynamic, C-style syntax with modern features, including function declarations with `fn`, getter properties with `property`, pipeline decorators and data chaining with `|>`, `class`-based OOP with multiple inheritance using `<` (inheriting implicitly from `Object`), structured exception handling with `try/catch/throw`, compound assignments, ternary expressions, Python-like bracket slicing, and list comprehensions.

## Declarations

### Variables & Multi-Assignment
Variables are declared with the `var` keyword and are dynamically typed. Kyro supports sequence destructuring, multi-variable declarations, and atomic variable swapping (`a, b = b, a`):

```kyro
var x = 10.0;
var uninitialized; // Defaults to nil implicitly

// Multi-variable assignment and atomic swapping
var a, b = 1, 2;
a, b = b, a; // Swaps values! a is 2, b is 1

// List and Dictionary destructuring
var [first, second] = ["apple", "banana"];
var { name, role } = { "name": "bob", "role": "dev" };
```

### Numbers & BigInts
Numbers are double-precision floats, which are exact for whole numbers up to 2^53. Write an `n` after a whole number for a [BigInt](core.md#bigints), which is exact at any size:

```kyro
var price = 9.99;
var mask = 0xFF;
var large = 123456789012345678901234567890n;
echo large * 2n; // 246913578024691357802469135780
```

### Functions, Properties, and Pipeline Decorators
Functions are defined using the `fn` keyword, followed by a name, parameter list in parentheses, and a body block. Parameters can optionally define default fallback values or be passed using keyword arguments.

```kyro
fn multiply(x, y = 2.0) {
    return x * y;
}

// Call using positional arguments
multiply(2.0, 3.0); // 6 

// Call relying on default parameter value for y
multiply(5.0);      // 10

// Call using keyword arguments out of order
multiply(y = 4.0, x = 3.0); // 12
```

Functions can also be declared anonymously as closures (lambdas):

```kyro
var double = fn(x) {
    return x * 2.0;
};

echo double(5.0); // 10
```

#### Properties (Getters)
Properties are defined using the `property` keyword. They behave like functions but auto-evaluate on access without parentheses:


```kyro
property version() {
    return "1.0.0";
}

echo version; // Auto-executes getter! Output: 1.0.0
```

#### Pipeline Decorators & Data Piping (`|>`)
The pipeline operator `|>` passes the left-hand value as the first argument to the function on the right. It can be used for **function decorators** or **data pipelines**:

```kyro
fn logger(func) {
    return fn(x) {
        echo "Executing function: " + func.__name__;
        return func(x);
    };
}

fn square(n) {
    return n * n;
} |> logger;

echo square(5); // Logs "Executing function: square", outputs 25

// Data Pipeline Chaining
var result = 5 |> fn(x) { return x + 10; } |> fn(x) { return x * 2; };
echo result; // 30
```

### Async Functions & Tasks

Calling an `async fn` returns a `Task` instead of running the function right away. `await` waits for a task and gives its result, and other tasks run in the meantime:

```kyro
var task = use("std:task");

async fn fetch(name, ms) {
    await task.sleep(ms);
    return "${name} done";
}

// Both run at the same time, so this takes 200 ms.
var first = fetch("first", 200);
var second = fetch("second", 100);
echo await first;
echo await second;
```

* A task starts at the next `await`, or when the script ends. Only one task runs at a time, and it is never interrupted between two `await`s.
* `await` can be used in async functions and at the top level of a script or module. Methods and anonymous functions can be async too: `async fn(x) { ... }`. `__init__` and properties can't.
* `await` binds tighter than operators, so `await a + await b` adds the results.
* An error in a task is thrown where the task is awaited. If nothing awaits the task, the error is printed and the script exits with code 70 when it is done.
* A script waits for its remaining tasks before it exits.
* A task can be awaited many times, and has the methods `is_done()` and `cancel()`. Cancelling stops it at its current `await`, along with any task that only it was waiting for. Awaiting a cancelled task throws `CancelledError`.

See [`std:task`](std/task.md) for waiting for several tasks, time limits, files, and programs, and [`lib:http`](lib/http.md) for web requests and apps.

### Classes & Multiple Inheritance
Classes are declared with the `class` keyword and can inherit from one or multiple parent classes using `< Parent1, Parent2` (defaulting to `Object` if omitted). A parent can come from a module, such as `class User < http.Model`. Instances can dynamically attach fields at runtime, be made callable using `__call__`, or overload standard operators using magic methods (`__add__`, `__getattribute__`, `__getitem__`, etc.).

```kyro
class Flyer {
    fn fly(self) { return "flying high"; }
}

class Swimmer {
    fn swim(self) { return "swimming fast"; }
}

// Multiple Inheritance
class Duck < Flyer, Swimmer {
    fn __init__(self, name) {
        self.name = name;
    }

    property sound(self) {
        return "${self.name} says quack!";
    }
}

fn main() {
    var d = Duck("donald");
    echo d.sound;  // Accesses property without ()
    echo d.fly();  // Inherited from Flyer
    echo d.swim(); // Inherited from Swimmer
}
```

## Statements & Expressions

### Control Flow & Ternary Operator
Kyro supports standard control flow structures as well as inline ternary expressions (`cond ? a : b`):

```kyro
// Ternary operator
var age = 20;
var status = age >= 18 ? "adult" : "minor";
echo status; // "adult"

// if/else
if (x > 10.0) {
    echo "greater";
} else {
    echo "less or equal";
}

// while loop
while (x > 0.0) {
    x -= 1; // Compound subtraction
}

// standard for loop
for (var i = 0; i < 5.0; i += 1) {
    echo i;
}

// for-in loop (supports Lists, Dicts, and Custom Iterators via __next__)
var fruits = ["apple", "banana"];
for (var fruit in fruits) {
    echo fruit;
}
```

### Compound Assignment Operators
Kyro supports in-place arithmetic modifications (`+=`, `-=`, `*=`, `/=`, `%=`):

```kyro
var count = 10;
count += 5; // 15
count *= 2; // 30
```

### Bracket Slicing & List Comprehensions
Kyro features Python-style list/string slicing (`[start:end:step]`) and list comprehensions:

```kyro
// Python-like Bracket Slicing
var nums = [10, 20, 30, 40, 50];
echo nums[1:4];   // [20, 30, 40]
echo nums[::-1];  // [50, 40, 30, 20, 10] (Reversed!)

var text = "Hello World";
echo text[0:5];   // "Hello"

// List Comprehensions with optional conditional guards
var doubled_evens = [x * 2 for var x in range(0, 10) if x % 2 == 0];
echo doubled_evens; // [0, 4, 8, 12, 16]
```

### Triple-Quote Multi-line Raw Strings
Multi-line raw string literals are written using triple quotes (`""" ... """`):

```kyro
var query = """
SELECT id, username, email
FROM users
WHERE status = 'active';
""";

echo query;
```

### Documentation Strings

A string at the start of a function, method, property, class or file describes it. [Editors](editors.md) show the text, and scripts can read that of a function or class with `__doc__`. Texts can use Markdown, and the parameters listed as below appear next to the arguments while typing:

```kyro
fn greet(name, greeting = "Hello") {
    """Creates a greeting.

    * **Parameters:**
        * `name` *(String)*: Who to greet.
        * `greeting` *(String, optional)*: The first word.
    * **Returns:** *(String)* The greeting.
    """;
    return "${greeting}, ${name}!";
}

echo greet.__doc__.split("\n")[0]; // Creates a greeting.
```

The spaces that indent all lines are removed. A string with `${...}` is a value and not documentation, but triple quotes keep it as text.

### Exception Handling
Exceptions are handled with `try`/`catch` blocks, and can be thrown with instantiated exception objects (`ValueError`, `TypeError`, `AttributeError`, `IndexError`, `TimeoutError`, `CancelledError`, `IOError`, `NetworkError`, `DatabaseError`) or strings:

```kyro
try {
    var value = list[10.0];
} catch (err) {
    echo "failed: " + err.message;
}

throw ValueError("something went wrong");
```

---

/// details | For a quick overview of supported keywords, here is the updated `TokenType` enum.
```rust
#[rustfmt::skip]
#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    LeftParen, RightParen, LeftBrace, RightBrace,
    LeftBracket, RightBracket, Colon, Question,
    Comma, Dot, Minus, Plus, Semicolon, Slash, Star, Percent,
    Bang, BangEqual, Equal, EqualEqual,
    PlusEqual, MinusEqual, StarEqual, SlashEqual, PercentEqual,
    Greater, GreaterEqual, Less, LessEqual,
    Identifier, String, Number,
    And, Class, Else, False, Fn, Property, For, If, Nil, Or,
    Echo, Return, Super, This, True, Var, While,
    Try, Catch, Throw, 
    Break, Continue, Async, Await,
    In,
    Ampersand, Pipe, PipeGreater, Caret, Tilde, LessLess, GreaterGreater,
    Arrow,
    Eof,
}
```
///
