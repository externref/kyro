
The language uses a C-style syntax with modern language features, including function declarations with `fn`, `class`-based OOP with inheritance using `<`, and structured exception handling with `try/catch/throw`.

## Declarations

### Variables
Variables are declared with the `var` keyword and require strict type annotations. kyro also supports sequence destructuring for lists and dictionaries:

```kyro
var x: Number = 10.0;
var uninitialized: String; // Defaults to nil implicitly

// List and Dictionary destructuring (with optional dynamic typing bypass)
var [first, second]: Any = ["apple", "banana"];
var { name, role }: Any = { "name": "bob", "role": "dev" };
```

### Functions
Functions are defined using the `fn` keyword, followed by a name, parameter list in parentheses, an optional return type arrow (`->`), and a body block. Parameters must declare explicit type signatures and can optionally define default fallback values.

```kyro
fn multiply(x: Number, y: Number = 2.0) -> Number {
    return x * y;
}

// Call using purely positional arguments
multiply(2.0, 3.0); // 6 

// Call relying on the default parameter value for y
multiply(5.0);    // 10

// Call using keyword arguments out of order
multiply(y = 4.0, x = 3.0); // 12
```

Functions can also be declared anonymously as typed expressions (lambdas) and assigned to variables or passed as callbacks:

```kyro
var double: Callable = fn(x: Number) -> Number {
    return x * 2.0;
};

print(double(5.0)); // 10
```

### Classes
Classes are declared with the `class` keyword and can optionally inherit from a parent class using `<`. Methods inside the class require the `fn` prefix, and `self` must be passed as the explicit first parameter. Instances cannot have properties attached or modified unless declared as strict attributes inside the class body.

```kyro
var io: io = use("std:io");

class Animal {
    fn do_sound(self) {
        io.println("generic animal sound");
    }
}

class Cat < Animal {
    // Declarations for strict instance attribute verification
    var name: String;

    fn __init__(self, name: String) {
        self.name = name;
    }
    
    fn do_sound(self) {
        io.println("${self.name} says meow");
    }
}

fn main() {
    var cat: Cat = Cat("bob");
    cat.do_sound();
}
```

## Statements

### Control Flow
kyro supports standard C-style control flow structures with conditions enclosed in parentheses, as well as strictly typed `for-in` iterator loops.

```kyro
// if/else
if (x > 10.0) {
    echo "greater";
} else {
    echo "less or equal";
}

// while loop
while (x > 0.0) {
    x = x - 1.0;
}

// standard for loop with strictly typed iterator variable
for (var i: Number = 0; i < 5.0; i = i + 1.0) {
    echo i;
}

// typed for-in loop (supports Lists, Dicts, and Custom Iterators)
var fruits: List<String> = ["apple", "banana"];
for (var fruit: String in fruits) {
    echo fruit;
}
```

### Exception Handling
Exceptions are handled with `try`/`catch` blocks, and can be thrown with instantiated exception objects or strings.

```kyro
try {
    var value: Any = list[10.0];
} catch (err) {
    echo "failed: " + err.message;
}

throw ValueError("something went wrong");
```

### Output
The `echo` statement prints values followed by a newline.

```kyro
echo "hello world";
```

## Expressions

### Literals and Collections
kyro supports lists, dictionaries, and string interpolation with compile-time parsing.

```kyro
// lists
var fruits: List<String> = ["apple", "banana"];

// dictionaries
var user: Dict<String, String> = { "name": "bob", "role": "dev" };

// string interpolation
var label: String = "progress";
var percent: Number = 50.0;
echo "${label}: ${percent}%"; // progress: 50%
```

### Operators
The language uses standard C-style operators for arithmetic (including modulo `%`), comparison, logic, and bitwise operations (`&`, `|`, `^`, `~`, `<<`, `>>`).

---

/// details | For a quick overview on the supported keywords here's the updated `TokenType` enum.
```rust
#[rustfmt::skip]
#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    LeftParen, RightParen, LeftBrace, RightBrace,
    LeftBracket, RightBracket, Colon,
    Comma, Dot, Minus, Plus, Semicolon, Slash, Star, Percent,
    Bang, BangEqual, Equal, EqualEqual,
    Greater, GreaterEqual, Less, LessEqual,
    Identifier, String, Number,
    And, Class, Else, False, Fn, For, If, Nil, Or,
    Echo, Return, Super, This, True, Var, While,
    Try, Catch, Throw, 
    Break, Continue,
    In,
    Ampersand, Pipe, Caret, Tilde, LessLess, GreaterGreater,
    Arrow,
    Eof,
}
```