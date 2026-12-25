import ast
from checks.common import dotted_name, last_name
from nodes.values import unwrap_await


def attribute_root(node):
    while isinstance(node, ast.Attribute):
        node = node.value
    return node.id if isinstance(node, ast.Name) else None


def names_in(node):
    return {part.id for part in ast.walk(node) if isinstance(part, ast.Name)}


def is_name(node, name):
    return isinstance(node, ast.Name) and node.id == name


def mentions(node, name):
    return any(isinstance(n, ast.Name) and n.id == name for n in ast.walk(node))


def is_dunder(name):
    return name.startswith("__") and name.endswith("__")


def called_name(call):
    function = call.func
    return (
        function.attr
        if isinstance(function, ast.Attribute)
        else getattr(function, "id", "")
    )


def decorator_name(decorator):
    target = decorator.func if isinstance(decorator, ast.Call) else decorator
    if isinstance(target, ast.Attribute):
        return target.attr
    return target.id if isinstance(target, ast.Name) else None


def decorator_names(node):
    return {
        last_name(item.func if isinstance(item, ast.Call) else item)
        for item in node.decorator_list
    }


def is_super_call(node):
    return (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and node.func.id == "super"
    )


def name_loads(function, name):
    return [
        node
        for node in ast.walk(function)
        if isinstance(node, ast.Name)
        and node.id == name
        and isinstance(node.ctx, ast.Load)
    ]


def awaited_call_name(node, aliases):
    inner = unwrap_await(node)
    if isinstance(inner, ast.Call):
        return dotted_name(inner.func, aliases) or ""
    return ""
