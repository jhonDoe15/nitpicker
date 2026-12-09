# Decisions: nitpicker

Why things at the root of this repository are the way they are. Read the entry before changing what it covers, and argue with that entry. Change an entry's status instead of deleting it.

## The root AGENTS.md holds only the map

- **Status:** Adopted, 2026-12-09.
- **Decision:** `AGENTS.md` lists where to read and has no rules of its own.
- **Why:** The rules for changing this repository are already in `CONTRIBUTING.md` and `docs/mindset.md`, and copying them would put the same fact in two places. No record of agent mistakes in this repository was available to derive agent-only rules from.
- **Source:** The doc-map trial of 2026-12-09; `CONTRIBUTING.md`; `docs/mindset.md`.
- **Revisit if:** agents keep making a mistake here that neither file prevents.

## No root CONTEXT.md or TESTING.md; that content stays in CONTRIBUTING.md

- **Status:** Adopted, 2026-12-09.
- **Decision:** The repository layout and the test instructions stay in the "Repository layout", "Running the checks" and "Which tests a pull request runs" sections of `CONTRIBUTING.md`. The map points there.
- **Why:** Those sections are complete and current. Splitting them into `CONTEXT.md` and `TESTING.md` would move text out of a file the maintainer wrote, which needs his approval, and the alternative of copying them would duplicate it.
- **Source:** The doc-map trial of 2026-12-09; `CONTRIBUTING.md`.
- **Revisit if:** the maintainer wants each kind of content in its own file.

## Per-directory internals stay in docs/internals.md

- **Status:** Adopted, 2026-12-09.
- **Decision:** `docs/internals.md` keeps its one section per directory (`core/`, `shared/`, each language). `core/`, `shared/` and `languages/` get no docs of their own, and the root map points to `docs/internals.md`.
- **Why:** The linked-map rule would place each section in its own directory. Moving them is a large change to an existing doc and needs the maintainer's approval. Until then one long file is linked once, from the root.
- **Source:** The doc-map trial of 2026-12-09; `docs/internals.md`.
- **Revisit if:** the maintainer agrees to move each section to the directory it describes.

## Infer is not integrated

- **Status:** Rejected, 2026-12-09 (recorded here; the evaluation is older).
- **Decision:** nitpicker does not run Infer.
- **Why:** Its prebuilt release links a GPL-3.0-or-later library into its Java analyzer, the Java checks it adds are narrow, and its finding identity is too coarse to use as it is.
- **Source:** `docs/infer-evaluation.md`.
- **Revisit if:** the licence, the checks or the finding identity change.

## BlockHound is not integrated

- **Status:** Rejected, 2026-12-09 (recorded here; the evaluation is older).
- **Decision:** nitpicker does not run BlockHound. A project can add it as its own opt-in.
- **Why:** It only reports blocking calls that a test actually executes, and it needs settings in the project's own test setup.
- **Source:** `docs/blockhound-evaluation.md`.
- **Revisit if:** see the evaluation's own conclusions.
