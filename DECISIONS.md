# Decisions: nitpicker

Why things at the root of this repository are the way they are. Read the entry before changing what it covers, and argue with that entry. Change an entry's status instead of deleting it.

## Split docs/internals.md by directory

- **Status:** Proposed, 2026-12-10.
- **Decision:** Move each per-directory section of `docs/internals.md` into the directory it describes, and link each from the map.
- **Why:** The file is about 800 KB, and each section is about one directory, so nobody needs all of it at once. It also has two headings twice: "JavaScript preset" with the same text, and "Java preset" with different text. The alternative is the current state: one file, with a map line per section.
- **Source:** `docs/internals.md`.
- **Revisit if:** the maintainer accepts or rejects it.

## engine/ has its own map; no other directory does

- **Status:** Adopted, 2026-12-10.
- **Decision:** `engine/AGENTS.md` maps the sections of `engine/README.md`. Docs in every other directory are linked straight from the root map.
- **Why:** `engine/README.md` has 14 sections that are read one at a time, and listing them at the root would crowd the root map. The other directories have one or two docs each and no rules of their own.
- **Source:** `engine/README.md`; `AGENTS.md`.
- **Revisit if:** another directory gains rules of its own, or more docs than fit in a line or two.

## No CONTEXT.md or TESTING.md at the root

- **Status:** Adopted, 2026-12-10.
- **Decision:** The repository layout stays in the "Repository layout" section of `CONTRIBUTING.md`, and the test instructions stay in its "Running the checks" section.
- **Why:** Both sections are complete, and a second file would repeat them.
- **Source:** `CONTRIBUTING.md`.
- **Revisit if:** `CONTRIBUTING.md` is split up.

## AGENTS.md holds the map and no rules of its own

- **Status:** Adopted, 2026-12-10.
- **Decision:** The root `AGENTS.md` says where to read. The rules for changing this repository stay in `CONTRIBUTING.md` and `docs/mindset.md`.
- **Why:** Each rule is then written in one place. The alternative, copying the main rules into `AGENTS.md` so they load for every agent, would let the two copies drift apart.
- **Source:** `CONTRIBUTING.md`; `docs/mindset.md`.
- **Revisit if:** agents keep making a mistake that those two files already warn about.
