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

## One map at the root; no AGENTS.md below it

- **Status:** Adopted, 2026-12-10.
- **Decision:** The root `AGENTS.md` links straight to every doc in the repository, including READMEs several directories down. No other directory has an `AGENTS.md`.
- **Why:** No directory below the root has rules of its own for agents, and each has one or two docs. A first attempt gave every level its own map and produced 16 files that only pointed at one other file.
- **Source:** The doc-map trial of 2026-12-09 and 2026-12-10, on the `docs-map-trial` branch.
- **Revisit if:** a directory gains rules of its own, or the root map outgrows one screen of grouped lines.

## docs/internals.md stays one file

- **Status:** Adopted, 2026-12-10.
- **Decision:** `docs/internals.md` keeps its one section per directory. The root map points to it once.
- **Why:** It is read on demand, not loaded for every task, so its length costs nothing until someone needs it, and a reader looks up one section at a time by searching.
- **Source:** The doc-map trial of 2026-12-10; `docs/internals.md`.
- **Revisit if:** people working in one directory keep needing only that directory's section.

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
