(identifier) @variable

((identifier) @constant
  (#match? @constant "^_*[A-Z][A-Z0-9_]+$"))

((identifier) @type
  (#match? @type "^[A-Z][A-Za-z0-9]*[a-z][A-Za-z0-9]*$"))

((identifier) @variable.special
  (#eq? @variable.special "__name__"))

(member property: (identifier) @property)
(pair key: (string) @property)
(keyword_argument name: (identifier) @variable.parameter)
(parameter name: (identifier) @variable.parameter)

(call function: (identifier) @function)
(call function: (member property: (identifier) @function.method))
(pipeline function: (identifier) @function)
(pipeline function: (member property: (identifier) @function.method))
(decorator (identifier) @function)
(decorator (member property: (identifier) @function.method))

((call function: (identifier) @type)
  (#match? @type "^[A-Z][A-Za-z0-9]*[a-z][A-Za-z0-9]*$"))

((call function: (identifier) @function.builtin)
  (#any-of? @function.builtin "dir" "id" "is_instance" "range" "type_of" "use"))

(function_declaration name: (identifier) @function)
(property_declaration name: (identifier) @property)
(class_body (function_declaration name: (identifier) @function.method))
((class_body (function_declaration name: (identifier) @constructor))
  (#eq? @constructor "__init__"))

(class_declaration name: (identifier) @type)
(superclasses (identifier) @type)
(superclass_member property: (identifier) @type)

[
  (self)
  (super)
] @variable.special

(comment) @comment
[
  (string)
  (raw_string)
] @string
(escape_sequence) @string.escape
(interpolation
  "${" @punctuation.special
  "}" @punctuation.special)
(number) @number
[
  (true)
  (false)
] @boolean
(nil) @constant.builtin

[
  "async"
  "await"
  "break"
  "catch"
  "class"
  "continue"
  "echo"
  "else"
  "fn"
  "for"
  "if"
  "in"
  "property"
  "return"
  "throw"
  "try"
  "var"
  "while"
  "and"
  "or"
] @keyword

[
  "+"
  "-"
  "*"
  "/"
  "%"
  "="
  "+="
  "-="
  "*="
  "/="
  "%="
  "=="
  "!="
  "<"
  "<="
  ">"
  ">="
  "!"
  "~"
  "&"
  "|"
  "^"
  "<<"
  ">>"
  "|>"
  "?"
] @operator

(ternary ":" @operator)

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ","
  ";"
  "."
] @punctuation.delimiter

(pair ":" @punctuation.delimiter)
(slice ":" @punctuation.delimiter)
