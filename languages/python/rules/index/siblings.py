"""Modules that a script imports by their bare name, because Python puts the folder of the script on the path."""

import ast
import os
import sys


def folders_of(path):
    folder = os.path.dirname(path)
    while True:
        yield folder
        above = os.path.dirname(folder)
        if above == folder:
            return
        folder = above


def defined_names(tree):
    names = set()
    for node in tree.body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            names.add(node.name)
        targets = node.targets if isinstance(node, ast.Assign) else [getattr(node, "target", None)]
        names.update(target.id for target in targets if isinstance(target, ast.Name))
    return names


def beside(node, importer, contexts):
    """The module of that name in the folder of the importer or above it, when it defines what is imported."""
    for folder in folders_of(importer):
        path = os.path.join(folder, f"{node.module}.py")
        if path != importer and path in contexts and os.path.join(folder, "__init__.py") not in contexts:
            wanted = {alias.name for alias in node.names}
            return path if wanted <= defined_names(contexts[path].tree) else None
    return None


def is_bare(node, project):
    return (
        isinstance(node, ast.ImportFrom)
        and node.level == 0
        and "." not in node.module
        and node.module not in sys.stdlib_module_names
        and node.module not in project.names
    )


def link_siblings(project):
    """Gives names imported from a module beside a script the full name of that module."""
    for importer, context in project.contexts.items():
        for node in context.tree.body:
            path = beside(node, importer, project.contexts) if is_bare(node, project) else None
            for alias in node.names if path is not None else []:
                name = alias.asname or alias.name
                context.aliases[0][name] = f"{project.module_name(path)}.{alias.name}"
