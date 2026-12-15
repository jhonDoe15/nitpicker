# Issues

Work is tracked in GitHub Issues on this repository and nowhere else. There are no task files in
the repository and no second tracker. This page says how an issue is built, so you can tell what
may be started, what an issue belongs to, and what its labels allow.

How issues are grouped into pull requests is in [CONTRIBUTING.md](../CONTRIBUTING.md), under
"Batching issues into pull requests".

## Kinds of issue

- **Work issue.** One unit of work: a false positive, a rule, a port, a bug. A false-positive
  issue lists the code shapes that are wrongly reported, with a count for each, and then says what
  the rule should do.
- **Coordinator issue.** Carries the `batch` label. It lists its child issues as a checklist, in
  the order to do them, and ships as one pull request.
- **Tracking issue.** Carries the `tracking` label. It is long-lived and lists every open issue of
  one area. It is not a unit of work.

## Before you start an issue

Read its labels first.

- Do not start an issue labelled `deferred`, `needs-decision` or `batch:on-hold-...`. An
  `impact: small` issue is on hold too.
- Read its `source:` label before you open any outside tool's code. `source: clean room` means the
  tool is LGPL or GPL: rebuild the rule from its name, its docs and the tool's output, and never
  read its code.
- Find its `batch:` label. The issue ships with the rest of that batch, in the batch's pull
  request.

## Label families

A label's description in GitHub is the authority. This table says what each family answers.

| Family       | What it answers                                              | Values                                                                                |
| ------------ | ------------------------------------------------------------ | ------------------------------------------------------------------------------------- |
| `batch:`     | Which batch the issue ships in                               | One per batch. `batch:on-hold-...` is parked. `batch:epics` holds trackers, not work. |
| `impact:`    | How much run time or memory the work saves on big real runs  | `high` first, then `unblocks high`, then `medium`. `small` is on hold.                |
| `value:`     | How much the findings are worth, which sets the port order   | `now`, `next`, `later`                                                                |
| `migration:` | What kind of engine migration work it is                     | `engine-core`, `evidence`, `no-start`, `parity`, `port`, `speed`                      |
| `source:`    | Whether the outside tool's code may be read                  | `open` (read and port), `clean room` (never read), `own` (nitpicker's own)            |
| `tool:`      | Which tool the issue is about                                | One per tool, such as `tool: pmd`                                                     |
| `track:`     | Which roadmap track or phase the issue is on                 | `phase 1` to `phase 3`, `ops`, `roadmap`, `shared core`                               |

Labels outside the families:

- **State:** `deferred`, `needs-decision`, `duplicate`, `wontfix`.
- **Kind:** `bug`, `enhancement`, `rule`, `performance`, `documentation`, `engine`,
  `engine-migration`.
- **Language:** `java`, `javascript`, `typescript`, `rust`.

## Labels that act

- `run-ci` on a pull request runs CI once. CONTRIBUTING.md says when to add it.
- `accept-policy-change` records that a person with write access accepts the policy loosenings of
  a commit. Only a person adds it.

## Opening an issue

Before you open one, look for the coordinator issue it fits and add it to that checklist. Give it
the `batch:` label of that batch, a `source:` label when it ports or compares with an outside tool,
and the `tool:` label of that tool.
