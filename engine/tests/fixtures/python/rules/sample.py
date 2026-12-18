def evaluate(raw: str) -> object:
    return eval(raw)


def duplicate_a(values: list[int]) -> int:
    total = 0
    for item in values:
        if item > 0:
            total += item * 2
        else:
            total -= item
    return total


def duplicate_b(values: list[int]) -> int:
    total = 0
    for item in values:
        if item > 0:
            total += item * 2
        else:
            total -= item
    return total
