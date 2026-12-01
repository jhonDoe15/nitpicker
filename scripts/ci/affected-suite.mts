import path from 'node:path';
import { gitLines } from './git-listing.mts';
import { type Options, byLanguage } from './selector/areas.mts';
import { type Selection, select } from './selector/select.mts';
import {
  type Changes,
  PULL_REQUEST,
  type Suite,
  type SuiteSelection,
  type WorkflowScript,
  listChanges,
} from './workflow-script.mts';
import { type Durations, assignShards, readDurations } from '../test-shards/sequencer.mts';

const MAX_FILES_JSON = 100_000;
const RUN_ALL_LABEL = 'run-all-ci';
const GIT_LISTING_TIMEOUT_MS = 60_000;
const PROFILES: Readonly<Record<Suite, string>> = {
  unit: 'durations.json',
  ...byLanguage((language) => `${language}-e2e.json`),
};

function everyShard(count: number): number[] {
  return Array.from({ length: count }, (_, index) => index + 1);
}

function everything(reason: string, shardCount: number): SuiteSelection {
  return { run: true, reason, files: undefined, shards: everyShard(shardCount) };
}

/** The inputs of selectSuiteJobs; `options` replaces the repository's sources in tests. */
export type SuiteRequest = {
  readonly event: string;
  readonly labels: readonly string[];
  readonly changes: Changes | undefined;
  readonly suite: Suite;
  readonly shardCount: number;
  readonly repoFiles: readonly string[];
  readonly durations: Durations;
  readonly options?: Options;
};

/**
 * The tests of one suite that a pull request can affect, and the shards that hold them. Everything
 * runs for any event but a pull request, for a pull request labelled `run-all-ci`, and whenever
 * the changed files cannot be trusted or selected (select in selector/select.mts). GitHub hands a
 * job output to a step through the environment, which Linux caps at 128 KB, so a selection too
 * large for it runs everything too.
 */
export function selectSuiteJobs(request: SuiteRequest): SuiteSelection {
  const { event, labels, changes, shardCount } = request;
  if (event !== PULL_REQUEST) {
    return everything(`a ${event} run checks everything`, shardCount);
  }
  if (labels.includes(RUN_ALL_LABEL)) {
    return everything(
      `the pull request has the ${RUN_ALL_LABEL} label, so everything runs`,
      shardCount,
    );
  }
  const complete = changes?.total !== undefined && changes.entries.length >= changes.total;
  const selection = select(changes?.entries.flat() ?? [], request.repoFiles, {
    ...request.options,
    complete,
  });
  return selection.mode === 'all'
    ? everything(selection.reason, shardCount)
    : suiteJobs(selection, request);
}

function suiteJobs(
  selection: Selection,
  { suite, shardCount, durations }: SuiteRequest,
): SuiteSelection {
  const files = suite === 'unit' ? selection.unit : selection.e2e[suite];
  if (JSON.stringify(files).length > MAX_FILES_JSON) {
    return everything(
      `${String(files.length)} selected files are too many to pass on, so everything runs`,
      shardCount,
    );
  }
  const shards = assignShards(files, durations, shardCount).flatMap((shard, index) =>
    shard.length > 0 ? [index + 1] : [],
  );
  return {
    run: shards.length > 0,
    reason: `${selection.reason}; ${String(files.length)} of them in the ${suite} suite`,
    files,
    shards,
  };
}

function trackedFiles(): string[] {
  return gitLines(['ls-files'], {
    cwd: path.resolve(import.meta.dirname, '../..'),
    timeoutMs: GIT_LISTING_TIMEOUT_MS,
  });
}

function profile(suite: Suite): Durations {
  return readDurations(path.resolve(import.meta.dirname, '../test-shards', PROFILES[suite]));
}

/** The `run`, `files` and `shards` outputs of a suite workflow's changes job. */
export function suiteOutputs(selection: SuiteSelection): Readonly<Record<string, string>> {
  return {
    run: String(selection.run),
    files: selection.files === undefined ? '' : JSON.stringify(selection.files),
    shards: JSON.stringify(selection.shards),
  };
}

/**
 * Sets the `run`, `files` and `shards` outputs of a suite workflow's changes job. It loads the test
 * selector, so it needs the whole checkout; selectWorkflowJobs imports it only for a suite.
 */
export async function selectSuite(script: WorkflowScript, suite: Suite): Promise<boolean> {
  const { context, core, workflow } = script;
  const event = context.eventName;
  const selection = selectSuiteJobs({
    event,
    labels: context.payload.pull_request?.labels?.map(({ name }) => name) ?? [],
    changes: event === PULL_REQUEST ? await listChanges(script) : undefined,
    suite,
    shardCount: script.shards ?? 1,
    repoFiles: trackedFiles(),
    durations: profile(suite),
  });
  core.notice(`${workflow}: ${selection.reason}.`);
  for (const [name, value] of Object.entries(suiteOutputs(selection))) {
    core.setOutput(name, value);
  }
  return selection.run;
}
