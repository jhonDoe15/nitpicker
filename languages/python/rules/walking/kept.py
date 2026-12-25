import ast
import functools
import inspect
from collections.abc import Callable, Iterable, Iterator
from contextlib import contextmanager
from contextvars import ContextVar
from typing import TypeVar
from weakref import WeakKeyDictionary

Node = TypeVar("Node", bound=ast.AST)
Answer = TypeVar("Answer")


def child_nodes(node: ast.AST) -> tuple[ast.AST, ...]:
    found: list[ast.AST] = []
    for name in node._fields:
        value = getattr(node, name, None)
        if isinstance(value, ast.AST):
            found.append(value)
        elif isinstance(value, list):
            found.extend(item for item in value if isinstance(item, ast.AST))
    return tuple(found)


class KeptWalks:
    def __init__(self) -> None:
        self.children_of: dict[int, tuple[ast.AST, tuple[ast.AST, ...]]] = {}
        self.walk_of: dict[int, list[ast.AST]] = {}

    def children(self, node: ast.AST) -> Iterator[ast.AST]:
        kept = self.children_of.get(id(node))
        if kept is None:
            kept = self.children_of[id(node)] = (node, child_nodes(node))
        return iter(kept[1])

    def walk(self, node: ast.AST) -> Iterator[ast.AST]:
        kept = self.walk_of.get(id(node))
        if kept is None:
            kept = self.walk_of[id(node)] = self.reached_from(node)
        return iter(kept)

    def reached_from(self, root: ast.AST) -> list[ast.AST]:
        children_of = self.children_of
        reached = [root]
        for node in reached:
            kept = children_of.get(id(node))
            if kept is None:
                kept = children_of[id(node)] = (node, child_nodes(node))
            reached.extend(kept[1])
        return reached


KEPT: ContextVar[KeptWalks] = ContextVar("kept")


def kept_per_node(build: Callable[[Node], Answer]) -> Callable[[Node], Answer]:
    if inspect.isgeneratorfunction(build):
        raise TypeError(f"{build.__name__} yields: use kept_list")
    by_file: WeakKeyDictionary[KeptWalks, dict[int, tuple[Node, Answer]]] = (
        WeakKeyDictionary()
    )

    @functools.wraps(build)
    def answer(node: Node) -> Answer:
        walks = KEPT.get(None)
        if walks is None:
            return build(node)
        answers = by_file.setdefault(walks, {})
        known = answers.get(id(node))
        if known is None:
            known = answers[id(node)] = (node, build(node))
        return known[1]

    return answer


def kept_list(
    build: Callable[[Node], Iterable[Answer]],
) -> Callable[[Node], Iterator[Answer]]:
    listed = kept_per_node(functools.wraps(build)(lambda node: list(build(node))))

    @functools.wraps(build)
    def answers(node: Node) -> Iterator[Answer]:
        return iter(listed(node))

    return answers


@contextmanager
def kept_walks() -> Iterator[None]:
    before = ast.walk, ast.iter_child_nodes
    kept = KeptWalks()
    ast.walk, ast.iter_child_nodes = kept.walk, kept.children
    token = KEPT.set(kept)
    try:
        yield
    finally:
        KEPT.reset(token)
        ast.walk, ast.iter_child_nodes = before


def each_file(files: Iterable[str]) -> Iterator[str]:
    for file in files:
        with kept_walks():
            yield file
