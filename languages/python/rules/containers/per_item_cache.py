import ast

from checks.common import finding
from checks.loop_scope import ancestors, enclosing_loop
from security.support import exempt

RULE = "per-item-cache-growth"
GUARDED = True
DICT_FACTORIES = {"dict", "defaultdict", "OrderedDict", "WeakKeyDictionary", "WeakValueDictionary"}
SHRINKS = {"pop", "popitem", "clear"}
GROWS = {"setdefault"}
LITERALS = (ast.List, ast.Tuple, ast.Set)
SMALL = 8


def is_new_dict(node):
    if isinstance(node, ast.Dict):
        return not node.keys
    if not isinstance(node, ast.Call):
        return False
    func = node.func
    name = func.id if isinstance(func, ast.Name) else getattr(func, "attr", None)
    return name in DICT_FACTORIES


def declared_value(statement):
    if isinstance(statement, ast.Assign) and len(statement.targets) == 1:
        return statement.targets[0], statement.value
    if isinstance(statement, ast.AnnAssign) and statement.value is not None:
        return statement.target, statement.value
    return None, None


def exported_names(tree):
    names = set()
    for statement in tree.body:
        target, value = declared_value(statement)
        if isinstance(target, ast.Name) and target.id == "__all__" and isinstance(value, (ast.List, ast.Tuple)):
            names.update(item.value for item in value.elts if isinstance(item, ast.Constant))
    return names


def is_self_field(node, name):
    return (
        isinstance(node, ast.Attribute)
        and node.attr == name
        and isinstance(node.value, ast.Name)
        and node.value.id == "self"
    )


def module_caches(tree):
    exported = exported_names(tree)
    for statement in tree.body:
        target, value = declared_value(statement)
        if isinstance(target, ast.Name) and target.id not in exported and is_new_dict(value):
            yield tree, target, lambda node, name=target.id: isinstance(node, ast.Name) and node.id == name


def field_caches(tree):
    for owner in ast.walk(tree):
        if not isinstance(owner, ast.ClassDef):
            continue
        for method in owner.body:
            if not (isinstance(method, ast.FunctionDef) and method.name == "__init__"):
                continue
            for statement in method.body:
                target, value = declared_value(statement)
                if isinstance(target, ast.Attribute) and is_self_field(target, target.attr) and is_new_dict(value):
                    yield owner, target, lambda node, name=target.attr: is_self_field(node, name)


def classify(owner, declaration, matches, parents):
    # A reference is a use when it is only subscripted or has a method called on it;
    # any other reference (passed on, returned, reassigned) means the cache escapes.
    uses, escapes = [], 0
    for node in ast.walk(owner):
        if node is declaration or not matches(node):
            continue
        parent = parents.get(id(node))
        if isinstance(parent, ast.Subscript) and parent.value is node:
            uses.append(parent)
        elif isinstance(parent, ast.Attribute) and parent.value is node:
            uses.append(parent)
        else:
            escapes += 1
    return uses, escapes


def loop_names(loop):
    return {node.id for node in ast.walk(loop.target) if isinstance(node, ast.Name)}


def reads_loop_item(key, names):
    return any(isinstance(node, ast.Name) and node.id in names for node in ast.walk(key))


def small_range(loop):
    call = loop.iter
    return (
        isinstance(call, ast.Call)
        and isinstance(call.func, ast.Name)
        and call.func.id == "range"
        and call.args
        and all(isinstance(arg, ast.Constant) and isinstance(arg.value, int) for arg in call.args)
        and max(arg.value for arg in call.args) <= SMALL
    )


def is_item_loop(loop):
    return (
        isinstance(loop, (ast.For, ast.AsyncFor))
        and not isinstance(loop.iter, LITERALS)
        and not small_range(loop)
    )


def inside(loop, node, parents):
    return any(link is stmt for link in ancestors(node, parents) for stmt in loop.body)


def method_call(use, parents):
    call = parents.get(id(use))
    return call if isinstance(call, ast.Call) and call.func is use else None


def growth_of(use, parents):
    """Return (node, key) when the use adds one entry, else None."""
    if isinstance(use, ast.Subscript) and isinstance(use.ctx, ast.Store):
        return use, use.slice
    if isinstance(use, ast.Attribute) and use.attr in GROWS:
        call = method_call(use, parents)
        if call is not None and call.args:
            return call, call.args[0]
    return None


def shrinks(use, parents):
    if isinstance(use, ast.Subscript):
        return isinstance(use.ctx, ast.Del)
    return use.attr in SHRINKS


def key_of_read(use, parents):
    if isinstance(use, ast.Subscript) and isinstance(use.ctx, ast.Load):
        return use.slice
    if isinstance(use, ast.Attribute) and use.attr == "get":
        call = method_call(use, parents)
        if call is not None and call.args:
            return call.args[0]
    return None


def reads_back(uses, growth_node, key, parents):
    wanted = ast.dump(key)
    end = (growth_node.end_lineno, growth_node.end_col_offset)
    for use in uses:
        read = key_of_read(use, parents)
        if read is not None and (use.lineno, use.col_offset) > end and ast.dump(read) == wanted:
            return True
    return False


def growing_cache(owner, declaration, matches, context):
    parents = context.parents
    uses, escapes = classify(owner, declaration, matches, parents)
    if escapes or not uses or any(shrinks(use, parents) for use in uses):
        return []
    found = []
    for use in uses:
        growth = growth_of(use, parents)
        if growth is None:
            continue
        node, key = growth
        loop = enclosing_loop(node, parents)
        if (
            loop is not None
            and is_item_loop(loop)
            and reads_loop_item(key, loop_names(loop))
            and all(inside(loop, other, parents) for other in uses)
            and reads_back(uses, node, key, parents)
        ):
            found.append(node)
    return found


def check(context):
    if exempt(context):
        return []
    found = []
    for caches in (module_caches, field_caches):
        for owner, declaration, matches in caches(context.tree):
            subject = ast.unparse(declaration)
            for node in growing_cache(owner, declaration, matches, context):
                found.append(finding(context.path, RULE, subject, node))
    return found
