import io
from typing import Protocol


class Span(Protocol):
    lineno: int
    col_offset: int
    end_lineno: int | None
    end_col_offset: int | None


class SourceLines:
    def __init__(self, text: str) -> None:
        kept_ends = io.StringIO(text, newline="")
        self.ignoring_form_feeds = [line.encode() for line in kept_ends]
        self.all_boundaries = text.splitlines(keepends=True)

    def segment(self, node: Span) -> str | None:
        if node.end_lineno is None or node.end_col_offset is None:
            return None
        lines = self.ignoring_form_feeds
        first, last = node.lineno - 1, node.end_lineno - 1
        if first == last:
            return lines[first][node.col_offset : node.end_col_offset].decode()
        head = lines[first][node.col_offset :]
        tail = lines[last][: node.end_col_offset]
        return b"".join([head, *lines[first + 1 : last], tail]).decode()
