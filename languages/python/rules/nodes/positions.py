def position(node):
    return (node.lineno, node.col_offset)


def position_or_zero(node):
    return (getattr(node, "lineno", 0), getattr(node, "col_offset", 0))
