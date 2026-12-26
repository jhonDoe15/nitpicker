import ast

from checks.common import dotted_name
from checks.loop_scope import FUNCTIONS, chain_from, in_loop_body
from smells.raising import never_returns

LOOPS = (ast.For, ast.AsyncFor, ast.While)
TRIES = (ast.Try, getattr(ast, "TryStar", ast.Try))
WITHS = (ast.With, ast.AsyncWith)
LEAVES, BREAKS, REPEATS, GOES_ON = "leaves", "breaks", "repeats", "goes on"
ENDS = (
    ((ast.Return, ast.Raise), LEAVES),
    (ast.Break, BREAKS),
    (ast.Continue, REPEATS),
)
SUPPRESSORS = {"contextlib.suppress", "suppress"}


def then(before, after):
    return (before - {GOES_ON}) | after if GOES_ON in before else before


def after_statements(statements, context):
    found = {GOES_ON}
    for statement in statements:
        if GOES_ON not in found:
            return found
        found = then(found, after_statement(statement, context))
    return found


def after_handlers(statement, context):
    return {
        end
        for handler in statement.handlers
        for end in after_statements(handler.body, context)
    }


def with_final(ends, statement, context):
    final = after_statements(statement.finalbody, context)
    return final if GOES_ON not in final else ends | (final - {GOES_ON})


def suppresses(statement, context):
    return any(
        isinstance(item.context_expr, ast.Call)
        and dotted_name(item.context_expr.func, context.aliases) in SUPPRESSORS
        for item in statement.items
    )


def after_with(statement, context):
    ends = after_statements(statement.body, context)
    return ends | {GOES_ON} if suppresses(statement, context) else ends


def before_final(statement, context):
    body = after_statements(statement.body, context)
    ends = then(body, after_statements(statement.orelse, context))
    return ends | after_handlers(statement, context)


def after_try(statement, context):
    return with_final(before_final(statement, context), statement, context)


def after_branches(statement, context):
    ends = set()
    while True:
        ends |= after_statements(statement.body, context)
        rest = statement.orelse
        if len(rest) != 1 or not isinstance(rest[0], ast.If):
            return ends | after_statements(rest, context)
        statement = rest[0]


def after_loop(statement, context):
    body = after_statements(statement.body, context)
    rest = after_statements(statement.orelse, context)
    return (body & {LEAVES}) | rest | {GOES_ON}


def after_cases(statement, context):
    ends = [after_statements(case.body, context) for case in statement.cases]
    return {GOES_ON}.union(*ends)


def after_statement(statement, context):
    for kinds, end in ENDS:
        if isinstance(statement, kinds):
            return {end}
    if isinstance(statement, ast.If):
        return after_branches(statement, context)
    if isinstance(statement, LOOPS):
        return after_loop(statement, context)
    if isinstance(statement, TRIES):
        return after_try(statement, context)
    if isinstance(statement, WITHS):
        return after_with(statement, context)
    if isinstance(statement, ast.Match):
        return after_cases(statement, context)
    if isinstance(statement, ast.Expr) and never_returns(statement.value, context, always_leaves):
        return {LEAVES}
    return {GOES_ON}


def always_leaves(statements, context):
    """Whether nothing that follows a block runs after it."""
    return GOES_ON not in after_statements(statements, context)


def rest_of_block(child, parent, context):
    for name in ("body", "orelse", "finalbody"):
        block = getattr(parent, name, None)
        if isinstance(block, list) and child in block:
            return after_statements(block[block.index(child) + 1 :], context)
    return None


def after_header(child, parent, context):
    if isinstance(parent, ast.If):
        return after_statement(parent, context)
    if isinstance(parent, ast.Match) and child is parent.subject:
        return after_cases(parent, context)
    if isinstance(parent, (ast.For, ast.AsyncFor)):
        return after_loop(parent, context)
    if isinstance(parent, WITHS):
        return after_with(parent, context)
    return {GOES_ON}


def around_try(ends, child, parent, context):
    if child in parent.body:
        rest = after_statements(parent.orelse, context)
        ends = then(ends, rest) | after_handlers(parent, context)
    if child in parent.finalbody:
        return then(ends, before_final(parent, context))
    return with_final(ends, parent, context)


def around(ends, child, parent, context):
    rest = rest_of_block(child, parent, context)
    if isinstance(parent, (ast.Return, ast.Raise)):
        return {LEAVES}
    ends = then(ends, after_header(child, parent, context) if rest is None else rest)
    if isinstance(parent, TRIES):
        return around_try(ends, child, parent, context)
    if isinstance(parent, WITHS) and suppresses(parent, context):
        return ends | {GOES_ON}
    return ends


def leaves_loops(node, context):
    chain = chain_from(node, context.parents)
    inside = True
    loops = []
    for child, parent in zip(chain, chain[1:]):
        inside = inside and not isinstance(parent, FUNCTIONS)
        if isinstance(parent, LOOPS) and in_loop_body(parent, child):
            if not inside or child is getattr(parent, "test", None):
                return False
            loops.append(parent)
    ends = {GOES_ON}
    for child, parent in zip(chain, chain[1:]):
        if not loops:
            return True
        ends = around(ends, child, parent, context)
        if parent is loops[0]:
            if ends & {REPEATS, GOES_ON}:
                return False
            loops.pop(0)
            ends = {GOES_ON if end == BREAKS else end for end in ends}
    return not loops
