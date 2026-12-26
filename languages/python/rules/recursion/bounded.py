"""Cycles of calls that count a parameter up and leave at a fixed limit."""

import ast

from checks.common import dotted_name
from checks.loop_scope import chain_from
from collections import Counter
from nodes.enclosing import enclosing_function_in
from sharing.values import binds_locally
from smells.leaving import always_leaves

MAX_FRAMES = 500
NESTING = (ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp, ast.Lambda)
PAST_LIMIT = (ast.Gt, ast.GtE)
BELOW_LIMIT = (ast.Lt, ast.LtE)


def module_numbers(tree):
    """The numbers that the module gives a name once."""
    stores = Counter(
        node.id for node in ast.walk(tree) if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Store)
    )
    found = {}
    for statement in tree.body:
        targets = statement.targets if isinstance(statement, ast.Assign) else [getattr(statement, "target", None)]
        value = getattr(statement, "value", None)
        if len(targets) == 1 and isinstance(targets[0], ast.Name) and isinstance(value, ast.Constant):
            found[targets[0].id] = value.value
    return {name: number for name, number in found.items() if stores[name] == 1}


def parameters(function, is_method):
    every = function.args.posonlyargs + function.args.args
    return [argument.arg for argument in (every[1:] if is_method else every)]


def given_for(call, function, name, is_method):
    """What a call passes for a parameter; None when it leaves it out or hides it in a star."""
    if any(isinstance(argument, ast.Starred) for argument in call.args):
        return None
    named = [keyword.value for keyword in call.keywords if keyword.arg == name]
    if named or any(keyword.arg is None for keyword in call.keywords):
        return named[0] if len(named) == 1 else None
    names = parameters(function, is_method)
    at = names.index(name) if name in names else len(call.args)
    return call.args[at] if at < len(call.args) else None


def step_from(node, name):
    """How far a value lies above the counter: 0 for `depth`, 1 for `depth + 1`."""
    if isinstance(node, ast.Name):
        return 0 if node.id == name else None
    if not (isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add)):
        return None
    for counter, step in ((node.left, node.right), (node.right, node.left)):
        if isinstance(counter, ast.Name) and counter.id == name and isinstance(step, ast.Constant):
            return step.value if type(step.value) is int and step.value > 0 else None
    return None


class Limits:
    def __init__(self, context):
        self.context, self.parents, self.aliases = context, context.parents, context.aliases
        self.numbers = module_numbers(context.tree)
        self.highest = MAX_FRAMES

    def number_of(self, name):
        if binds_locally(enclosing_function_in(name, self.parents), name.id):
            return None
        dotted = dotted_name(name, self.aliases)
        if name.id in self.numbers or dotted in (None, name.id):
            return self.numbers.get(name.id)
        place = self.context.project.locate(dotted)
        owner = self.context.project.contexts.get(place[0]) if place else None
        if owner is None:
            return None
        numbers = self.context.project.memo(
            ("module-numbers", owner.path), lambda _: module_numbers(owner.tree)
        )
        return numbers.get(place[1])

    def is_limit(self, node):
        value = node.value if isinstance(node, ast.Constant) else None
        if isinstance(node, ast.Name):
            value = self.number_of(node)
        return type(value) is int and value <= self.highest

    def compares(self, node, name, orders):
        if not isinstance(node, ast.Compare) or len(node.ops) != 1:
            return False
        left, right = node.left, node.comparators[0]
        mirrored = BELOW_LIMIT if orders is PAST_LIMIT else PAST_LIMIT
        return (
            isinstance(node.ops[0], orders) and step_from(left, name) is not None and self.is_limit(right)
        ) or (
            isinstance(node.ops[0], mirrored) and step_from(right, name) is not None and self.is_limit(left)
        )

    def true_past(self, test, name):
        """Whether the test holds for every counter past the limit."""
        if isinstance(test, ast.BoolOp) and isinstance(test.op, ast.Or):
            return any(self.true_past(value, name) for value in test.values)
        if isinstance(test, ast.UnaryOp) and isinstance(test.op, ast.Not):
            return self.false_past(test.operand, name)
        return self.compares(test, name, PAST_LIMIT) or self.compares_once(test, name, ast.NotEq)

    def compares_once(self, test, name, order):
        is_order = isinstance(test, ast.Compare) and len(test.ops) == 1 and isinstance(test.ops[0], order)
        return is_order and step_from(test.left, name) is not None and self.is_limit(test.comparators[0])

    def false_past(self, test, name):
        """Whether the test fails for every counter past the limit."""
        if isinstance(test, ast.BoolOp) and isinstance(test.op, ast.And):
            return any(self.false_past(value, name) for value in test.values)
        if isinstance(test, ast.UnaryOp) and isinstance(test.op, ast.Not):
            return self.true_past(test.operand, name)
        return self.compares(test, name, BELOW_LIMIT) or self.compares_once(test, name, ast.Eq)

    def skips_after(self, statement, name):
        return (
            isinstance(statement, ast.If)
            and always_leaves(statement.body, self.context)
            and self.true_past(statement.test, name)
        )

    def held_by(self, parent, child, name):
        if isinstance(parent, (ast.If, ast.IfExp)) and child is not parent.test:
            body = parent.body if isinstance(parent.body, list) else [parent.body]
            holds = self.false_past if child in body else self.true_past
            if holds(parent.test, name):
                return True
        if isinstance(parent, ast.BoolOp):
            holds = self.false_past if isinstance(parent.op, ast.And) else self.true_past
            before = parent.values[: parent.values.index(child)] if child in parent.values else []
            return any(holds(value, name) for value in before)
        for field in ("body", "orelse", "finalbody"):
            statements = getattr(parent, field, None)
            if isinstance(statements, list) and child in statements:
                earlier = statements[: statements.index(child)]
                return any(self.skips_after(statement, name) for statement in earlier)
        return False

    def guards(self, call, function, name):
        """Whether the call only runs while the counter is below its limit."""
        chain = chain_from(call, self.parents)
        inside = chain[: chain.index(function) + 1]
        return any(
            self.held_by(parent, child, name) for child, parent in zip(inside, inside[1:])
        )


def is_steady(function, name):
    """Whether the name means the parameter everywhere in the function."""
    counted = sum(isinstance(node, ast.arg) and node.arg == name for node in ast.walk(function))
    return counted == 1 and not any(
        (isinstance(node, ast.Name) and node.id == name and not isinstance(node.ctx, ast.Load))
        or (isinstance(node, (ast.ExceptHandler, ast.MatchAs, ast.MatchStar)) and node.name == name)
        or (isinstance(node, ast.MatchMapping) and node.rest == name)
        for node in ast.walk(function)
    )


def frames_of(cycle, parents):
    """How many stack frames one turn takes: its functions, and one for each comprehension around a call."""
    functions = {id(function) for edge in cycle for function in edge[:2]}
    nested = sum(
        any(isinstance(outer, NESTING) for outer in chain_from(reference, parents)[1:]) for _, _, reference in cycle
    )
    return len(functions) + nested


def has_cycle(pairs):
    """Whether edges between functions, as pairs of ids, lead back to where they start."""
    left = set(pairs)
    while left:
        targets = {target for _, target in left}
        kept = {(source, target) for source, target in left if source in targets}
        if kept == left:
            return True
        left = kept
    return False


class Counted:
    """The edges of one cycle, followed from a parameter that may count its calls."""

    def __init__(self, edges, calls, limits, is_method):
        self.edges, self.calls, self.limits, self.is_method = edges, calls, limits, is_method

    def handed_on(self, edge, name):
        """The parameter of the target that gets the counter, and by how much it grew."""
        source, target, reference = edge
        call = self.calls.get(id(reference))
        if call is None or not is_steady(source, name):
            return None
        method = self.is_method(target) and isinstance(reference, ast.Attribute)
        names = parameters(target, method) + [each.arg for each in target.args.kwonlyargs]
        steps = [
            (each, step_from(given_for(call, target, each, method), name)) for each in names
        ]
        found = [(each, step) for each, step in steps if step is not None]
        return found[0] if len(found) == 1 else None

    def is_bounded_from(self, function, name):
        counters = {id(function): name}
        pending = [function]
        standing, unguarded = [], []
        while pending:
            source = pending.pop()
            counter = counters[id(source)]
            for edge in self.edges:
                if edge[0] is not source:
                    continue
                handed = self.handed_on(edge, counter)
                target = edge[1]
                if handed is None or counters.get(id(target), handed[0]) != handed[0]:
                    return False
                if id(target) not in counters:
                    counters[id(target)] = handed[0]
                    pending.append(target)
                pair = (id(source), id(target))
                if handed[1] == 0:
                    standing.append(pair)
                if not self.limits.guards(self.calls[id(edge[2])], source, counter):
                    unguarded.append(pair)
        return not has_cycle(standing) and not has_cycle(unguarded)

    def is_bounded(self):
        function = self.edges[0][0]
        arguments = function.args
        names = arguments.posonlyargs + arguments.args + arguments.kwonlyargs
        return any(self.is_bounded_from(function, each.arg) for each in names)


def without_bounded(edges, reach, context, is_method):
    """The edges that are left when every cycle that stops at a fixed depth is taken out."""
    cycles = {}
    for edge in edges:
        source, target = id(edge[0]), id(edge[1])
        if source in reach(target):
            members = frozenset(each for each in reach(source) if source in reach(each))
            cycles.setdefault(members, []).append(edge)
    if not cycles:
        return edges
    calls = {id(node.func): node for node in ast.walk(context.tree) if isinstance(node, ast.Call)}
    limits = Limits(context)
    bounded = set()
    for cycle in cycles.values():
        limits.highest = MAX_FRAMES // frames_of(cycle, context.parents)
        if Counted(cycle, calls, limits, is_method).is_bounded():
            bounded.update(id(edge[2]) for edge in cycle)
    return [edge for edge in edges if id(edge[2]) not in bounded]
