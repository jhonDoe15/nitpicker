import ast
from contextlib import contextmanager

PLAIN_WALK = ast.walk
PLAIN_CHILDREN = ast.iter_child_nodes

children_of: dict[int, tuple[ast.AST, tuple[ast.AST, ...]]] = {}
walk_of: dict[int, list[ast.AST]] = {}


def children(node):
    kept = children_of.get(id(node))
    if kept is None:
        kept = children_of[id(node)] = (node, tuple(PLAIN_CHILDREN(node)))
    return iter(kept[1])


def walk(node):
    kept = walk_of.get(id(node))
    if kept is None:
        kept = walk_of[id(node)] = [node]
        for reached in kept:
            kept.extend(children(reached))
    return iter(kept)


def forget():
    children_of.clear()
    walk_of.clear()


@contextmanager
def kept_walks():
    ast.walk, ast.iter_child_nodes = walk, children
    try:
        yield
    finally:
        ast.walk, ast.iter_child_nodes = PLAIN_WALK, PLAIN_CHILDREN
        forget()
