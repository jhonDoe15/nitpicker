"""Accumulators whose every step is kept: `frames.append(path)` needs a copy of its own for each pass."""

import ast

from checks.common import last_name, own_nodes, root_name
from smells.leaving import always_leaves, leaves_loops

KEEPERS = {"append", "appendleft", "add", "insert", "put", "put_nowait", "setdefault"}
FRESH_CONTAINERS = {"list", "dict", "set", "deque", "defaultdict"}
CARRIERS = (ast.Tuple, ast.List, ast.Set, ast.Dict, ast.IfExp, ast.keyword)


def is_fresh_place(target, stored):
    """Whether a store goes to another place on each pass, so it does not replace the one before."""
    if isinstance(target, ast.Attribute):
        return root_name(target.value) in stored
    if not isinstance(target, ast.Subscript):
        return False
    return root_name(target.value) in stored or any(
        isinstance(node, ast.Name) and node.id in stored for node in ast.walk(target.slice)
    )


def is_construction(call):
    name = getattr(call.func, "attr", getattr(call.func, "id", ""))
    return name.lstrip("_")[:1].isupper() and not name.isupper()


def is_keeper(call):
    return isinstance(call.func, ast.Attribute) and call.func.attr in KEEPERS


def picks_one(test):
    """Whether a condition compares a value, so it may hold in one pass only: `i == last`, `line == END`."""
    return any(
        isinstance(node, ast.Compare) and not all(isinstance(order, (ast.Is, ast.IsNot)) for order in node.ops)
        for node in ast.walk(test)
    )


class Kept:
    def __init__(self, loop, context):
        self.loop, self.context = loop, context
        self.nodes = list(own_nodes(loop))
        self.stored = {
            node.id for node in self.nodes if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Store)
        }

    def holds(self, name, seen=None):
        """Whether a pass of the loop keeps the value of the name after the pass is over."""
        seen = set() if seen is None else seen
        if name in seen:
            return False
        seen.add(name)
        return any(
            self.is_kept(node, seen)
            for node in self.nodes
            if isinstance(node, ast.Name) and node.id == name and isinstance(node.ctx, ast.Load)
        )

    def is_kept(self, node, seen):
        parent = self.context.parents.get(id(node))
        while isinstance(parent, CARRIERS) or (
            isinstance(parent, ast.Call) and node is not parent.func and is_construction(parent)
        ):
            if isinstance(parent, ast.IfExp) and node is parent.test:
                return False
            node, parent = parent, self.context.parents.get(id(parent))
        return self.is_kept_by(parent, node, seen) and self.runs_often(parent)

    def is_kept_by(self, parent, node, seen):
        if isinstance(parent, ast.Yield):
            return True
        if isinstance(parent, ast.Call):
            return node in parent.args and is_keeper(parent) and self.lasts(parent.func.value, seen)
        if isinstance(parent, ast.AugAssign):
            return isinstance(node, ast.List) and self.lasts(parent.target, seen)
        if isinstance(parent, ast.Assign) and node is parent.value:
            return any(self.is_kept_target(target, seen) for target in parent.targets)
        return False

    def is_kept_target(self, target, seen):
        if isinstance(target, ast.Name):
            return self.holds(target.id, seen)
        return is_fresh_place(target, self.stored)

    def lasts(self, owner, seen):
        """Whether what the owner holds is there after the pass: it is not made or emptied in the loop."""
        text = ast.unparse(owner)
        is_emptied = any(
            isinstance(node, ast.Call)
            and isinstance(node.func, ast.Attribute)
            and node.func.attr == "clear"
            and ast.unparse(node.func.value) == text
            for node in self.nodes
        )
        is_made = isinstance(owner, ast.Name) and any(
            isinstance(node, ast.Assign) and is_container(node.value) and owner.id in assigned_names(node)
            for node in self.nodes
        )
        return not is_emptied and (not is_made or self.holds(owner.id, seen))

    def runs_often(self, node):
        """Whether no comparison picks the pass that keeps the value, and the loop goes on after it."""
        child, parent = node, self.context.parents.get(id(node))
        while child is not self.loop:
            if isinstance(parent, ast.If) and child is not parent.test and picks_one(parent.test):
                return False
            for block in (getattr(parent, field, None) for field in ("body", "orelse", "finalbody")):
                before = block[: block.index(child)] if isinstance(block, list) and child in block else []
                if any(self.skips(statement) for statement in before):
                    return False
            child, parent = parent, self.context.parents.get(id(parent))
        return not leaves_loops(node, self.context)

    def skips(self, statement):
        return (
            isinstance(statement, ast.If)
            and picks_one(statement.test)
            and always_leaves(statement.body, self.context)
        )


def is_container(value):
    return isinstance(value, (ast.List, ast.Dict, ast.Set, ast.ListComp)) or (
        isinstance(value, ast.Call) and last_name(value.func) in FRESH_CONTAINERS
    )


def assigned_names(statement):
    return {target.id for target in statement.targets if isinstance(target, ast.Name)}


def keeps_steps(name, loop, context):
    kept = context.project.memo(("kept-steps", context.path, id(loop)), lambda _: Kept(loop, context))
    return kept.holds(name)
