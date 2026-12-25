import ast

INITIALIZERS = {"__init__.py", "__init__.pyi"}
EXPORT_LIST = "__all__"


def is_all_assignment(node: ast.stmt) -> bool:
    return (
        isinstance(node, ast.Assign)
        and isinstance(node.value, (ast.List, ast.Tuple))
        and any(
            isinstance(target, ast.Name) and target.id == EXPORT_LIST
            for target in node.targets
        )
    )


def exported_names(tree: ast.Module) -> list[str]:
    return [
        item.value
        for node in tree.body
        if isinstance(node, ast.Assign) and is_all_assignment(node)
        if isinstance(node.value, (ast.List, ast.Tuple))
        for item in node.value.elts
        if isinstance(item, ast.Constant) and isinstance(item.value, str)
    ]


def exports_of(tree: ast.Module, relative: str) -> list[dict[str, object]]:
    initializer = relative.rsplit("/", 1)[-1] in INITIALIZERS
    names = exported_names(tree) if initializer else []
    if not names:
        return []
    export = {"level": 1, "module": None, "names": names}
    return [{**export, "typeOnly": True, "exported": True}]
