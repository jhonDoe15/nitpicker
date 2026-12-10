class ParseError(Exception):
    pass


def parse(text: str) -> None:
    try:
        int(text)
    except ValueError as error:
        raise ParseError(text) from error
