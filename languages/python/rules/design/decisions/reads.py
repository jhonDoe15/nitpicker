import ast

from design.calls.calls import receiver_key
from design.resolve.lookup import find_member
from design.resolve.symbols import Klass
from design.support.astutil import all_nodes, own_nodes
from design.types.classes import classify

READ_KINDS = {"class", "data"}


def condition_roots(function_node):
    roots = []
    for node in all_nodes(function_node):
        if isinstance(node, (ast.If, ast.While, ast.IfExp)):
            roots.append(node.test)
        elif isinstance(node, ast.comprehension):
            roots.extend(node.ifs)
        elif getattr(ast, "Match", None) and isinstance(node, ast.Match):
            roots.append(node.subject)
        elif getattr(ast, "match_case", None) and isinstance(node, ast.match_case):
            roots.extend([node.guard] if node.guard is not None else [])
    return roots


def decided_ids(function_node):
    return {
        id(inner)
        for root in condition_roots(function_node)
        for inner in all_nodes(root)
    }


def value_type(scope, node):
    if isinstance(node, ast.Name):
        if node.id == scope.self_name or node.id not in scope.sites:
            return None
        return scope.local_type(node.id)
    if (
        isinstance(node, ast.Attribute)
        and isinstance(node.value, ast.Name)
        and node.value.id == scope.self_name
        and isinstance(scope.owner, Klass)
    ):
        return scope.index.attribute_type_via(scope.owner, node.attr)
    return None


COPIES = {"list", "tuple", "set", "frozenset", "dict", "copy", "deepcopy"}


def returned_values(function):
    return [
        node.value
        for node in own_nodes(function.node)
        if isinstance(node, ast.Return) and node.value is not None
    ]


def assigned_value(function, name):
    values = [
        node.value
        for node in own_nodes(function.node)
        if isinstance(node, (ast.Assign, ast.AnnAssign))
        and any(
            isinstance(target, ast.Name) and target.id == name
            for target in getattr(node, "targets", [getattr(node, "target", None)])
        )
    ]
    return values[0] if len(values) == 1 else None


def copied_value(call):
    last = getattr(call.func, "attr", getattr(call.func, "id", ""))
    if last == "cast" and len(call.args) == 2:
        return call.args[1]
    if last in COPIES and len(call.args) == 1:
        return call.args[0]
    func = call.func
    if isinstance(func, ast.Attribute) and func.attr == "copy" and not call.args:
        return func.value
    return None


def holds_state(node, scope, typedef, function, seen):
    arguments = [*function.node.args.posonlyargs, *function.node.args.args]
    own = arguments[0].arg if arguments else None
    if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name):
        return node.value.id == own and is_stored(scope, typedef, node.attr, seen)
    if isinstance(node, (ast.Attribute, ast.Subscript)):
        return holds_state(node.value, scope, typedef, function, seen)
    if isinstance(node, ast.Name) and node.id not in seen:
        value = assigned_value(function, node.id)
        seen = (*seen, node.id)
    elif isinstance(node, ast.Call):
        value = copied_value(node)
    elif isinstance(node, ast.BoolOp) and isinstance(node.op, ast.Or):
        value = node.values[0]
    else:
        value = None
    return value is not None and holds_state(value, scope, typedef, function, seen)


def is_stored(scope, typedef, attribute, seen=()):
    found = find_member(scope.index, typedef, attribute)
    if found is None or found[0] is None:
        return True
    if not found[0].is_property or attribute in seen:
        return False
    function, seen = found[0], (*seen, attribute)
    values = [
        value
        for value in returned_values(function)
        if not isinstance(value, ast.Constant)
    ]
    return bool(values) and all(
        holds_state(value, scope, typedef, function, seen) for value in values
    )


def is_member_read(scope, typedef, attribute):
    if (
        not isinstance(typedef, Klass)
        or classify(scope.index, typedef) not in READ_KINDS
    ):
        return False
    found = find_member(scope.index, typedef, attribute)
    return found is not None and (found[0] is None or found[0].is_property)


def member_read(scope, node):
    if not isinstance(node, ast.Attribute) or not isinstance(node.ctx, ast.Load):
        return None
    typedef = value_type(scope, node.value)
    if typedef is None or not is_member_read(scope, typedef, node.attr):
        return None
    key = receiver_key(scope, node.value)
    return (key, typedef) if key is not None else None


def record_read(scope, entries, found, decided):
    (key, typedef), node = found
    entry = entries.setdefault(
        key, {"type": typedef.id, "fields": {}, "decided": {}, "line": node.lineno}
    )
    entry["line"] = min(entry["line"], node.lineno)
    at = (node.lineno, node.col_offset)
    entry["fields"][node.attr] = min(at, entry["fields"].get(node.attr, at))
    if id(node) in decided and is_stored(scope, typedef, node.attr):
        entry["decided"].setdefault(node.attr, None)


def reads(scope):
    decided = decided_ids(scope.function.node)
    entries = {}
    for node in all_nodes(scope.function.node):
        read = member_read(scope, node)
        if read is not None:
            record_read(scope, entries, (read, node), decided)
    return [
        entry_fact(entry) for entry in sorted(entries.values(), key=lambda e: e["line"])
    ]


def entry_fact(entry):
    ordered = sorted(entry["fields"], key=lambda name: entry["fields"][name])
    fact = {"type": entry["type"], "fields": ordered, "line": entry["line"]}
    decided = [name for name in ordered if name in entry["decided"]]
    if decided:
        fact["decided"] = decided
    return fact
