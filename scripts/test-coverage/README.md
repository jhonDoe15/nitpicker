# Test coverage provider

`vitest.config.mts` records coverage with `coverage-provider.mts`, which is Vitest's V8 provider
with one change: a test worker hands on only the coverage of the scripts Vitest ran itself.

Some tests make Node load the repository's own modules directly, for example when ESLint imports a
config that imports the plugin. Node then runs a second copy of each such module, with the same
`file://` URL as the copy Vitest runs but different code: Node strips the TypeScript types, while
Vitest runs its own transform inside a wrapper function. The V8 provider adds the counts of both
copies together by URL and maps them all onto Vitest's code, which gives branch counts below zero
and function counts of zero for functions that ran. A script counts as run by Vitest when a function
other than the script itself starts inside the wrapper (before the module's `startOffset`) and ends
where the script ends. The copies Node loaded are left out, so their runs count as not covered.

The provider calls itself `custom` instead of `v8`, since the workers load the module the
configuration names only for a custom provider.

When one test file runs a module as two different codes under the same URL, for example a test that
starts Vitest inside its own worker, the provider drops all copies of that module from that file's
coverage, since it cannot tell which copy matches the code Vitest maps the counts onto.

A merge of blob reports (`vitest --merge-reports`) cannot load this module, because the merge
restores the module graph of the test run without the module's code. The blobs already hold
converted coverage, so CI merges them with `--coverage.provider=v8`.

Negative counts can also occur in a single script. The AST remapper counts an implicit
`else` by subtracting the count of the `if` body from the count at the start of the
`if`. In `layeredConfig`, an `await` in one arm of a preceding conditional expression
put the start of the following `if` in a V8 range with fewer hits than its body. Awaiting
the result of the conditional expression makes every call pass through the same
suspension point and keeps the two counts comparable.

## End-to-end suites

The end-to-end suites run in their own workflows, and most of what they reach runs in child processes
that Vitest does not measure. Each shard runs its suite through `e2e/run-recorded.mts`, which sets
`NODE_V8_COVERAGE`, folds the dumps of the processes into one while the suite runs (they grow too
large to keep), adds the coverage Vitest recorded itself and uploads `e2e-coverage.json`. Only
processes that run a source as it is written count: a copy with another length is left out.

The `self-gate-tests` job waits for the runs of its commit and `e2e/add-recorded.mts` adds their
counts to the merged coverage of the test shards. Only entries the shards already know gain counts,
so a recording can remove findings and never add one. A suite that did not run for the commit, or
did not finish within an hour, adds nothing. The results of the base commit are read as they are.
