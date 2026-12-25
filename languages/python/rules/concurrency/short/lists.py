import ast
import re

from checks.common import dotted_name
from concurrency.bounds import VIEWS, WRAPPERS, callee_name
from concurrency.short.limits import MOST_AT_ONCE, allows, declared_elsewhere
from concurrency.short.writes import path_of, touches, writes_in_project

EXITS = (ast.Return, ast.Raise)
FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef)
LITERALS = (ast.List, ast.Tuple, ast.Set, ast.Dict)
CONSTANT_NAME = re.compile(r"_*[A-Z][A-Z0-9_]*")


def counted(node):
    if callee_name(node) != "range" or not node.args or len(node.args) > 2:
        return None
    last = node.args[-1]
    return (
        last.args[0]
        if isinstance(last, ast.Call) and callee_name(last) == "len" and last.args
        else None
    )


def listed(node):
    while isinstance(node, ast.Call):
        if callee_name(node) in WRAPPERS and node.args:
            node = node.args[0]
        elif callee_name(node) in VIEWS and isinstance(node.func, ast.Attribute):
            node = node.func.value
        else:
            return counted(node) or node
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
        (isinstance(e, ast.Constant) and e.value is Ellipsis)
        or isinstance(e, ast.Starred)
        or (isinstance(e, ast.Subscript) and "Unpack" in ast.dump(e.value))
        for e in elements
    )


def surrounding(node, context):
    while id(node) in context.parents:
        node = context.parents[id(node)]
        yield node


def function_of(node, context):
    holders = surrounding(node, context)
    return next((h for h in holders if isinstance(h, FUNCTIONS)), context.tree)


def is_tuple_parameter(node, context):
    if not isinstance(node, ast.Name):
        return False
    holder = function_of(node, context)
    if holder is context.tree:
        return False
    arguments = holder.args
    every = arguments.posonlyargs + arguments.args + arguments.kwonlyargs
    stated = [a.annotation for a in every if a.arg == node.id]
    return (
        bool(stated)
        and is_fixed_tuple(stated[0], context)
        and not any(
            touches(inner, node.id) for part in holder.body for inner in ast.walk(part)
        )
    )


def is_imported_list(node, context):
    path = path_of(node)
    if not path or not CONSTANT_NAME.fullmatch(path.split(".")[-1]):
        return False
    values, _ = declared_elsewhere(node, context)
    if len(values) != 1 or not isinstance(values[0], LITERALS):
        return False
    value = values[0]
    elements = value.keys if isinstance(value, ast.Dict) else value.elts
    if not elements or any(e is None or isinstance(e, ast.Starred) for e in elements):
        return False
    return writes_in_project(context.project)[path.split(".")[-1]] == 1


def measured(node, path):
    return (
        isinstance(node, ast.Call)
        and callee_name(node) == "len"
        and len(node.args) == 1
        and path_of(node.args[0]) == path
    )


def limits(test, path, context):
    if isinstance(test, ast.BoolOp):
        return isinstance(test.op, ast.Or) and any(
            limits(v, path, context) for v in test.values
        )
    if not isinstance(test, ast.Compare) or len(test.ops) != 1:
        return False
    left, comparison, right = test.left, test.ops[0], test.comparators[0]
    if isinstance(comparison, (ast.Lt, ast.LtE)):
        left, right = right, left
    elif not isinstance(comparison, (ast.Gt, ast.GtE)):
        return False
    most = MOST_AT_ONCE + isinstance(comparison, (ast.GtE, ast.LtE))
    return measured(left, path) and allows(right, context, most)


def earlier(anchor, context):
    node = anchor
    for holder in surrounding(anchor, context):
        for field in ("body", "orelse", "finalbody"):
            block = getattr(holder, field, None)
            if isinstance(block, list) and node in block:
                yield from reversed(block[: block.index(node)])
        if isinstance(holder, (*FUNCTIONS, ast.Lambda)):
            return
        node = holder


def is_check(statement, path, context):
    return (
        isinstance(statement, ast.If)
        and isinstance(statement.body[-1], EXITS)
        and limits(statement.test, path, context)
    )


def written_after(statement, path, scope):
    end = (statement.end_lineno, statement.end_col_offset)
    otherwise = [node for part in statement.orelse for node in ast.walk(part)]
    return any(touches(node, path) for node in otherwise) or any(
        touches(node, path)
        for node in ast.walk(scope)
        if (getattr(node, "lineno", 0), getattr(node, "col_offset", 0)) >= end
    )


def is_checked_size(collection, anchor, context):
    path = path_of(collection)
    if not path:
        return False
    for statement in earlier(anchor, context):
        if is_check(statement, path, context):
            return not written_after(statement, path, function_of(anchor, context))
    return False


def stated_short(site, context):
    collection = listed(site.collection)
    return (
        is_tuple_parameter(collection, context)
        or is_imported_list(collection, context)
        or is_checked_size(collection, site.anchor, context)
    )
