_TOKENS = {}


def lint_all(files):
    for file in files:
        _TOKENS[file.path] = tokenize(file.text)
        lint(file, _TOKENS[file.path])
        _TOKENS.pop(file.path)
