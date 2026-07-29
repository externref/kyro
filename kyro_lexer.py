from pygments.lexer import RegexLexer, words
from pygments.token import (Comment, Keyword, Name, Number, Operator, String,
                            Text)


class KyroLexer(RegexLexer):
    name = "kyro"
    aliases = ["kyro"]
    filenames = ["*.kyro", ".ky"]

    tokens = {
        "root": [
            (r"\s+", Text),
            (r"//.*", Comment.Single),
            (r"/\*[\s\S]*?\*/", Comment.Multiline),
            # Highlight keywords strictly
            (
                words(
                    (
                        "var",
                        "fn",
                        "class",
                        "use",
                        "if",
                        "else",
                        "for",
                        "in",
                        "while",
                        "echo",
                        "return",
                        "super",
                        "self",
                        "true",
                        "false",
                        "nil",
                        "try",
                        "catch",
                        "throw",
                        "break",
                        "continue",
                        "property",
                    ),
                    prefix=r"\b",
                    suffix=r"\b",
                ),
                Keyword,
            ),
            # Highlight built-in exception and standard library classes strictly
            (
                words(
                    (
                        "Exception",
                        "ValueError",
                        "AttributeError",
                        "TypeError",
                        "IndexError",
                        "List",
                        "Dict",
                        "Number",
                        "String",
                        "Bool",
                        "Nil",
                        "Callable",
                        "Class",
                        "Any",
                        "Object",
                    ),
                    prefix=r"\b",
                    suffix=r"\b",
                ),
                Name.Class,
            ),
            # Backslash-aware string literals to correctly support escaped quotes
            (r'"([^"\\]|\\.)*"', String),
            (r"\'([^\'\\]|\\.)*\'", String),
            (r"\b\d+(\.\d+)?\b", Number),
            (r"[a-zA-Z_][a-zA-Z0-9_]*", Name),
            # Match Arrow operator first to prevent splitting on character classes
            (r"->", Operator),
            (r"[-+*/%=<>!&|^~]+", Operator),
            (r"[{}()\[\]:;,.]", Text),
        ]
    }
