"""Every call of a python block of DATA-SCIENTISTS.md is a call the Hello Worlds make (DS).

The call is compared, not the line: `assert`, the comparison after it and the assigned names before it are taken off,
and a run's name (`f"iris-answers-{run}"`, `names["har-days"]`) reads as the name it stands for. The reference block
(`rl.trail("my-eval")`) belongs to no script: it must compile, and every name it takes from the SDK must import.

    python -m pytest test_ds_page_calls.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import ast
import builtins
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
PAGE = (HERE.parent / "docs" / "DATA-SCIENTISTS.md").read_text(encoding="utf-8")
SCRIPTS = ("hello_dts_iris.py", "hello_dts_har.py", "examples/your_turn.py")
BLOCKS = re.findall(r"```python\n(.*?)```", PAGE, re.S)


class _RunNames(ast.NodeTransformer):
    """`f"iris-answers-{run}"` reads as "iris-answers"; `names["har-days"]` as "har-days"."""

    def visit_JoinedStr(self, node):
        text = "".join(v.value for v in node.values if isinstance(v, ast.Constant)).rstrip("-")
        return ast.copy_location(ast.Constant(text), node)

    def visit_Subscript(self, node):
        self.generic_visit(node)
        if isinstance(node.value, ast.Name) and node.value.id == "names" and isinstance(node.slice, ast.Constant):
            return ast.copy_location(ast.Constant(node.slice.value), node)
        return node


def _normal(node):
    return ast.unparse(_RunNames().visit(node))


def _calls(tree):
    """What each statement does: its value, without `assert`, the comparison after it or the names it assigns."""
    for st in ast.walk(tree):
        value = st.test if isinstance(st, ast.Assert) else st.value if isinstance(st, (ast.Expr, ast.Assign)) else None
        if value is None:
            continue
        if isinstance(value, ast.Compare):
            value = value.left
        yield value


def _script_expressions():
    seen = set()
    for name in SCRIPTS:
        for node in ast.walk(ast.parse((HERE / name).read_text(encoding="utf-8"))):
            if isinstance(node, ast.expr):
                seen.add(_normal(node))
    return seen


def test_every_call_of_the_page_is_a_call_of_the_hello_worlds():
    known = _script_expressions()
    absent = [_normal(v) for b in BLOCKS if '"my-eval"' not in b for v in _calls(ast.parse(b))]
    absent = [c for c in absent if c not in known]
    assert absent == [], "\n".join(absent)


def test_the_reference_block_compiles_and_names_only_public_words():
    (block,) = [b for b in BLOCKS if '"my-eval"' in b]
    tree = ast.parse(compile(block, "DATA-SCIENTISTS.md", "exec", ast.PyCF_ONLY_AST))
    stored = {n.id for n in ast.walk(tree) if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store)}
    free = {n.id for n in ast.walk(tree) if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load)} - stored
    sdk = sorted(n for n in free if n[:1].isupper())
    assert sdk, "the block takes nothing from the SDK"
    exec(f"from risen_learning import {', '.join(sdk)}", {})                       # a real import of the names
    assert not [n for n in free - set(sdk) if hasattr(builtins, n) is False and len(n) > 7], free  # placeholders stay short
    words = {c.func.attr for c in ast.walk(tree) if isinstance(c, ast.Call) and isinstance(c.func, ast.Attribute)
             and isinstance(c.func.value, ast.Name) and c.func.value.id == "trail"}
    from risen_learning.trail import Trail
    assert words and all(callable(getattr(Trail, w, None)) for w in words), words
