import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { type Language, type Options, select } from './affected-tests.mts';
import { matchesPaths } from './paths.mts';
import { type Durations, assignShards, readDurations } from '../test-shards/sequencer.mts';

export { matchesPaths };

const TRIGGER_DEPTH = 2;
const SETTING_DEPTH = 4;
const PUSH = /^ {2}push:\s*$/u;
const PATHS = /^ {4}paths:\s*$/u;
export type ChangedFile = { readonly filename: string; readonly previous_filename?: string };

export type Changes = {
  readonly entries: readonly (readonly string[])[];
  readonly total: number | undefined;
};

export type Selection = { readonly run: boolean; readonly reason: string };

export type Suite = 'unit' | Language;

/** The files and shards a suite's jobs run; `files` is undefined when the whole suite runs. */
export type SuiteSelection = Selection & {
  readonly files: readonly string[] | undefined;
  readonly shards: readonly number[];
};

// GitHub passes a job output to a step through the environment, which Linux caps at 128 KB.
const MAX_FILES_JSON = 100_000;
const RUN_ALL_LABEL = 'run-all-ci';

export type WorkflowScript = {
  readonly github: {
    readonly rest: { readonly pulls: { readonly listFiles: unknown } };
    readonly paginate: (
      method: unknown,
      options: Readonly<Record<string, unknown>>,
    ) => Promise<readonly ChangedFile[]>;
  };
  readonly context: {
    readonly eventName: string;
    readonly repo: { readonly owner: string; readonly repo: string };
    readonly payload: {
      readonly pull_request?: {
        readonly number: number;
        readonly changed_files: number;
        readonly labels?: readonly { readonly name: string }[];
      };
    };
  };
  readonly core: {
    readonly notice: (message: string) => void;
    readonly warning: (message: string) => void;
    readonly setOutput: (name: string, value: string) => void;
  };
  readonly workflow: string;
  /** With a suite, the jobs run the tests that the change can affect instead of the push paths. */
  readonly suite?: Suite;
  /** The number of shards of the suite's matrix. */
  readonly shards?: number;
};

const ENTRY = /^ {6}- (?:'([^']+)'|"([^"]+)"|([^\s#]+))\s*(?:#.*)?$/u;

function endsBlock(line: string, depth: number): boolean {
  const text = line.trim();
  return text !== '' && !text.startsWith('#') && !line.startsWith(' '.repeat(depth + 1));
}

function blockAfter(lines: readonly string[], start: number, depth: number): string[] {
  const end = lines.findIndex((line, index) => index > start && endsBlock(line, depth));
  return lines.slice(start + 1, end === -1 ? lines.length : end);
}

export function pushPaths(workflowText: string): string[] {
  const lines = workflowText.split(/\r?\n/u);
  const push = lines.findIndex((line) => PUSH.test(line));
  if (push === -1) {
    return [];
  }
  const trigger = blockAfter(lines, push, TRIGGER_DEPTH);
  const paths = trigger.findIndex((line) => PATHS.test(line));
  if (paths === -1) {
    return [];
  }
  return blockAfter(trigger, paths, SETTING_DEPTH)
    .map((line) => ENTRY.exec(line))
    .flatMap((match) => match?.[1] ?? match?.[2] ?? match?.[3] ?? []);
}

export function selectJobs({
  event,
  changes,
  patterns,
}: {
  readonly event: string;
  readonly changes: Changes | undefined;
  readonly patterns: readonly string[];
}): Selection {
  if (event !== 'pull_request') {
    return { run: true, reason: `a ${event} run checks everything` };
  }
  if (changes === undefined) {
    return { run: true, reason: 'the changed files could not be listed, so everything runs' };
  }
  if (changes.total === undefined || changes.entries.length < changes.total) {
    const listed = `${String(changes.entries.length)} of ${String(changes.total)}`;
    return { run: true, reason: `GitHub lists ${listed} changed files, so everything runs` };
  }
  if (patterns.length === 0) {
    return {
      run: true,
      reason: 'the workflow has no push paths to compare with, so everything runs',
    };
  }
  const trigger = changes.entries.flat().find((file) => matchesPaths(file, patterns));
  if (trigger !== undefined) {
    return { run: true, reason: `${trigger} is in the workflow's paths` };
  }
  return {
    run: false,
    reason: `none of the ${String(changes.total)} changed files is in the workflow's paths, so its jobs are skipped`,
  };
}

async function listChanges({
  github,
  context,
  core,
}: WorkflowScript): Promise<Changes | undefined> {
  const pullRequest = context.payload.pull_request;
  try {
    const files = await github.paginate(github.rest.pulls.listFiles, {
      ...context.repo,
      pull_number: pullRequest?.number,
      per_page: 100,
    });
    return {
      entries: files.map((file) => [file.filename, file.previous_filename ?? ''].filter(Boolean)),
      total: pullRequest?.changed_files,
    };
  } catch (error) {
    core.warning(
      `Listing the pull request's files failed: ${error instanceof Error ? error.message : String(error)}`,
    );
    return undefined;
  }
}

function everyShard(count: number): number[] {
  return Array.from({ length: count }, (_, index) => index + 1);
}

/**
 * The tests of one suite that a pull request can affect, and the shards that hold them. Everything
 * runs for any event but a pull request, for a pull request labelled `run-all-ci`, and whenever
 * the changed files cannot be trusted or selected (select in affected-tests.mts).
 */
export function selectSuiteJobs({
  event,
  labels,
  changes,
  suite,
  shardCount,
  repoFiles,
  durations,
  options,
}: {
  readonly event: string;
  readonly labels: readonly string[];
  readonly changes: Changes | undefined;
  readonly suite: Suite;
  readonly shardCount: number;
  readonly repoFiles: readonly string[];
  readonly durations: Durations;
  readonly options?: Options;
}): SuiteSelection {
  const all = (reason: string): SuiteSelection => ({
    run: true,
    reason,
    files: undefined,
    shards: everyShard(shardCount),
  });
  if (event !== 'pull_request') {
    return all(`a ${event} run checks everything`);
  }
  if (labels.includes(RUN_ALL_LABEL)) {
    return all(`the pull request has the ${RUN_ALL_LABEL} label, so everything runs`);
  }
  const incomplete =
    changes === undefined || changes.total === undefined || changes.entries.length < changes.total;
  const selection = select(changes?.entries.flat() ?? [], repoFiles, {
    ...options,
    complete: !incomplete,
  });
  if (selection.mode === 'all') {
    return all(selection.reason);
  }
  const files = suite === 'unit' ? selection.unit : selection.e2e[suite];
  if (JSON.stringify(files).length > MAX_FILES_JSON) {
    return all(
      `${String(files.length)} selected files are too many to pass on, so everything runs`,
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
  return execFileSync('git', ['ls-files'], {
    cwd: path.resolve(import.meta.dirname, '../..'),
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  })
    .split('\n')
    .filter(Boolean);
}

function profile(suite: Suite): Durations {
  const name = suite === 'unit' ? 'durations' : `${suite}-e2e`;
  return readDurations(path.resolve(import.meta.dirname, `../test-shards/${name}.json`));
}

async function selectSuite(script: WorkflowScript, suite: Suite): Promise<boolean> {
  const { context, core, workflow } = script;
  const event = context.eventName;
  const selection = selectSuiteJobs({
    event,
    labels: context.payload.pull_request?.labels?.map(({ name }) => name) ?? [],
    changes: event === 'pull_request' ? await listChanges(script) : undefined,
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

export async function selectWorkflowJobs(script: WorkflowScript): Promise<boolean> {
  if (script.suite !== undefined) {
    return await selectSuite(script, script.suite);
  }
  const { context, core, workflow } = script;
  const event = context.eventName;
  const { run, reason } = selectJobs({
    event,
    changes: event === 'pull_request' ? await listChanges(script) : undefined,
    patterns: pushPaths(readFileSync(workflow, 'utf8')),
  });
  core.notice(`${workflow}: ${reason}.`);
  core.setOutput('run', String(run));
  return run;
}
