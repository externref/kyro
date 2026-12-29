import html
import os
import re
import sys

from pygments.lexers import LEXERS

sys.path.append(os.path.abspath(os.path.dirname(__file__)))
from kyro_lexer import KyroLexer

LEXERS["KyroLexer"] = (
    "kyro_lexer",
    KyroLexer.name,
    tuple(KyroLexer.aliases),
    tuple(KyroLexer.filenames),
    (),
)

SIGNATURE = re.compile(
    r'(<h[2-4] id="[^"]*">(?:(?!</h).)*</h[2-4]>\s*)<div class="codehilite">'
    r"(?=<pre><span></span><code>((?:(?!</code>).)*)</code>)",
    re.DOTALL,
)
FIELDS = re.compile(r"<ul>(?=\s*<li>(?:<p>)?<strong>(?:Parameters|Returns):)")


def mark_signature(match):
    heading, code = (html.unescape(re.sub(r"<[^>]+>", "", part)) for part in match.groups())
    names = re.findall(r"\w+", heading)
    called = re.match(r"\s*(?:async\s+)?(?:fn\s+)?(?:\w+\.)*(\w+)\(", code)
    if called and called[1] in names and ";" not in code:
        return match[1] + '<div class="codehilite signature">'
    return match[0]


def on_page_content(content, **_):
    return FIELDS.sub('<ul class="fields">', SIGNATURE.sub(mark_signature, content))
