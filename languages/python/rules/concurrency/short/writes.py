import ast
from collections import Counter
from functools import lru_cache

from concurrency.remote import GROWING_METHODS

GROWING = GROWING_METHODS | {"appendleft", "extendleft"}
STORES = (ast.Store, ast.Del)


def path_of(node):
    if isinstance(node, ast.Name):
        return node.id
    if isinstance(node, ast.Attribute):
        base = path_of(node.value)
        return base and f"{base}.{node.attr}"
    return None


def stored(node):
    if isinstance(node, (ast.Name, ast.Attribute)):
        return path_of(node) if isinstance(node.ctx, STORES) else None
    if isinstance(node, ast.Subscript) and isinstance(node.ctx, STORES):
        return path_of(node.value)
    return None


def mutated(node):
    if isinstance(node, ast.Attribute) and node.attr in GROWING:
        return path_of(node.value)
    if isinstance(node, ast.arg):
        return node.arg
    return stored(node)


def rebound(node):
    if isinstance(node, ast.alias):
        return node.asname or node.name
    if isinstance(node, (ast.MatchAs, ast.MatchStar, ast.ExceptHandler)):
        return node.name
    return mutated(node)


def touches(node, path):
    written = rebound(node)
    return bool(written) and (path == written or path.startswith(f"{written}."))


@lru_cache(maxsize=None)
def writes_in_project(project):
    return Counter(
        written.rsplit(".", 1)[-1]
        for context in project.contexts.values()
        for written in map(mutated, ast.walk(context.tree))
        if written
    )
