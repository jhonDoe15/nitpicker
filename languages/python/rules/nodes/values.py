import ast


def is_none(node):
    return isinstance(node, ast.Constant) and node.value is None


def is_true(value):
    return isinstance(value, ast.Constant) and value.value is True


def is_singleton(node, value):
    return isinstance(node, ast.Constant) and node.value is value


def is_text(node):
    return isinstance(node, ast.Constant) and isinstance(node.value, str)


def constant_value(node):
    return node.value if isinstance(node, ast.Constant) else None


def keyword_value(call, keyword):
    return next((item.value for item in call.keywords if item.arg == keyword), None)


def unwrap_await(node):
    return node.value if isinstance(node, ast.Await) else node


def parsed_annotation(node):
    if isinstance(node, ast.Constant) and isinstance(node.value, str):
        try:
            return ast.parse(node.value, mode="eval").body
        except SyntaxError:
            return None
    return node


def sum_operands(node):
    if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
        return sum_operands(node.left) + sum_operands(node.right)
    return [node]
