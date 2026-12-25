"""Where the text of a browser flag ends up: in a command, an argument list or browser options, or only in a message."""

import ast

from checks.common import dotted_name, is_log_call, last_name
from kinds.receivers import located_callee

LOOKUPS = {"startswith", "endswith", "index", "count", "remove", "discard", "find", "replace"}
COMMANDS = {"run", "Popen", "call", "check_call", "check_output", "create_subprocess_exec"}
COMMANDS |= {"create_subprocess_shell", "system", "popen", "launch", "launch_persistent_context"}
COMMANDS |= {"append", "extend", "insert", "add", "add_argument", "set_capability"}
SHOWN = {"print", "len", "repr"}
DECLARED = {"action", "help", "dest"}
PROPERTIES = {"property", "cached_property"}
CONTAINERS = (ast.List, ast.Tuple, ast.Set)
PARTS = (ast.JoinedStr, ast.FormattedValue, ast.BinOp, ast.BoolOp, ast.IfExp, ast.Starred, ast.NamedExpr, ast.Await)
COMPARED = (ast.Compare, ast.match_case, ast.MatchValue)
FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef)
SCOPES = (*FUNCTIONS, ast.ClassDef, ast.Module)


def is_only_shown(call, node, context):
    name = last_name(call.func) or ""
    if isinstance(call.func, ast.Attribute) and name in LOOKUPS and node in call.args:
        return True
    is_declared = name == "add_argument" and any(item.arg in DECLARED for item in call.keywords)
    is_raised = isinstance(context.parents.get(id(call)), ast.Raise)
    return is_declared or is_raised or name in SHOWN or is_log_call(call, context.aliases)


def scope_around(node, context):
    parent = context.parents.get(id(node))
    while parent is not None and not isinstance(parent, SCOPES):
        parent = context.parents.get(id(parent))
    return parent


def names_given(function):
    return [argument.arg for argument in function.args.posonlyargs + function.args.args]


def parameter_for(call, node, function):
    """The parameter of a project function that a call gives a value to."""
    named = next((item for item in call.keywords if item is node), None)
    if named is not None:
        return named.arg
    names = names_given(function)
    is_bound = isinstance(call.func, ast.Attribute) and names[:1] in (["self"], ["cls"])
    at = call.args.index(node) + is_bound if node in call.args else len(names)
    return names[at] if at < len(names) else None


def is_record(call):
    """Whether a call makes an object that only describes something: `Finding(path, flag)`."""
    return (last_name(call.func) or "").lstrip("_")[:1].isupper()


class FlagUse:
    """Follows a flag through names, containers, project functions and the callers of one that returns it."""

    def __init__(self, project):
        self.project = project
        self.seen = set()

    def is_used(self, node, context, returned=False):
        """Whether the value of the node can reach a program."""
        if id(node) in self.seen:
            return False
        self.seen.add(id(node))
        parent = context.parents.get(id(node))
        is_listed = False
        while isinstance(parent, (*PARTS, *CONTAINERS, ast.keyword)):
            if isinstance(parent, ast.IfExp) and node is parent.test:
                return False
            if isinstance(parent, ast.NamedExpr) and self.is_name_used(parent, [parent.target], context, True):
                return True
            is_listed = is_listed or isinstance(parent, CONTAINERS)
            node, parent = parent, context.parents.get(id(parent))
        if isinstance(parent, COMPARED) or (isinstance(parent, ast.Expr) and not is_listed):
            return False
        if isinstance(parent, ast.Call):
            return self.is_used_by_call(parent, node, context, returned and not is_listed)
        if is_listed:
            return True
        if isinstance(parent, ast.Return):
            return self.is_used_by_callers(scope_around(parent, context), context)
        if isinstance(parent, ast.Assign) and all(isinstance(each, ast.Name) for each in parent.targets):
            return self.is_name_used(parent, parent.targets, context, returned)
        return not returned or isinstance(parent, (ast.Assign, ast.AugAssign, ast.AnnAssign, ast.Yield))

    def is_used_by_call(self, call, node, context, returned):
        if is_only_shown(call, node, context):
            return False
        if not returned or last_name(call.func) in COMMANDS:
            return True
        found = located_callee(call.func, context)
        if found is None:
            return not is_record(call)
        name = parameter_for(call, node, found[0])
        reads = self.reads({name}, found[0], found[1]) if name else ()
        return any(self.is_used(read, place, True) for read, place in reads)

    def is_name_used(self, statement, targets, context, returned):
        names = {target.id for target in targets}
        reads = list(self.reads(names, scope_around(statement, context), context))
        return any(self.is_used(node, place, returned) for node, place in reads) or not (reads or returned)

    def reads(self, names, scope, context):
        for node in ast.walk(scope):
            if isinstance(node, ast.Name) and node.id in names and isinstance(node.ctx, ast.Load):
                yield node, context
        if not isinstance(scope, ast.Module):
            return
        for other in self.project.contexts.values():
            if other is context:
                continue
            for node in ast.walk(other.tree):
                if last_name(node) in names and isinstance(node.ctx, ast.Load):
                    place = self.project.locate(dotted_name(node, other.aliases) or "")
                    if place and place[0] == context.path and place[1] in names:
                        yield node, other

    def is_used_by_callers(self, function, context):
        if not isinstance(function, FUNCTIONS):
            return True
        return any(self.is_used(node, place, True) for node, place in self.results(function))

    def results(self, function):
        """The expressions that give the value a function returns: its calls, and the reads of a property."""
        is_read = any(last_name(each) in PROPERTIES for each in function.decorator_list)
        for other in self.project.contexts.values():
            for node in ast.walk(other.tree):
                given = node if is_read else getattr(node, "func", None)
                if not isinstance(given, (ast.Name, ast.Attribute)) or last_name(given) != function.name:
                    continue
                found = None if is_read else located_callee(given, other)
                is_unknown = found is None and isinstance(given, ast.Attribute)
                if is_unknown or (found and found[0] is function):
                    yield node, other


def reaches_program(node, context):
    return FlagUse(context.project).is_used(node, context)
