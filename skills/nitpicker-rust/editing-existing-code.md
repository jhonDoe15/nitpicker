# Editing existing code

Read this when your change edits a function, type, file or module that existed before it.
Everything in [SKILL.md](SKILL.md) still applies to the lines you add.

- A file already over its line limit must not grow (`File grew from 325 to 329 lines`): put the new
  code in a new module. A folder at 6 `.rs` files fails on the 7th; put a new file in a submodule
  folder.
- A line over 120 characters may be edited while it gets no longer. Break it up when you need to
  add to it.
- A clippy or rustc finding is matched by its lint, its file, its message (numbers aside) and the
  text of its line, not by the line number. Any edit of that line makes it new: fix the lint when
  you touch the line. A copy of the legacy line is new too.
- `cargo fmt` formats whole files. A file that was unformatted before your change is held, but run
  `npx nitpicker --fix` only when you are ready to have the changed files reformatted; rewritten
  lines with legacy lint findings on them count as edited.
- A legacy `.unwrap()` outside tests may stay while you leave its line alone. When you edit that
  line, replace it with `?` or explicit handling.
- Moving a legacy function to another file brings all its findings back as new. Rename a function
  only in a change that leaves its body as it was.
