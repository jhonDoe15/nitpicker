---
name: release
description: Use when cutting a nitpicker release, from getting integration green and merging it into main to publishing and the benchmark and optimisation round after it.
---

# Releasing nitpicker

A release follows these steps in order. Don't skip ahead: each one needs the one before it.

1. **Everything is in `integration`, and it is green.** Every open pull request meant for the
   release is merged into `integration`, `integration` already contains every commit on `main`, and
   the CI run on the latest `integration` push passes. Fix failures forward on `integration`.
2. **Wait for the maintainers' go.** Merging `integration` into `main` needs their explicit
   approval for this release. Then merge it through a pull request from `integration` into `main`.
   Never turn on auto-merge for that pull request, and merge it with a merge commit, never squash or
   rebase, so the merged pull requests stay ancestors of `main`.
   After the merge, check that the `fixed-on-integration` workflow run on `main` closed the issues
   labelled `status: fixed-on-integration`. A run writes at most 400 times and says how many
   issues are left for a later run; the hourly runs do the rest. To do it sooner, run
   `git fetch origin` in a full clone and then
   `node scripts/release/fixed-on-integration/cli.mts close --apply` yourself.
3. **Cut the release from `main`**, following [docs/releasing.md](../../../docs/releasing.md):
   bump the version, write the changelog entry, test, tag, and create the GitHub release. Publishing
   to npm (step 6 there) needs the maintainers' OK as well.
4. **Rerun the benchmarks once.** One person or agent reruns all the big benchmark projects on the
   release and records:
   - final wall times, before and after, in total and for the "static" parts a change can still
     shorten;
   - peak memory;
   - the per-tool CPU and wall breakdown of Spring Boot and Backstage, the reference runs that
     speed results are projected onto (see [AGENTS.md](../../../AGENTS.md#measurements));
   - a comparison table against the previous release, shared with the maintainers.

   This is the one routine big measurement. Outside it, big benchmark runs happen only when the
   maintainers ask (see [AGENTS.md](../../../AGENTS.md#measurements)).

5. **Start an optimisation round.** Look for speed and memory savings in the new numbers, prototype
   and verify them, and file each one as an issue with its evidence and an impact label. A round is
   due while the static part of a big project's run still takes more than about a minute, or its
   peak memory is above 1 to 2 GB.
