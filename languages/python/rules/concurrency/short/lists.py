import ast
import operator

from checks.common import dotted_name
from concurrency.bounds import VIEWS, WRAPPERS, callee_name
from concurrency.remote import remote_of

MOST_AT_ONCE = 100
MAX_DEPTH = 6
OPERATORS = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.FloorDiv: operator.floordiv,
}
EXITS = (ast.Return, ast.Raise)
FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)
LOOPS = (ast.For, ast.AsyncFor)
GROWING = {"append", "extend", "insert", "add", "update"}
LITERALS = (ast.List, ast.Tuple, ast.Set, ast.Dict)


def listed(node):
    while True:
        if isinstance(node, ast.Call) and callee_name(node) in WRAPPERS and node.args:
            node = node.args[0]
        elif isinstance(node, ast.Call) and callee_name(node) in VIEWS:
            if not isinstance(node.func, ast.Attribute):
                return node
            node = node.func.value
        else:
            return node


def is_fixed_tuple(annotation, context):
    if isinstance(annotation, ast.Constant) and isinstance(annotation.value, str):
        try:
            annotation = ast.parse(annotation.value, mode="eval").body
        except SyntaxError:
            return False
    if not isinstance(annotation, ast.Subscript):
        return False
    name = dotted_name(annotation.value, context.aliases) or ""
    if name.split(".")[-1] not in {"tuple", "Tuple"}:
        return False
    inner = annotation.slice
    elements = inner.elts if isinstance(inner, ast.Tuple) else [inner]
    return not any(
        isinstance(e, ast.Constant) and e.value is Ellipsis
        or isinstance(e, ast.Starred)
        for e in elements
    )


def surrounding(node, context):
    while id(node) in context.parents:
        node = context.parents[id(node)]
        yield node


def is_tuple_parameter(node, context):
    if not isinstance(node, ast.Name):
        return False
    for holder in surrounding(node, context):
        if isinstance(holder, (ast.FunctionDef, ast.AsyncFunctionDef)):
            arguments = holder.args
            every = arguments.posonlyargs + arguments.args + arguments.kwonlyargs
            stated = [a.annotation for a in every if a.arg == node.id]
            return bool(stated) and is_fixed_tuple(stated[0], context) and not any(
                writes(inner, node.id) for inner in holder.body
            )
    return False


def declared_elsewhere(node, context):
    located = context.project.locate(dotted_name(node, context.aliases) or "")
    target = context.project.contexts.get(located[0]) if located else None
    if target is None or target is context:
        return None
    found = [
        statement.value
        for statement in target.tree.body
        if isinstance(statement, (ast.Assign, ast.AnnAssign))
        and any(writes_name(t, located[1]) for t in targets_of(statement))
    ]
    grown = located[1] in remote_of(target).grown
    return (found[0], target) if len(found) == 1 and not grown else None


def is_imported_list(node, context):
    if not isinstance(node, (ast.Name, ast.Attribute)):
        return False
    declared = declared_elsewhere(node, context)
    value = declared[0] if declared else None
    if isinstance(value, ast.Dict):
        return None not in value.keys
    return isinstance(value, LITERALS) and not any(
        isinstance(e, ast.Starred) for e in value.elts
    )


def number_of(node, context, depth=0):
    if depth > MAX_DEPTH:
        return None
    if isinstance(node, ast.Constant):
        return node.value if type(node.value) in (int, float) else None
    if isinstance(node, ast.BinOp) and type(node.op) in OPERATORS:
        left = number_of(node.left, context, depth + 1)
        right = number_of(node.right, context, depth + 1)
        if left is None or right is None:
            return None
        if right == 0 and isinstance(node.op, ast.FloorDiv):
            return None
        return OPERATORS[type(node.op)](left, right)
    if isinstance(node, (ast.Name, ast.Attribute)):
        return named_number(node, context, depth)
    return None


def named_number(node, context, depth):
    if isinstance(node, ast.Name):
        values = remote_of(context).names.get(node.id, [])
        if len(values) == 1 and not isinstance(values[0], tuple):
            return number_of(values[0], context, depth + 1)
        if values:
            return None
    declared = declared_elsewhere(node, context)
    return number_of(declared[0], declared[1], depth + 1) if declared else None


def measured(node, collection):
    return (
        isinstance(node, ast.Call)
        and callee_name(node) == "len"
        and len(node.args) == 1
        and ast.dump(node.args[0]) == ast.dump(collection)
    )


def limits(test, collection, context):
    if isinstance(test, ast.BoolOp):
        return isinstance(test.op, ast.Or) and any(
            limits(value, collection, context) for value in test.values
        )
    if not isinstance(test, ast.Compare) or len(test.ops) != 1:
        return False
    left, comparison, right = test.left, test.ops[0], test.comparators[0]
    if isinstance(comparison, (ast.Lt, ast.LtE)):
        left, right = right, left
    elif not isinstance(comparison, (ast.Gt, ast.GtE)):
        return False
    if not measured(left, collection):
        return False
    if any(callee_name(n) == "len" for n in ast.walk(right) if isinstance(n, ast.Call)):
        return False
    number = number_of(right, context)
    allowed = MOST_AT_ONCE + isinstance(comparison, (ast.GtE, ast.LtE))
    return number is None or 1 < number <= allowed


def targets_of(node):
    if isinstance(node, ast.Assign):
        return node.targets
    if isinstance(node, (ast.AnnAssign, ast.AugAssign, ast.NamedExpr, ast.comprehension)):
        return [node.target]
    if isinstance(node, LOOPS):
        return [node.target]
    return []


def writes_name(target, name):
    return any(
        isinstance(n, ast.Name) and n.id == name and isinstance(n.ctx, ast.Store)
        for n in ast.walk(target)
    )


def grows(node, name):
    return (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Attribute)
        and node.func.attr in GROWING
        and isinstance(node.func.value, ast.Name)
        and node.func.value.id == name
    )


def writes(statement, name):
    return any(
        grows(node, name) or any(writes_name(t, name) for t in targets_of(node))
        for node in ast.walk(statement)
    )


def earlier(anchor, context):
    node = anchor
    for holder in surrounding(anchor, context):
        for field in ("body", "orelse", "finalbody"):
            block = getattr(holder, field, None)
            if isinstance(block, list) and node in block:
                yield from reversed(block[: block.index(node)])
        if isinstance(holder, FUNCTIONS):
            return
        node = holder


def rebound_around(anchor, name, context):
    for holder in surrounding(anchor, context):
        if isinstance(holder, FUNCTIONS):
            return False
        if isinstance(holder, LOOPS) and writes_name(holder.target, name):
            return True
    return False


def is_check(statement, collection, context):
    return (
        isinstance(statement, ast.If)
        and isinstance(statement.body[-1], EXITS)
        and limits(statement.test, collection, context)
    )


def is_checked_size(collection, anchor, context):
    root = collection
    while isinstance(root, ast.Attribute):
        root = root.value
    name = root.id if isinstance(root, ast.Name) else None
    if name and rebound_around(anchor, name, context):
        return False
    for statement in earlier(anchor, context):
        if is_check(statement, collection, context):
            return True
        if name and writes(statement, name):
            return False
    return False


def stated_short(site, context):
    collection = listed(site.collection)
    return (
        is_tuple_parameter(collection, context)
        or is_imported_list(collection, context)
        or is_checked_size(collection, site.anchor, context)
    )
