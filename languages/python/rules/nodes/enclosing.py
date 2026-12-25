import ast

FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef)
STATEMENT_FIELDS = ("body", "orelse", "finalbody")


def enclosing(node, context, kinds):
    current = context.parents.get(id(node))
    while current is not None and not isinstance(current, kinds):
        current = context.parents.get(id(current))
    return current


def enclosing_class(node, context):
    return enclosing(node, context, ast.ClassDef)


def enclosing_function(node, context):
    return enclosing(node, context, FUNCTIONS)


def enclosing_scope(node, parents):
    current = parents.get(id(node))
    while current is not None and not isinstance(current, (*FUNCTIONS, ast.Module)):
        current = parents.get(id(current))
    return current


def enclosing_function_in(node, parents):
    current = parents.get(id(node))
    while current is not None and not isinstance(current, FUNCTIONS):
        current = parents.get(id(current))
    return current


def ancestors(node, context):
    parent = context.parents.get(id(node))
    while parent is not None:
        yield parent
        parent = context.parents.get(id(parent))


def steps_up_to(node, parents, function):
    child = node
    parent = parents.get(id(child))
    while parent is not None and parent is not function:
        yield child, parent
        child, parent = parent, parents.get(id(parent))


def contains_start(block, node):
    start = (block.lineno, block.col_offset)
    end = (block.end_lineno, block.end_col_offset)
    return start <= (node.lineno, node.col_offset) <= end


def following(node, parents):
    parent = parents.get(id(node))
    for field in STATEMENT_FIELDS:
        statements = getattr(parent, field, None)
        if isinstance(statements, list) and node in statements:
            return statements[statements.index(node) + 1 :]
    return []
