# Decisions: nitpicker

Why things at the root of this repository are the way they are. Read the entry before changing what it covers, and argue with that entry. Change an entry's status instead of deleting it.

## AGENTS.md distils the core rules; the detail stays where it is

- **Status:** Adopted, 2026-12-15.
- **Decision:** `AGENTS.md` states each core rule in one line. The reasons, exceptions and commands stay in `docs/mindset.md` and `CONTRIBUTING.md`.
- **Why:** `AGENTS.md` is the file an agent is sure to read, and the other two are seldom opened unprompted. The alternative, leaving the rules only in those two files, relies on an agent opening them.
- **Source:** `docs/mindset.md`; `CONTRIBUTING.md`.
- **Revisit if:** a line in `AGENTS.md` and the doc it came from disagree. The doc is right, and the line gets fixed.

## A map of every doc in AGENTS.md

- **Status:** Rejected, 2026-12-15.
- **Decision:** `AGENTS.md` does not list the repository's docs or their sections. It names a doc only where a rule cannot be followed without it, or where the doc must be read before work starts.
- **Why:** A full list ran to 76 lines and repeated what the folder listing and each doc's own headings already show, and every agent would load it on every task.
- **Source:** `AGENTS.md`.
- **Revisit if:** agents keep missing a doc that they needed and that no rule names.

## No CONTEXT.md or TESTING.md at the root

- **Status:** Adopted, 2026-12-10.
- **Decision:** The repository layout stays in the "Repository layout" section of `CONTRIBUTING.md`, and the test instructions stay in its "Running the checks" section.
- **Why:** Both sections are complete, and a second file would repeat them.
- **Source:** `CONTRIBUTING.md`.
- **Revisit if:** `CONTRIBUTING.md` is split up.

## Split docs/internals.md by directory

- **Status:** Proposed, 2026-12-10.
- **Decision:** Move each per-directory section of `docs/internals.md` into the directory it describes.
- **Why:** The file is about 800 KB, and each section is about one directory, so nobody needs all of it at once. It also has two headings twice: "JavaScript preset" with the same text, and "Java preset" with different text. The alternative is the current state: one file.
- **Source:** `docs/internals.md`.
- **Revisit if:** the maintainer accepts or rejects it.
