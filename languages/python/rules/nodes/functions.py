import ast
from checks.common import own_nodes


def body_without_docstring(body):
    first = body[0] if body else None
    is_docstring = (
        isinstance(first, ast.Expr)
        and isinstance(first.value, ast.Constant)
        and isinstance(first.value.value, str)
    )
    return body[1:] if is_docstring else body


def is_generator(function):
    return any(
        isinstance(node, (ast.Yield, ast.YieldFrom)) for node in own_nodes(function)
    )
