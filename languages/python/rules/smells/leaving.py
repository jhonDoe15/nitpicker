import ast

from checks.common import dotted_name
from checks.loop_scope import FUNCTIONS, ancestors, in_loop_body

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


def after_statements(statements, aliases):
    found = {GOES_ON}
    for statement in statements:
        if GOES_ON not in found:
            return found
        found = then(found, after_statement(statement, aliases))
    return found


def after_handlers(statement, aliases):
    return {
        end
        for handler in statement.handlers
        for end in after_statements(handler.body, aliases)
    }


def with_final(ends, statement, aliases):
    final = after_statements(statement.finalbody, aliases)
    return final if GOES_ON not in final else ends | (final - {GOES_ON})


def suppresses(statement, aliases):
    return any(
        isinstance(item.context_expr, ast.Call)
        and dotted_name(item.context_expr.func, aliases) in SUPPRESSORS
        for item in statement.items
    )


def after_with(statement, aliases):
    ends = after_statements(statement.body, aliases)
    return ends | {GOES_ON} if suppresses(statement, aliases) else ends


def before_final(statement, aliases):
    body = after_statements(statement.body, aliases)
    ends = then(body, after_statements(statement.orelse, aliases))
    return ends | after_handlers(statement, aliases)


def after_try(statement, aliases):
    return with_final(before_final(statement, aliases), statement, aliases)


def after_branches(statement, aliases):
    ends = set()
    while True:
        ends |= after_statements(statement.body, aliases)
        rest = statement.orelse
        if len(rest) != 1 or not isinstance(rest[0], ast.If):
            return ends | after_statements(rest, aliases)
        statement = rest[0]


def after_loop(statement, aliases):
    body = after_statements(statement.body, aliases)
    rest = after_statements(statement.orelse, aliases)
    return (body & {LEAVES}) | rest | {GOES_ON}


def after_cases(statement, aliases):
    ends = [after_statements(case.body, aliases) for case in statement.cases]
    return {GOES_ON}.union(*ends)


def after_statement(statement, aliases):
    for kinds, end in ENDS:
        if isinstance(statement, kinds):
            return {end}
    if isinstance(statement, ast.If):
        return after_branches(statement, aliases)
    if isinstance(statement, LOOPS):
        return after_loop(statement, aliases)
    if isinstance(statement, TRIES):
        return after_try(statement, aliases)
    if isinstance(statement, WITHS):
        return after_with(statement, aliases)
    if isinstance(statement, ast.Match):
        return after_cases(statement, aliases)
    return {GOES_ON}


def rest_of_block(child, parent, aliases):
    for name in ("body", "orelse", "finalbody"):
        block = getattr(parent, name, None)
        if isinstance(block, list) and child in block:
            return after_statements(block[block.index(child) + 1 :], aliases)
    return None


def after_header(child, parent, aliases):
    if isinstance(parent, ast.If):
        return after_statement(parent, aliases)
    if isinstance(parent, ast.Match) and child is parent.subject:
        return after_cases(parent, aliases)
    if isinstance(parent, (ast.For, ast.AsyncFor)):
        return after_loop(parent, aliases)
    if isinstance(parent, WITHS):
        return after_with(parent, aliases)
    return {GOES_ON}


def around_try(ends, child, parent, aliases):
    if child in parent.body:
        rest = after_statements(parent.orelse, aliases)
        ends = then(ends, rest) | after_handlers(parent, aliases)
    if child in parent.finalbody:
        return then(ends, before_final(parent, aliases))
    return with_final(ends, parent, aliases)


def around(ends, child, parent, aliases):
    rest = rest_of_block(child, parent, aliases)
    if isinstance(parent, (ast.Return, ast.Raise)):
        return {LEAVES}
    ends = then(ends, after_header(child, parent, aliases) if rest is None else rest)
    if isinstance(parent, TRIES):
        return around_try(ends, child, parent, aliases)
    if isinstance(parent, WITHS) and suppresses(parent, aliases):
        return ends | {GOES_ON}
    return ends


def leaves_loops(node, parents, aliases):
    chain = ancestors(node, parents)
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
        ends = around(ends, child, parent, aliases)
        if parent is loops[0]:
            if ends & {REPEATS, GOES_ON}:
                return False
            loops.pop(0)
            ends = {GOES_ON if end == BREAKS else end for end in ends}
    return not loops
