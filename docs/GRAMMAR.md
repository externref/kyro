# Kyro Grammar Reference

This document defines the formal syntactic grammar of the Kyro language using a modified context-free BNF (Backus-Naur Form) notation, accompanied by practical code examples.

---

## Lexical Tokens and Keywords

Kyro keywords are reserved and cannot be used as identifiers.

```text
keyword     -> "and" | "class" | "else" | "false" | "fn" | "for" 
             | "if" | "in" | "nil" | "or" | "echo" | "return" 
             | "super" | "self" | "true" | "var" | "while" 
             | "try" | "catch" | "throw" | "break" | "continue"

symbol      -> "(" | ")" | "{" | "}" | "[" | "]" | ":" | "," 
             | "." | "-" | "+" | ";" | "/" | "*" | "%" | "!" 
             | "!=" | "=" | "==" | "<" | "<=" | ">" | ">=" | "&" 
             | "|" | "^" | "~" | "<<" | ">>" | "->"
```

---

## Type Signatures

Type signatures are strictly annotated for variables, parameters, and return bounds.

```text
typesign    -> single_type ( "|" single_type )*
single_type -> identifier ( "<" typesign ( "," typesign )* ">" )?
```

---

## Program and Declarations

A Kyro program is a sequence of declarations executed from top to bottom.

```text
program     -> declaration* eof
declaration -> classdecl | fundecl | vardecl | statement
```

### Class Declaration
Defines a class. Class bodies strictly support static class variables and methods prefixed with `fn`. Subclassing is represented using `<`.
```text
classdecl   -> "class" identifier ( "<" identifier )? "{" ( vardecl | "fn" fundecl )* "}"
```
```kyro
class Pastry {
  // Strict attribute declarations required for instance fields
  var flavour: String;

  fn __init__(self, flavour: String) {
    self.flavour = flavour;
  }
}

class Doughnut < Pastry {}
```

### Function Declaration
Defines a named block of code that can accept typed parameters and optionally declare return data types using the arrow (`->`) operator.
```text
fundecl     -> identifier "(" parameters? ")" ( "->" typesign )? block
parameters  -> parameter ( "," parameter )*
parameter   -> ( identifier | "self" ) ( ":" typesign )? ( "=" expression )?
```
```kyro
fn multiply(x: Number, y: Number = 2.0) -> Number {
  return x * y;
}
```

### Variable Declaration
Declares a strictly typed variable (with mandatory `: Type` signature) or binds values using sequence destructuring.
```text
vardecl     -> "var" identifier ":" typesign ( "=" expression )? ";"
             | "var" "[" identifier ( "," identifier )* "]" "=" expression ";"
             | "var" "{" identifier ( "," identifier )* "}" "=" expression ";"
```
```kyro
var x: Number = 10.0;
var [first, second]: Any = ["apple", "banana"];
var { name, role }: Any = { "name": "bob", "role": "dev" };
```

---

## Statements

Statements represent actions that do not produce values.

```text
statement   -> exprstmt | echostmt | block | ifstmt | whilestmt 
             | forstmt | forinstmt | returnstmt | trycatchstmt 
             | throwstmt
```

### Expression Statement
Evaluates an expression and discards the result.
```text
exprstmt    -> expression ";"
```
```kyro
math.square(5.0);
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
  var local: String = "nested";
  echo local;
}
```

### If Statement
Conditional execution.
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
A loop construct containing a strictly typed initializer, condition, and increment expression.
```text
forstmt     -> "for" "(" ( vardecl | exprstmt | ";" )
                         expression? ";"
                         expression? ")" statement
```
```kyro
for (var i: Number = 0; i < 5.0; i = i + 1.0) {
  echo i;
}
```

### For-In Statement
Loops over elements of lists, keys of dictionaries, or custom iterators. The iteration variable requires a type annotation.
```text
forinstmt   -> "for" "(" "var" identifier ":" typesign "in" expression ")" statement
```
```kyro
var list: List<String> = ["a", "b", "c"];
for (var val: String in list) {
  print(val);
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
  var value: Any = list[10.0];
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

### Assignment
Assigns a value to a strictly declared variable, a defined instance property, or a subscript collection index.
```text
assignment  -> ( call "." )? identifier "=" assignment
             | call "[" expression "]" "=" assignment
             | logic_or
```
```kyro
name = "bob";
instance.field = 42.0;
list[2.0] = "mutated";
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
Computes bitwise OR on numerical operands.
```text
bitwise_or  -> bitwise_xor ( "|" bitwise_xor )*
```
```kyro
var flags: Number = status | 4.0;
```

### Bitwise XOR
Computes bitwise XOR on numerical operands.
```text
bitwise_xor -> bitwise_and ( "^" bitwise_and )*
```
```kyro
var difference: Number = mask1 ^ mask2;
```

### Bitwise AND
Computes bitwise AND on numerical operands.
```text
bitwise_and -> equality ( "&" equality )*
```
```kyro
var is_active: Number = status & 1.0;
```

### Equality
Comparisons for absolute equivalence or difference.
```text
equality    -> comparison ( ( "!=" | "==" ) comparison )*
```
```kyro
x == y;
"apple" != "banana";
```

### Comparison
Relational comparison operations.
```text
comparison  -> bitwise_shift ( ( ">" | ">=" | "<" | "<=" ) bitwise_shift )*
```
```kyro
x < 100.0;
```

### Bitwise Shift
Computes arithmetic left and right bitwise shifts.
```text
bitwise_shift -> term ( ( "<<" | ">>" ) term )*
```
```kyro
var shifted: Number = value << 2.0;
```

### Term
Addition and subtraction.
```text
term        -> factor ( ( "-" | "+" ) factor )*
```
```kyro
var sum: Number = x + y;
```

### Factor
Multiplication, division, and modulo calculations.
```text
factor      -> unary ( ( "/" | "*" | "%" ) unary )*
```
```kyro
var product: Number = x * y;
var rem: Number = x % y;
```

### Unary
Logical negation, arithmetic inversion, and bitwise tilde negation.
```text
unary       -> ( "!" | "-" | "~" ) unary | call
```
```kyro
!is_ready;
-5.0;
~mask;
```

### Call
Function calls, class instantiations, property gets, and subscript indexing accesses.
```text
call        -> primary ( "(" arguments? ")" | "." identifier | "[" expression "]" )*
arguments   -> argument ( "," argument )*
argument    -> expression | identifier "=" expression
```
```kyro
math.square(x);
json.dumps(config, indent = 4.0);
list[0.0];
```

### Primary
Base literals, parenthesized groupings, namespaces, structured collections, and anonymous lambdas.
```text
primary     -> NUMBER | STRING | "true" | "false" | "nil" | "self" | identifier
             | "super" "." identifier
             | "(" expression ")"
             | listliteral | dictliteral
             | lambda
```
```kyro
true;
self.field;
super.method();
(x + y);
```

### Anonymous Function (Lambda)
Declares an inline typed closure expression.
```text
lambda      -> "fn" "(" parameters? ")" ( "->" typesign )? block
```
```kyro
var double: Callable = fn(x: Number) -> Number { return x * 2.0; };
```

### List Literal
Constructs a list object with optional initial elements.
```text
listliteral -> "[" ( expression ( "," expression )* )? "]"
```
```kyro
var fruits: List<String> = ["apple", "banana"];
```

### Dictionary Literal
Constructs a key-value dictionary object with optional initial key-value mappings.
```text
dictliteral -> "{" ( expression ":" expression ( "," expression ":" expression )* )? "}"
```
```kyro
var user: Dict<String, String> = { "name": "bob", "role": "dev" };
```

---

## String Interpolation Syntax

Kyro evaluates dynamic format strings at compile-time by parsing nested braces.

```text
string      -> '"' ( char* | "${" expression "}" )* '"'
```
```kyro
var label: String = "progress";
var percent: Number = 50.0;

// compiled at parse-time as a single format tree
echo "${label}: ${percent}%"; // progress: 50%
```