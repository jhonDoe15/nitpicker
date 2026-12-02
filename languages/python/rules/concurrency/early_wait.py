import ast
import re

from checks.common import finding, functions_of
from repeated_work.scope_helpers import NESTED_SCOPES, binding_of, reads_name
from security.support import exempt

RULE = "early-wait-on-started-work"
GUARDED = True
# A wait is early when its result is first read this many statements after it.
MIN_GAP = 3
AWAIT_STARTERS = {"create_task", "ensure_future", "run_in_executor"}
RESULT_STARTERS = {"submit"}
ACCESSOR = re.compile(r"^(?:get|is|has)(?:_|[A-Z]|$)|^(?:join|log|debug|info|warning|error|exception|print)$")
CHEAP_RECEIVERS = {"logger", "log", "logging", "math", "json"}
# A task named after synchronization is awaited on purpose, so the order is the point.
SYNCHRONIZING = {
    "lock", "mutex", "barrier", "ready", "init", "initialized", "shutdown", "flush", "close", "closed",
    "drain", "drained", "limit", "limiter", "sleep", "delay", "wait", "done", "exit", "exited", "end",
    "ended", "finish", "finished", "complete", "completed", "completion", "settled", "stop", "stopped",
}
LEAVES = (ast.Return, ast.Raise, ast.Break, ast.Continue)
SCOPES = (*NESTED_SCOPES, ast.Lambda)


def words_of(name):
    spaced = re.sub(r"([a-z0-9])([A-Z])", r"\1 \2", name)
    return {word.lower() for word in re.split(r"[_\s]+", spaced) if word}


def callee_name(call):
    func = call.func
    return func.id if isinstance(func, ast.Name) else getattr(func, "attr", None)


def receiver_root(call):
    node = call.func
    while isinstance(node, (ast.Attribute, ast.Call, ast.Subscript)):
        node = node.value if not isinstance(node, ast.Call) else node.func
    return node.id if isinstance(node, ast.Name) else None


def is_cheap(call):
    return bool(ACCESSOR.match(callee_name(call) or "get")) or receiver_root(call) in CHEAP_RECEIVERS


def own_walk(statement):
    pending = [statement]
    while pending:
        node = pending.pop()
        yield node
        pending.extend(child for child in ast.iter_child_nodes(node) if not isinstance(child, SCOPES))


def does_work(statement):
    return any(isinstance(node, ast.Call) and not is_cheap(node) for node in own_walk(statement))


def leaves(statement):
    return any(isinstance(node, LEAVES) for node in own_walk(statement))


def wait_handle(value):
    """Return (handle name, starter names) when value waits on a plain name."""
    if isinstance(value, ast.Await) and isinstance(value.value, ast.Name):
        return value.value.id, AWAIT_STARTERS
    if (
        isinstance(value, ast.Call)
        and isinstance(value.func, ast.Attribute)
        and value.func.attr == "result"
        and isinstance(value.func.value, ast.Name)
        and len(value.args) + len(value.keywords) <= 1
    ):
        return value.func.value.id, RESULT_STARTERS
    return None, None


def stores(statement, name):
    return any(
        isinstance(node, ast.Name) and node.id == name and isinstance(node.ctx, (ast.Store, ast.Del))
        for node in ast.walk(statement)
    )


def started_earlier(block, index, handle, starters):
    for position in range(index - 1, -1, -1):
        name, value = binding_of(block[position])
        if name == handle:
            return (
                isinstance(value, ast.Call)
                and callee_name(value) in starters
                and not any(stores(statement, handle) for statement in block[position + 1 : index])
            )
    return False


def early_wait(block, index, wait):
    result, value = binding_of(wait)
    handle, starters = wait_handle(value)
    if handle is None or result is None or words_of(handle) & SYNCHRONIZING:
        return False
    if not started_earlier(block, index, handle, starters):
        return False
    later = block[index + 1 :]
    first_use = next((i for i, statement in enumerate(later) if reads_name(statement, result)), None)
    if first_use is None or first_use < MIN_GAP - 1:
        return False
    between = later[:first_use]
    return (
        any(does_work(statement) for statement in between)
        and not any(leaves(statement) for statement in between)
        and not any(reads_name(statement, handle) for statement in between)
    )


def statement_lists(function):
    """Yield every statement list of the function outside nested scopes, except a `try` body."""
    pending = [function]
    while pending:
        node = pending.pop()
        for field in ("body", "orelse", "finalbody"):
            block = getattr(node, field, None)
            if not isinstance(block, list):
                continue
            if not (field == "body" and isinstance(node, (ast.Try, getattr(ast, "TryStar", ast.Try)))):
                yield block
            pending.extend(statement for statement in block if not isinstance(statement, NESTED_SCOPES))
        pending.extend(getattr(node, "handlers", ()))
        pending.extend(getattr(node, "cases", ()))


def check(context):
    if exempt(context):
        return []
    found = []
    for function in functions_of(context.tree):
        for block in statement_lists(function):
            for index, statement in enumerate(block):
                if early_wait(block, index, statement):
                    subject = binding_of(statement)[1]
                    handle = wait_handle(subject)[0]
                    found.append(finding(context.path, RULE, handle, statement))
    return found
