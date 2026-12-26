"""Calls that never come back: `sys.exit()` and project functions whose every path raises."""

import ast
from collections.abc import Iterator
from contextlib import contextmanager
from itertools import islice

from checks.common import dotted_name, last_name, own_nodes, parameter_names
from kinds.receivers import located_callee
from nodes.enclosing import enclosing_class
from security.resolve.classes import subclass_index
from security.resolve.scopes import FUNCTIONS, definition, where_of

EXIT_CALLS = {"sys.exit", "exit", "quit", "os._exit", "os.abort"}
NEVER = {f"{module}.{name}" for module in ("typing", "typing_extensions") for name in ("NoReturn", "Never")}
FINAL = {"final", "staticmethod", "classmethod"}
WITHS = (ast.With, ast.AsyncWith)


def annotated_never(function, context):
    annotation = function.returns
    if isinstance(annotation, ast.Constant) and isinstance(annotation.value, str):
        name = annotation.value
        return context.aliases[0].get(name, name) in NEVER
    return isinstance(annotation, (ast.Name, ast.Attribute)) and dotted_name(annotation, context.aliases) in NEVER


def below_of(name, below):
    """Every class of the project that derives from a class of that name, at any depth."""
    pending, seen = [name], {name}
    while pending:
        for cls, _ in below.get(pending.pop(), []):
            yield cls
            if cls.name not in seen:
                seen.add(cls.name)
                pending.append(cls.name)


def is_replaced(function, call, context):
    """Whether the call may reach the method of a subclass, or what a decorator made of the function."""
    owner = enclosing_class(function, context)
    names = {(dotted_name(each, context.aliases) or "").rsplit(".", 1)[-1] for each in function.decorator_list}
    if names - FINAL:
        return True
    if owner is None or context.parents.get(id(function)) is not owner:
        return False
    if last_name(getattr(call.func, "value", None)) == owner.name:
        return False
    if any(isinstance(node, ast.Name) and node.id == "NotImplementedError" for node in own_nodes(function)):
        return True
    below = context.project.memo("subclasses", subclass_index)
    return any(
        isinstance(node, FUNCTIONS) and node.name == function.name
        for cls in below_of(owner.name, below)
        for node in cls.body
    )


def always_raises(function, context, ends):
    nodes = list(own_nodes(function))
    if any(isinstance(node, (ast.Return, ast.Yield, ast.YieldFrom)) for node in nodes):
        return False
    is_open = any(isinstance(node, WITHS) and may_swallow(node, context) for node in nodes)
    return not is_open and ends(function.body, context)


def may_swallow(statement, context):
    """Whether a manager of a `with` is a class or function of the project, which can stop the error."""
    calls = [item.context_expr for item in statement.items if isinstance(item.context_expr, ast.Call)]
    kinds = (*FUNCTIONS, ast.ClassDef)
    return any(definition(call.func, where_of(call, context), kinds) for call in calls)


def names_bound(scope):
    for node in own_nodes(scope):
        if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Store):
            yield node.id
        elif isinstance(node, (*FUNCTIONS, ast.ClassDef)):
            yield node.name
        elif isinstance(node, (ast.Import, ast.ImportFrom)):
            yield from (alias.asname or alias.name.split(".")[0] for alias in node.names)


def nearest_scope(name, node, context):
    """The nearest function or module that gives the name a meaning, and how many it gives."""
    parent = context.parents.get(id(node))
    while parent is not None:
        if isinstance(parent, (*FUNCTIONS, ast.Module)):
            given = parameter_names(parent) if isinstance(parent, FUNCTIONS) else set()
            count = (name in given) + list(names_bound(parent)).count(name)
            if count:
                return parent, count
        parent = context.parents.get(id(parent))
    return None, 0


def is_exit(call, context):
    if dotted_name(call.func, context.aliases) not in EXIT_CALLS:
        return False
    is_builtin = isinstance(call.func, ast.Name) and call.func.id not in context.aliases[0]
    return not is_builtin or nearest_scope(call.func.id, call, context)[0] is None


def known_callee(call, context):
    """The project function that a call runs, when its name has one meaning where the call stands."""
    if isinstance(call.func, ast.Name):
        scope, count = nearest_scope(call.func.id, call, context)
        is_defined = isinstance(scope, ast.Module) or any(
            isinstance(node, FUNCTIONS) and node.name == call.func.id for node in own_nodes(scope or ast.Pass())
        )
        if count != 1 or not is_defined:
            return None
    return located_callee(call.func, context)


class Answers:
    def __init__(self) -> None:
        self.known: dict[object, bool] = {}

    @contextmanager
    def deciding(self, key: object) -> Iterator[None]:
        before = len(self.known)
        self.known[key] = False
        stands = False
        try:
            yield
            stands = not self.known[key]
        finally:
            self.forget_each_no(0 if stands else len(self.known) - before)

    def forget_each_no(self, latest: int) -> None:
        for key in list(islice(reversed(self.known), latest)):
            if not self.known[key]:
                del self.known[key]


def never_returns(call, context, ends):
    """Whether a call never comes back; `ends` tells whether every path through a block leaves it."""
    awaited = isinstance(call, ast.Await)
    call = call.value if awaited else call
    if not isinstance(call, ast.Call):
        return False
    if is_exit(call, context):
        return True
    found = known_callee(call, context)
    if found is None or awaited != isinstance(found[0], ast.AsyncFunctionDef):
        return False
    function, owner = found
    answers = context.project.memo("never-returning", lambda _: Answers())
    key = (owner.path, function.lineno, function.col_offset)
    if key not in answers.known:
        with answers.deciding(key):
            answers.known[key] = annotated_never(function, owner) or always_raises(function, owner, ends)
    return answers.known[key] and (annotated_never(function, owner) or not is_replaced(function, call, owner))
