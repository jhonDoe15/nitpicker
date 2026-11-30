import ast

from checks.common import finding
from processes.subprocess_calls import (
    command_node,
    resolve_expr,
    subprocess_calls,
)
from security.resolve.calls import dict_entries, keyword_entries
from security.support import exempt

RULE = "jvm-heap-without-goal"
GUARDED = True
CEILINGS = ("-Xmx", "-XX:MaxRAMPercentage=", "-XX:MaxRAM=")
GOALS = ("-XX:GCTimeRatio=", "-XX:SoftMaxHeapSize=", "-XX:MaxHeapFreeRatio=")
OPTION_VARIABLES = {"JAVA_TOOL_OPTIONS", "JDK_JAVA_OPTIONS", "_JAVA_OPTIONS"}
LOOPS = (ast.For, ast.AsyncFor, ast.While)
COMPREHENSIONS = (ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)
FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef)
# Calls that run their callable argument once per item or task.
STEPS = {"map", "imap", "imap_unordered", "starmap", "submit", "apply_async", "map_async", "run_in_executor", "to_thread", "create_task", "ensure_future", "gather"}


def constant_words(node, where):
    resolved, place = resolve_expr(node, where)
    if isinstance(resolved, ast.Constant) and isinstance(resolved.value, str):
        return resolved.value.split()
    if isinstance(resolved, ast.JoinedStr):
        return [
            word
            for part in resolved.values
            if isinstance(part, ast.Constant) and isinstance(part.value, str)
            for word in part.value.split()
        ]
    if isinstance(resolved, (ast.List, ast.Tuple)):
        return [word for el in resolved.elts for word in constant_words(el, place)]
    if isinstance(resolved, ast.BinOp) and isinstance(resolved.op, ast.Add):
        return constant_words(resolved.left, place) + constant_words(resolved.right, place)
    return []


def command_words(call, name, where):
    if name.endswith("create_subprocess_exec"):
        return [word for arg in call.args for word in constant_words(arg, where)]
    return constant_words(command_node(call, name), where)


def is_java(words):
    return any(
        word == "java" or word.endswith("/bin/java") or word.endswith("\\bin\\java.exe")
        for word in words
    )


def ceiling_without_goal(words):
    return any(w.startswith(CEILINGS) or any(c in w for c in CEILINGS) for w in words) and not any(
        goal in w for w in words for goal in GOALS
    )


def option_words(call, where):
    words = []
    entries = keyword_entries(call.keywords, where)
    for key, value, place in entries.items:
        if key != "env":
            continue
        for name, item, item_place in dict_entries(value, place).items:
            if name in OPTION_VARIABLES:
                words.extend(constant_words(item, item_place))
    return words


def misses_goal(call, name, where):
    flags = option_words(call, where)
    words = command_words(call, name, where)
    if is_java(words):
        flags = flags + words
    return ceiling_without_goal(flags)


def called_name(node):
    if isinstance(node, ast.Name):
        return node.id
    if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name) and node.value.id in {"self", "cls"}:
        return node.attr
    return None


def within_repetition(node, context):
    current = node
    while id(current) in context.parents:
        parent = context.parents[id(current)]
        if isinstance(parent, LOOPS):
            if current is not getattr(parent, "iter", None) and current is not getattr(parent, "test", None):
                return True
        elif isinstance(parent, ast.comprehension):
            owner = context.parents.get(id(parent))
            first = owner is not None and owner.generators[0] is parent
            if not (first and current is parent.iter):
                return True
        elif isinstance(parent, COMPREHENSIONS):
            return True
        elif isinstance(parent, ast.Lambda) and passed_to_step(parent, context):
            return True
        current = parent
    return False


def passed_to_step(node, context):
    parent = context.parents.get(id(node))
    return (
        isinstance(parent, ast.Call)
        and node is not parent.func
        and isinstance(parent.func, ast.Attribute)
        and parent.func.attr in STEPS
    )


def enclosing_function(node, context):
    current = context.parents.get(id(node))
    while current is not None and not isinstance(current, FUNCTIONS):
        current = context.parents.get(id(current))
    return current


def function_repeated(function, context):
    for node in ast.walk(context.tree):
        if isinstance(node, ast.Call) and called_name(node.func) == function.name:
            if within_repetition(node, context):
                return True
        if isinstance(node, ast.Call) and node.func is not None:
            for arg in node.args:
                if called_name(arg) == function.name and passed_to_step(arg, context):
                    return True
    return False


def starts_repeatedly(node, context):
    if within_repetition(node, context):
        return True
    function = enclosing_function(node, context)
    return function is not None and function_repeated(function, context)


def check(context):
    if exempt(context):
        return []
    found = []
    for node, call, where, name in subprocess_calls(context):
        if misses_goal(call, name, where) and starts_repeatedly(node, context):
            found.append(finding(context.path, RULE, name, node))
    return found
