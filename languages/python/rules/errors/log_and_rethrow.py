import ast

from checks.common import finding
from errors.logged_errors import (
    ERROR_METHODS,
    carries_exception,
    is_log_method,
    subject_of,
)
from nodes.names import is_name, names_in

RULE = "log-and-rethrow"
LOG_METHODS = ERROR_METHODS | {"exception", "fatal"}
LEAVING = (ast.Return, ast.Break, ast.Continue)


def is_failure_log(statement, aliases):
    return (
        isinstance(statement, ast.Expr)
        and isinstance(statement.value, ast.Call)
        and is_log_method(statement.value, aliases, LOG_METHODS)
    )


def mentions_error(call, name):
    return carries_exception(call) or (name is not None and name in names_in(call))


def wraps(node, name):
    return isinstance(node, ast.Call) and any(
        is_name(argument, name) for argument in node.args
    )


def raises_error(statement, name):
    if not isinstance(statement, ast.Raise):
        return False
    if statement.exc is None:
        return True
    return name is not None and (
        is_name(statement.exc, name)
        or is_name(statement.cause, name)
        or wraps(statement.exc, name)
    )


def rethrows_after(statements, name):
    for statement in statements:
        if raises_error(statement, name):
            return True
        if isinstance(statement, LEAVING):
            return False
    return False


def log_and_rethrow_findings(handler, context, reported):
    found = []
    for index, statement in enumerate(handler.body):
        if (
            is_failure_log(statement, context.aliases)
            and mentions_error(statement.value, handler.name)
            and rethrows_after(handler.body[index + 1 :], handler.name)
            and id(statement.value) not in reported
        ):
            reported.add(id(statement.value))
            found.append(
                finding(
                    context.path, RULE, subject_of(statement.value), statement.value
                )
            )
            break
    return found
