# Kyro Grammar Reference

This document defines the formal syntactic grammar of the Kyro language using a modified context-free BNF (Backus-Naur Form) notation, accompanied by practical code examples.

---

## Lexical Tokens and Keywords

Kyro keywords are reserved and cannot be used as identifiers.

```text
keyword     -> "and" | "class" | "else" | "false" | "fn" | "property" 
             | "for" | "if" | "in" | "nil" | "or" | "echo" | "return" 
             | "super" | "self" | "true" | "var" | "while" 
             | "try" | "catch" | "throw" | "break" | "continue"

symbol      -> "(" | ")" | "{" | "}" | "[" | "]" | ":" | "?" | "," 
             | "." | "-" | "+" | ";" | "/" | "*" | "%" | "!" 
             | "!=" | "=" | "==" | "+=" | "-=" | "*=" | "/=" | "%="
             | "<" | "<=" | ">" | ">=" | "&" | "|" | "^" | "~" | "<<" | ">>"
```

---

## Program and Declarations

A Kyro program is a sequence of declarations executed dynamically from top to bottom.

```text
program     -> declaration* eof
declaration -> classdecl | propdecl | fundecl | vardecl | statement
```

### Class Declaration
Defines a class. Class bodies support class variables, methods (`fn`), and property getters (`property`). Multiple inheritance is supported by separating parent classes with commas (`< Parent1, Parent2`). If no superclass is specified, classes implicitly inherit from `Object`.

```text
classdecl   -> "class" identifier ( "<" identifier ( "," identifier )* )? "{" ( vardecl | methoddecl )* "}"
methoddecl  -> ( "fn" | "property" ) fundecl
```
```kyro
class Flyer {
  fn fly(self) { return "flying"; }
}

class Swimmer {
  fn swim(self) { return "swimming"; }
}

// Multiple Inheritance
class Duck < Flyer, Swimmer {}
```

### Function and Property Declarations
Defines a named callable block (`fn`) or a getter property (`property`) that auto-evaluates on access without parentheses.

```text
fundecl     -> identifier "(" parameters? ")" block
propdecl    -> "property" fundecl
parameters  -> parameter ( "," parameter )*
parameter   -> ( identifier | "self" ) ( "=" expression )?
```
```kyro
fn multiply(x, y = 2.0) {
  return x * y;
}

property is_ready() {
  return true;
}

echo is_ready; // Auto-executes getter
```

### Variable Declaration
Declares variables dynamically, supports multi-variable declarations, and binds values using list/dictionary destructuring.

```text
vardecl     -> "var" identifier ( "," identifier )* ( "=" expression ( "," expression )* )? ";"
             | "var" "[" identifier ( "," identifier )* "]" "=" expression ";"
             | "var" "{" identifier ( "," identifier )* "}" "=" expression ";"
```
```kyro
var x = 10.0;
var a, b = 1, 2;
var [first, second] = ["apple", "banana"];
var { name, role } = { "name": "bob", "role": "dev" };
```

---

## Statements

Statements represent execution units that do not evaluate to values.

```text
statement   -> exprstmt | echostmt | block | ifstmt | whilestmt 
             | forstmt | forinstmt | returnstmt | trycatchstmt 
             | throwstmt | breakstmt | continuestmt
```

### Expression Statement
Evaluates an expression and discards the result.
```text
exprstmt    -> expression ";"
```
```kyro
list.push(5.0);
```

### Echo Statement
Evaluates an expression and prints its string representation followed by a newline.
```text
echostmt    -> "echo" expression ";"
```
```kyro
echo "hello world";
```

### Block Statement
Defines a nested lexical scope for its inner declarations.
```text
block       -> "{" declaration* "}"
```
```kyro
{
  var local = "nested";
  echo local;
}
```

### If Statement
Conditional branching execution.
```text
ifstmt      -> "if" "(" expression ")" statement ( "else" statement )?
```
```kyro
if (x > 10.0) {
  echo "greater";
} else {
  echo "less or equal";
}
```

### While Statement
Pre-test loop execution.
```text
whilestmt   -> "while" "(" expression ")" statement
```
```kyro
while (x > 0.0) {
  x = x - 1.0;
}
```

### For Statement
A loop construct containing an initializer, condition, and increment expression.
```text
forstmt     -> "for" "(" ( vardecl | exprstmt | ";" )
                         expression? ";"
                         expression? ")" statement
```
```kyro
for (var i = 0; i < 5.0; i += 1) {
  echo i;
}
```

### For-In Statement
Loops over elements of lists, keys of dictionaries, or custom iterators implementing `__next__`.
```text
forinstmt   -> "for" "(" "var" identifier "in" expression ")" statement
```
```kyro
var list = ["a", "b", "c"];
for (var val in list) {
  echo val;
}
```

### Return Statement
Exits a function call, optionally returning an evaluated value.
```text
returnstmt  -> "return" expression? ";"
```
```kyro
return true;
```

### Try-Catch Statement
Gracefully catches runtime exceptions thrown inside the `try` block.
```text
trycatchstmt -> "try" block "catch" "(" identifier ")" block
```
```kyro
try {
  var value = list[10.0];
} catch (err) {
  echo "failed: " + err.message;
}
```

### Throw Statement
Raises a runtime exception with an evaluated exception object.
```text
throwstmt   -> "throw" expression ";"
```
```kyro
throw ValueError("something went wrong");
```

---

## Expressions

Expressions evaluate to a single runtime value.

```text
expression  -> assignment
```

### Assignment & Swapping
Assigns single or multiple values to variables, instance properties (invoking `__setattribute__`), or subscript indices (invoking `__setitem__`). Supports atomic variable swapping and compound assignment operators (`+=`, `-=`, `*=`, `/=`, `%=`).

```text
assignment  -> target ( "," target )* "=" expression ( "," expression )*
             | target ( "+=" | "-=" | "*=" | "/=" | "%=" ) assignment
             | ternary

target      -> identifier | call "." identifier | call "[" expression "]"
```
```kyro
name = "bob";
a, b = b, a; // Atomic variable swap!
x += 5;      // Compound addition
list[2] = "mutated";
```

### Ternary Operator
Inline conditional expression evaluating to the `then` branch if truthy, otherwise the `else` branch.

```text
ternary     -> logic_or ( "?" expression ":" expression )?
```
```kyro
var status = age >= 18 ? "adult" : "minor";
```

### Logic OR
Evaluates boolean short-circuiting disjunction.
```text
logic_or    -> logic_and ( "or" logic_and )*
```
```kyro
true or false;
```

### Logic AND
Evaluates boolean short-circuiting conjunction.
```text
logic_and   -> bitwise_or ( "and" bitwise_or )*
```
```kyro
is_valid and x > 0.0;
```

### Bitwise OR
Computes bitwise OR on numerical operands (invokes `__or__` on instances).
```text
bitwise_or  -> bitwise_xor ( "|" bitwise_xor )*
```
```kyro
var flags = status | 4.0;
```

### Bitwise XOR
Computes bitwise XOR on numerical operands (invokes `__xor__` on instances).
```text
bitwise_xor -> bitwise_and ( "^" bitwise_and )*
```
```kyro
var difference = mask1 ^ mask2;
```

### Bitwise AND
Computes bitwise AND on numerical operands (invokes `__and__` on instances).
```text
bitwise_and -> equality ( "&" equality )*
```
```kyro
var is_active = status & 1.0;
```

### Equality
Comparisons for absolute equivalence or difference (invokes `__eq__` or `__ne__` on instances).
```text
equality    -> comparison ( ( "!=" | "==" ) comparison )*
```
```kyro
x == y;
"apple" != "banana";
```

### Comparison
Relational comparison operations (invokes `__lt__`, `__le__`, `__gt__`, or `__ge__` on instances).
```text
comparison  -> bitwise_shift ( ( ">" | ">=" | "<" | "<=" ) bitwise_shift )*
```
```kyro
x < 100.0;
```

### Bitwise Shift
Computes bitwise left and right shifts (invokes `__lshift__` or `__rshift__` on instances).
```text
bitwise_shift -> term ( ( "<<" | ">>" ) term )*
```
```kyro
var shifted = value << 2.0;
```

### Term
Addition and subtraction (invokes `__add__` or `__sub__` on instances).
```text
term        -> factor ( ( "-" | "+" ) factor )*
```
```kyro
var sum = x + y;
```

### Factor
Multiplication, division, and modulo calculations (invokes `__mul__`, `__div__`, or `__mod__` on instances).
```text
factor      -> unary ( ( "/" | "*" | "%" ) unary )*
```
```kyro
var product = x * y;
var rem = x % y;
```

### Unary
Logical negation, arithmetic negation (`__neg__`), and bitwise invert (`__invert__`).
```text
unary       -> ( "!" | "-" | "~" ) unary | call
```
```kyro
!is_ready;
-5.0;
~mask;
```

### Call & Subscript Slicing
Function calls, class instantiations, property gets (`__getattribute__`), subscript indexing (`__getitem__`), and bracket slicing (`[start:end:step]`).

```text
call            -> primary ( "(" arguments? ")" | "." identifier | "[" subscript_index "]" )*
subscript_index -> expression | slice
slice           -> expression? ":" expression? ( ":" expression? )?
arguments       -> argument ( "," argument )*
argument        -> expression | identifier "=" expression
```
```kyro
math.square(x);
list[1:4:2]; // Slicing
str[::-1];   // Reverse string
```

### Primary
Literals, groupings, identifiers, self/super accesses, collection literals, list comprehensions, and anonymous functions.

```text
primary     -> NUMBER | STRING | RAW_STRING | "true" | "false" | "nil" | "self" | identifier
             | "super" "." identifier
             | "(" expression ")"
             | listliteral | dictliteral
             | lambda
```

### List Literal & List Comprehension
Constructs a list object or evaluates a list comprehension with optional conditional guards.

```text
listliteral -> "[" expression "for" "var" identifier "in" expression ( "if" expression )? "]"
             | "[" ( expression ( "," expression )* )? "]"
```
```kyro
var fruits = ["apple", "banana"];
var evens = [x * 2 for var x in range(0, 10) if x % 2 == 0];
```

### Dictionary Literal
Constructs a key-value dictionary object.
```text
dictliteral -> "{" ( expression ":" expression ( "," expression ":" expression )* )? "}"
```
```kyro
var user = { "name": "bob", "role": "dev" };
```

---

## String Literals & Interpolation

Kyro evaluates dynamic format strings at scan-time via inline `${expr}` interpolation. Multi-line raw strings are created using triple-quotes `""" ... """`.

```text
string      -> '"""' char* '"""'
             | '"' ( char* | "${" expression "}" )* '"'
```
```kyro
var label = "progress";
var percent = 50.0;
echo "${label}: ${percent}%";

var query = """
SELECT * FROM users;
""";
```
