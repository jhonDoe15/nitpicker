"""Names that hold a value only while a sequence has items: `first = xs[0].name if xs else None`."""

import ast

from smells.leaving import always_leaves

SHRINKING = {"pop", "clear", "remove", "popleft"}


def is_none(node):
    return isinstance(node, ast.Constant) and node.value is None


def is_plain_truth(test, names):
    """Whether a test only holds while one of the sequences has items."""
    if isinstance(test, ast.BoolOp) and isinstance(test.op, ast.And):
        return any(is_plain_truth(value, names) for value in test.values)
    return isinstance(test, ast.Name) and test.id in names


def filled_side(value, names):
    """The side of a conditional expression that is only read for a sequence with items."""
    if not isinstance(value, ast.IfExp):
        return None
    test, filled, empty = value.test, value.body, value.orelse
    if isinstance(test, ast.UnaryOp) and isinstance(test.op, ast.Not):
        test, filled, empty = test.operand, empty, filled
    return filled if is_none(empty) and is_plain_truth(test, names) else None


def shrinks(node):
    """The value that a statement or call takes items from: `xs.pop()` and `del xs[0]`."""
    if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute):
        return node.func.value if node.func.attr in SHRINKING else None
    if isinstance(node, ast.Subscript) and isinstance(node.ctx, ast.Del):
        return node.value
    return None


def may_shrink(function, names):
    owners = [shrinks(node) for node in ast.walk(function)]
    return any(isinstance(owner, ast.Name) and owner.id in names for owner in owners)


def twin_names(function, names):
    if may_shrink(function, names):
        return set()
    stores = [argument.arg for argument in ast.walk(function) if isinstance(argument, ast.arg)] + [
        node.id
        for node in ast.walk(function)
        if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Store)
    ]
    return {
        node.targets[0].id
        for node in ast.walk(function)
        if isinstance(node, ast.Assign)
        and isinstance(node.targets[0], ast.Name)
        and stores.count(node.targets[0].id) == 1
        and filled_side(node.value, names) is not None
    }


def proves(test, twins, holds):
    """Whether a test that gives `holds` proves that a twin has its value."""
    if isinstance(test, ast.UnaryOp) and isinstance(test.op, ast.Not):
        return proves(test.operand, twins, not holds)
    if isinstance(test, ast.BoolOp):
        every = isinstance(test.op, ast.And) == holds
        return every and any(proves(value, twins, holds) for value in test.values)
    if isinstance(test, ast.Compare) and len(test.ops) == 1 and is_none(test.comparators[0]):
        is_twin = isinstance(test.left, ast.Name) and test.left.id in twins
        return is_twin and isinstance(test.ops[0], (ast.IsNot, ast.NotEq) if holds else (ast.Is, ast.Eq))
    return holds and isinstance(test, ast.Name) and test.id in twins


def settles_twin(statement, twins, context):
    if isinstance(statement, ast.Assert):
        return proves(statement.test, twins, True)
    leaves = isinstance(statement, ast.If) and always_leaves(statement.body, context)
    return leaves and proves(statement.test, twins, False)


def is_twin_step(parent, child, twins):
    if isinstance(parent, ast.BoolOp) and child in parent.values:
        before = parent.values[: parent.values.index(child)]
        return any(proves(value, twins, isinstance(parent.op, ast.And)) for value in before)
    if not isinstance(parent, (ast.If, ast.IfExp, ast.While)) or child is parent.test:
        return False
    body = parent.body if isinstance(parent.body, list) else [parent.body]
    return proves(parent.test, twins, child in body)
