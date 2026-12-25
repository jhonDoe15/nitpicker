import io


class SourceLines:
    def __init__(self, text):
        self.ignoring_form_feeds = [line.encode() for line in io.StringIO(text, newline="")]
        self.all_boundaries = text.splitlines(keepends=True)

    def segment(self, node):
        if getattr(node, "end_col_offset", None) is None:
            return None
        lines = self.ignoring_form_feeds
        first, last = node.lineno - 1, node.end_lineno - 1
        if first == last:
            return lines[first][node.col_offset:node.end_col_offset].decode()
        head = lines[first][node.col_offset:]
        tail = lines[last][:node.end_col_offset]
        return b"".join([head, *lines[first + 1:last], tail]).decode()
