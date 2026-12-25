import ast
import operator

from checks.common import dotted_name
from concurrency.bounds import callee_name
from concurrency.remote import remote_of

MOST_AT_ONCE = 100
MAX_DEPTH = 6
MAX_EXPONENT = 64
OPERATORS = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.FloorDiv: operator.floordiv,
    ast.Pow: operator.pow,
    ast.LShift: operator.lshift,
}
ENDLESS = {"maxsize", "inf"}
NOT_EVALUATED = [float("inf")]


def declared_elsewhere(node, context):
    dotted = dotted_name(node, context.aliases) or ""
    located = context.project.locate(dotted)
    target = context.project.contexts.get(located[0]) if located else None
    if target is None or target is context or located[1] != dotted.split(".")[-1]:
        return [], None
    return assigned(target.tree.body, located[1]), target


def assigned(statements, name):
    return [
        statement.value
        for statement in statements
        if isinstance(statement, (ast.Assign, ast.AnnAssign))
        and statement.value is not None
        and any(
            names(t, name)
            for t in getattr(statement, "targets", None) or [statement.target]
        )
    ]


def names(target, name):
    return getattr(target, "id", getattr(target, "attr", None)) == name


def bindings(node, context):
    if isinstance(node, ast.Name):
        values = remote_of(context).names.get(node.id, [])
        if values:
            return [v for v in values if not isinstance(v, tuple)], context
    else:
        owners = [c.body for c in ast.walk(context.tree) if isinstance(c, ast.ClassDef)]
        values = [v for body in owners for v in assigned(body, node.attr)]
        if values:
            return values, context
    return declared_elsewhere(node, context)


def computed(node, context, depth):
    sides = [candidates(side, context, depth + 1) for side in (node.left, node.right)]
    apply = OPERATORS.get(type(node.op))
    if apply is None or not all(sides):
        return NOT_EVALUATED
    results = []
    for left in sides[0]:
        for right in sides[1]:
            huge = isinstance(node.op, (ast.Pow, ast.LShift)) and right > MAX_EXPONENT
            if huge or (right == 0 and isinstance(node.op, ast.FloorDiv)):
                return NOT_EVALUATED
            results.append(apply(left, right))
    return results


def candidates(node, context, depth=0):
    if depth > MAX_DEPTH or isinstance(node, ast.UnaryOp):
        return NOT_EVALUATED
    if isinstance(node, ast.Constant):
        return [node.value] if type(node.value) in (int, float) else None
    if isinstance(node, ast.BinOp):
        return computed(node, context, depth)
    if isinstance(node, ast.Call):
        return NOT_EVALUATED if callee_name(node) == "float" else None
    if not isinstance(node, (ast.Name, ast.Attribute)):
        return None
    if (dotted_name(node, context.aliases) or "").split(".")[-1] in ENDLESS:
        return NOT_EVALUATED
    values, home = bindings(node, context)
    found = [candidates(value, home, depth + 1) for value in values]
    readable = [number for numbers in found if numbers for number in numbers]
    return readable or None


def allows(limit, context, most):
    if any(callee_name(n) == "len" for n in ast.walk(limit) if isinstance(n, ast.Call)):
        return False
    numbers = candidates(limit, context)
    return numbers is None or all(1 < number <= most for number in numbers)
