(class_declaration
  "class" @context
  name: (identifier) @name) @item

(function_declaration
  "async"? @context
  "fn" @context
  name: (identifier) @name) @item

(property_declaration
  "property" @context
  name: (identifier) @name) @item

(source_file
  (variable_declaration
    "var" @context
    name: (identifier) @name) @item)
