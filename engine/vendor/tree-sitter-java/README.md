# tree-sitter-java with the Java 25 forms

[tree-sitter-java](https://github.com/tree-sitter/tree-sitter-java) 0.23.5 (MIT, see `LICENSE`), whose published
grammar cannot read two forms of Java 25. `grammar.js` differs from the upstream file in two places:

- `module_import_declaration` is new: `import module java.base;`. It is a kind of its own, so that code reading
  `import_declaration` does not take it for an import of a class.
- `constructor_body` takes statements before `this(...)` and `super(...)`, not only after them.

Everything else parses into the same tree as before. `src/` is generated; after an edit of `grammar.js`, run
tree-sitter CLI 0.24.7 in this folder and commit the new `src/parser.c`:

```sh
npx tree-sitter-cli@0.24.7 generate --abi 14
```
