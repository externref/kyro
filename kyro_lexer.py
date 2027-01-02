from pygments.lexer import RegexLexer, bygroups, include, words
from pygments.token import Comment, Keyword, Name, Number, Operator, Punctuation, String, Text

__all__ = ["KyroLexer"]


class KyroLexer(RegexLexer):
    name = "kyro"
    aliases = ["kyro"]
    filenames = ["*.kyro", "*.ky"]

    tokens = {
        "root": [
            (r'"""[\s\S]*?"""', String),
            (r'"', String, "string"),
            include("code"),
            (r"[{}]", Punctuation),
        ],
        "string": [
            (r'\\[ntr\\"]', String.Escape),
            (r"\$\{", Punctuation, "interpolation"),
            (r'"', String, "#pop"),
            (r'[^"\\$]+', String),
            (r"[\\$]", String),
        ],
        "interpolation": [
            (r"\}", Punctuation, "#pop"),
            (r"\{", Punctuation, "#push"),
            (r'\\"', String.Escape),
            (r'(?=")', Text, "#pop"),
            include("code"),
        ],
        "code": [
            (r"\s+", Text),
            (r"//.*", Comment.Single),
            (r"/\*[\s\S]*?\*/", Comment.Multiline),
            (
                r"(\.)(\s*)([a-zA-Z_]\w*)(?=\s*\()",
                bygroups(Punctuation, Text, Name.Function),
            ),
            (r"(\.)(\s*)([A-Z]\w*)", bygroups(Punctuation, Text, Name.Class)),
            (r"(\.)(\s*)([a-z_]\w*)", bygroups(Punctuation, Text, Name.Other)),
            (r"(class)(\s+)([a-zA-Z_]\w*)", bygroups(Keyword, Text, Name.Class)),
            (
                r"(fn|property)(\s+)([a-zA-Z_]\w*)",
                bygroups(Keyword, Text, Name.Function),
            ),
            (words(("true", "false", "nil"), prefix=r"\b", suffix=r"\b"), Keyword.Constant),
            (words(("self", "super"), prefix=r"\b", suffix=r"\b"), Name.Builtin.Pseudo),
            (words(("and", "or"), prefix=r"\b", suffix=r"\b"), Operator.Word),
            (
                words(
                    (
                        "var",
                        "fn",
                        "class",
                        "property",
                        "async",
                        "await",
                        "if",
                        "else",
                        "for",
                        "in",
                        "while",
                        "echo",
                        "return",
                        "try",
                        "catch",
                        "throw",
                        "break",
                        "continue",
                    ),
                    prefix=r"\b",
                    suffix=r"\b",
                ),
                Keyword,
            ),
            (r"0[xX][0-9a-fA-F]+n?", Number.Hex),
            (r"\d+n\b", Number.Integer.Long),
            (r"\d+(\.\d+)?", Number),
            (r"[A-Z]\w*", Name.Class),
            (r"[a-z_]\w*(?=\s*\()", Name.Function),
            (r"[a-z_]\w*", Name.Other),
            (r"[-+*/%=<>!&|^~?]+", Operator),
            (r"[()\[\]:;,.]", Punctuation),
        ],
    }
