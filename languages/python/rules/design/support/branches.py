import ast

from design.support.astutil import body_nodes

CONDITIONALS = (ast.If, ast.IfExp, ast.Match)
TRY_TYPES = tuple(t for t in (ast.Try, getattr(ast, "TryStar", None)) if t is not None)
WITH_TYPES = (ast.With, ast.AsyncWith)


def arm_children(node, branch, ordinal):
    then, other = (f"{ordinal}:then",), (f"{ordinal}:else",)
    body = node.body if isinstance(node.body, list) else [node.body]
    orelse = node.orelse if isinstance(node.orelse, list) else [node.orelse]
    return [
        (node.test, branch),
        *[(child, branch + then) for child in body],
        *[(child, branch + other) for child in orelse],
    ]


def case_children(node, branch, ordinal):
    children = [(node.subject, branch)]
    for position, case in enumerate(node.cases):
        guard = [] if case.guard is None else [(case.guard, branch)]
        marker = (f"{ordinal}:{position}",)
        body = [(child, branch + marker) for child in case.body]
        children.extend([(case.pattern, branch), *guard, *body])
    return children


def child_branches(node, branch, ordinal):
    if isinstance(node, ast.Match):
        return case_children(node, branch, ordinal)
    if isinstance(node, (ast.If, ast.IfExp)):
        return arm_children(node, branch, ordinal)
    return [(child, branch) for child in ast.iter_child_nodes(node)]


def collect_branches(function_node):
    markers, count = {}, 0
    stack = [(statement, ()) for statement in reversed(function_node.body)]
    while stack:
        node, branch = stack.pop()
        markers[id(node)] = branch
        if isinstance(node, ast.ClassDef):
            continue
        stack.extend(reversed(child_branches(node, branch, count)))
        count += isinstance(node, CONDITIONALS)
    return markers


def branch_of(function_node, node):
    if getattr(function_node, "branch_cache", None) is None:
        function_node.branch_cache = collect_branches(function_node)
    return function_node.branch_cache.get(id(node), ())


def joined_lists(statement):
    if isinstance(statement, TRY_TYPES):
        return [statement.body, statement.orelse, statement.finalbody]
    return [statement.body] if isinstance(statement, WITH_TYPES) else []


def flattened(statements):
    stack, found = list(reversed(statements)), []
    while stack:
        statement = stack.pop()
        lists = joined_lists(statement)
        if not lists:
            found.append(statement)
        for joined in reversed(lists):
            stack.extend(reversed(joined))
    return found


def statement_lists(function_node):
    joined = set()
    for node in [function_node, *body_nodes(function_node)]:
        joined.update(id(joined_list) for joined_list in joined_lists(node))
        for _, value in ast.iter_fields(node):
            if isinstance(value, list) and value and isinstance(value[0], ast.stmt):
                if id(value) not in joined:
                    yield flattened(value)


def is_dropped(statement):
    if isinstance(statement, ast.Expr):
        return True
    targets = statement.targets if isinstance(statement, ast.Assign) else []
    return [getattr(target, "id", None) for target in targets] == ["_"]


def called_alone(statement):
    if not is_dropped(statement):
        return None
    value = statement.value
    call = value.value if isinstance(value, ast.Await) else value
    return call if isinstance(call, ast.Call) else None


def collect_places(function_node):
    return {
        id(call): f"{ordinal}:{index}"
        for ordinal, statements in enumerate(statement_lists(function_node))
        for index, statement in enumerate(statements)
        if (call := called_alone(statement)) is not None
    }


def place_of(function_node, node):
    if getattr(function_node, "place_cache", None) is None:
        function_node.place_cache = collect_places(function_node)
    return function_node.place_cache.get(id(node))
