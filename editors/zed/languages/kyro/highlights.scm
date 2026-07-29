(comment) @comment
(string) @string
(number) @number

[
  "class"
  "function"
  "var"
  "if"
  "else"
  "while"
  "for"
  "return"
  "try"
  "catch"
  "throw"
  "break"
  "continue"
] @keyword

(identifier) @variable
(property_identifier) @property
(call_expression function: (identifier) @function)
