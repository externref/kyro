const PREC = {
  assignment: 1,
  pipeline: 2,
  ternary: 3,
  or: 4,
  and: 5,
  bitwise_or: 6,
  bitwise_xor: 7,
  bitwise_and: 8,
  equality: 9,
  comparison: 10,
  shift: 11,
  term: 12,
  factor: 13,
  unary: 14,
  call: 15,
};

const comma_separated = (rule) => seq(rule, repeat(seq(",", rule)));
const list_of = (rule) => optional(seq(comma_separated(rule), optional(",")));

module.exports = grammar({
  name: "kyro",

  extras: ($) => [/\s/, $.comment],

  word: ($) => $.identifier,

  supertypes: ($) => [$.statement, $.expression],

  rules: {
    source_file: ($) => repeat($.statement),

    statement: ($) =>
      choice(
        $.class_declaration,
        $.function_declaration,
        $.property_declaration,
        $.variable_declaration,
        $.echo_statement,
        $.if_statement,
        $.while_statement,
        $.for_statement,
        $.for_in_statement,
        $.return_statement,
        $.try_statement,
        $.throw_statement,
        $.break_statement,
        $.continue_statement,
        $.block,
        $.expression_statement,
      ),

    block: ($) => prec(1, seq("{", repeat($.statement), "}")),

    class_declaration: ($) =>
      seq(
        "class",
        field("name", $.identifier),
        optional($.superclasses),
        field("body", $.class_body),
      ),

    superclasses: ($) => seq("<", comma_separated(choice($.identifier, $.superclass_member))),

    superclass_member: ($) =>
      seq($.identifier, repeat1(seq(".", field("property", $.identifier)))),

    class_body: ($) =>
      seq(
        "{",
        optional(seq(choice($.string, $.raw_string), ";")),
        repeat(
          choice(
            $.variable_declaration,
            $.function_declaration,
            $.property_declaration,
          ),
        ),
        "}",
      ),

    function_declaration: ($) =>
      seq(
        optional("async"),
        "fn",
        field("name", $.identifier),
        field("parameters", $.parameters),
        field("body", $.block),
        optional($._decorators),
      ),

    property_declaration: ($) =>
      seq(
        "property",
        field("name", $.identifier),
        field("parameters", $.parameters),
        field("body", $.block),
        optional($._decorators),
      ),

    _decorators: ($) => prec.right(seq(repeat1($.decorator), optional(";"))),

    decorator: ($) => prec.right(PREC.pipeline, seq("|>", $._value)),

    parameters: ($) => seq("(", list_of($.parameter), ")"),

    parameter: ($) =>
      seq(
        field("name", choice($.identifier, $.self)),
        optional(seq("=", field("default", $.expression))),
      ),

    variable_declaration: ($) =>
      seq(
        "var",
        choice(
          seq(
            comma_separated(field("name", $.identifier)),
            optional(seq("=", comma_separated(field("value", $.expression)))),
          ),
          seq(
            field("pattern", choice($.list_pattern, $.dictionary_pattern)),
            "=",
            field("value", $.expression),
          ),
        ),
        ";",
      ),

    list_pattern: ($) => seq("[", comma_separated($.identifier), "]"),
    dictionary_pattern: ($) => seq("{", comma_separated($.identifier), "}"),

    echo_statement: ($) => seq("echo", $.expression, ";"),

    if_statement: ($) =>
      prec.right(
        seq(
          "if",
          "(",
          field("condition", $.expression),
          ")",
          field("consequence", $.statement),
          optional(seq("else", field("alternative", $.statement))),
        ),
      ),

    while_statement: ($) =>
      seq(
        "while",
        "(",
        field("condition", $.expression),
        ")",
        field("body", $.statement),
      ),

    for_statement: ($) =>
      seq(
        "for",
        "(",
        choice($.variable_declaration, $.expression_statement, ";"),
        optional(field("condition", $.expression)),
        ";",
        optional(field("update", choice($.expression, $.multiple_assignment))),
        ")",
        field("body", $.statement),
      ),

    for_in_statement: ($) =>
      seq(
        "for",
        "(",
        "var",
        field("name", $.identifier),
        "in",
        field("collection", $.expression),
        ")",
        field("body", $.statement),
      ),

    return_statement: ($) => seq("return", optional($.expression), ";"),

    try_statement: ($) =>
      seq(
        "try",
        $.block,
        "catch",
        "(",
        field("error", $.identifier),
        ")",
        $.block,
      ),

    throw_statement: ($) => seq("throw", $.expression, ";"),
    break_statement: (_) => seq("break", ";"),
    continue_statement: (_) => seq("continue", ";"),

    expression_statement: ($) =>
      seq(choice($.expression, $.multiple_assignment), ";"),

    multiple_assignment: ($) =>
      seq(
        $._target,
        repeat1(seq(",", $._target)),
        "=",
        comma_separated($.expression),
      ),

    expression: ($) => choice($.assignment, $._value),

    assignment: ($) =>
      prec.right(
        PREC.assignment,
        seq(
          field("left", $._target),
          field("operator", choice("=", "+=", "-=", "*=", "/=", "%=")),
          field("right", $.expression),
        ),
      ),

    _target: ($) => choice($.identifier, $.member, $.subscript),

    _value: ($) =>
      choice(
        $.pipeline,
        $.ternary,
        $.binary,
        $.unary,
        $.call,
        $.member,
        $.subscript,
        $.lambda,
        $.list,
        $.list_comprehension,
        $.dictionary,
        $.parenthesized,
        $.string,
        alias($._escaped_string, $.string),
        $.raw_string,
        $.number,
        $.true,
        $.false,
        $.nil,
        $.self,
        $.identifier,
      ),

    pipeline: ($) =>
      prec.left(
        PREC.pipeline,
        seq(field("value", $._value), "|>", field("function", $._value)),
      ),

    ternary: ($) =>
      prec.right(
        PREC.ternary,
        seq(
          field("condition", $._value),
          "?",
          field("consequence", $.expression),
          ":",
          field("alternative", $.expression),
        ),
      ),

    binary: ($) =>
      choice(
        ...[
          [PREC.or, "or"],
          [PREC.and, "and"],
          [PREC.bitwise_or, "|"],
          [PREC.bitwise_xor, "^"],
          [PREC.bitwise_and, "&"],
          [PREC.equality, choice("==", "!=")],
          [PREC.comparison, choice("<", "<=", ">", ">=")],
          [PREC.shift, choice("<<", ">>")],
          [PREC.term, choice("+", "-")],
          [PREC.factor, choice("*", "/", "%")],
        ].map(([precedence, operator]) =>
          prec.left(
            precedence,
            seq(
              field("left", $._value),
              field("operator", operator),
              field("right", $._value),
            ),
          ),
        ),
      ),

    unary: ($) =>
      prec.right(
        PREC.unary,
        seq(field("operator", choice("!", "-", "~", "await")), $._value),
      ),

    call: ($) =>
      prec.left(
        PREC.call,
        seq(field("function", $._value), field("arguments", $.arguments)),
      ),

    arguments: ($) =>
      seq("(", list_of(choice($._value, $.keyword_argument)), ")"),

    keyword_argument: ($) =>
      seq(field("name", $.identifier), "=", field("value", $._value)),

    member: ($) =>
      prec.left(
        PREC.call,
        seq(
          field("object", choice($._value, $.super)),
          ".",
          field("property", $.identifier),
        ),
      ),

    subscript: ($) =>
      prec.left(
        PREC.call,
        seq(
          field("object", $._value),
          "[",
          field("index", choice($._value, $.slice)),
          "]",
        ),
      ),

    slice: ($) =>
      seq(
        optional($._value),
        ":",
        optional($._value),
        optional(seq(":", optional($._value))),
      ),

    lambda: ($) =>
      seq(
        optional("async"),
        "fn",
        field("parameters", $.parameters),
        field("body", $.block),
      ),

    list: ($) => seq("[", list_of($._value), "]"),

    list_comprehension: ($) =>
      seq(
        "[",
        field("element", $._value),
        "for",
        "var",
        field("name", $.identifier),
        "in",
        field("collection", $._value),
        optional(seq("if", field("condition", $._value))),
        "]",
      ),

    dictionary: ($) => seq("{", list_of($.pair), "}"),

    pair: ($) => seq(field("key", $._value), ":", field("value", $._value)),

    parenthesized: ($) => seq("(", $.expression, ")"),

    string: ($) =>
      seq(
        '"',
        repeat(
          choice(
            alias(token.immediate(prec(1, /[^"\\$]+/)), $.string_content),
            alias(token.immediate(prec(1, "$")), $.string_content),
            $.escape_sequence,
            $.interpolation,
          ),
        ),
        token.immediate('"'),
      ),

    raw_string: ($) =>
      seq(
        '"""',
        repeat(
          choice(
            alias(token.immediate(prec(1, /[^"$]+/)), $.string_content),
            alias(token.immediate(prec(1, /["$]/)), $.string_content),
            $.interpolation,
          ),
        ),
        token.immediate(prec(2, '"""')),
      ),

    escape_sequence: (_) => token.immediate(prec(1, /\\[\s\S]/)),

    interpolation: ($) =>
      seq(
        token.immediate(prec(2, "${")),
        $.expression,
        "}",
      ),

    _escaped_string: ($) =>
      seq('\\"', alias(/[^"\\}]*/, $.string_content), '\\"'),

    self: (_) => "self",
    super: (_) => "super",
    true: (_) => "true",
    false: (_) => "false",
    nil: (_) => "nil",

    number: (_) => token(choice(/0[xX][0-9a-fA-F]*/, /\d+(\.\d+)?/)),

    identifier: (_) => /[A-Za-z_][A-Za-z0-9_]*/,

    comment: (_) => token(seq("//", /[^\n]*/)),
  },
});
