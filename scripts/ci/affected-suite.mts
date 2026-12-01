import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { type Options, select } from './affected-tests.mts';
import {
  type Changes,
  PULL_REQUEST,
  type Suite,
  type SuiteSelection,
  type WorkflowScript,
  listChanges,
} from './affected-jobs.mts';
import { type Durations, assignShards, readDurations } from '../test-shards/sequencer.mts';

const MAX_FILES_JSON = 100_000;
const RUN_ALL_LABEL = 'run-all-ci';
const GIT_LISTING_TIMEOUT_MS = 60_000;
const MAX_GIT_LISTING_BYTES = 256 * 1024 * 1024;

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
 * the changed files cannot be trusted or selected (select in affected-tests.mts). GitHub hands a
 * job output to a step through the environment, which Linux caps at 128 KB, so a selection too
 * large for it runs everything too.
 */
export function selectSuiteJobs(request: SuiteRequest): SuiteSelection {
  const { event, labels, changes, suite, shardCount } = request;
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
  if (selection.mode === 'all') {
    return everything(selection.reason, shardCount);
  }
  const files = suite === 'unit' ? selection.unit : selection.e2e[suite];
  if (JSON.stringify(files).length > MAX_FILES_JSON) {
    return everything(
      `${String(files.length)} selected files are too many to pass on, so everything runs`,
      shardCount,
    );
  }
  const shards = assignShards(files, request.durations, shardCount).flatMap((shard, index) =>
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
  return execFileSync('git', ['ls-files'], {
    cwd: path.resolve(import.meta.dirname, '../..'),
    encoding: 'utf8',
    maxBuffer: MAX_GIT_LISTING_BYTES,
    timeout: GIT_LISTING_TIMEOUT_MS,
  })
    .split('\n')
    .filter(Boolean);
}

function profile(suite: Suite): Durations {
  const name = suite === 'unit' ? 'durations' : `${suite}-e2e`;
  return readDurations(path.resolve(import.meta.dirname, `../test-shards/${name}.json`));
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
  core.setOutput('run', String(selection.run));
  core.setOutput('files', selection.files === undefined ? '' : JSON.stringify(selection.files));
  core.setOutput('shards', JSON.stringify(selection.shards));
  return selection.run;
}
