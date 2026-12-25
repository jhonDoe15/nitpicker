import ast
from collections.abc import Generator, Iterable, Iterator
from contextlib import contextmanager


class KeptWalks:
    def __init__(self) -> None:
        self.plain_children = ast.iter_child_nodes
        self.children_of: dict[int, tuple[ast.AST, tuple[ast.AST, ...]]] = {}
        self.walk_of: dict[int, list[ast.AST]] = {}

    def children(self, node: ast.AST) -> Iterator[ast.AST]:
        kept = self.children_of.get(id(node))
        if kept is None:
            kept = self.children_of[id(node)] = (node, tuple(self.plain_children(node)))
        return iter(kept[1])

    def walk(self, node: ast.AST) -> Generator[ast.AST, None, None]:
        kept = self.walk_of.get(id(node))
        if kept is None:
            kept = [node]
            for reached in kept:
                kept.extend(self.children(reached))
            self.walk_of[id(node)] = kept
        yield from kept


@contextmanager
def kept_walks() -> Iterator[None]:
    before = ast.walk, ast.iter_child_nodes
    kept = KeptWalks()
    ast.walk, ast.iter_child_nodes = kept.walk, kept.children
    try:
        yield
    finally:
        ast.walk, ast.iter_child_nodes = before


def each_file(files: Iterable[str]) -> Iterator[str]:
    for file in files:
        with kept_walks():
            yield file
