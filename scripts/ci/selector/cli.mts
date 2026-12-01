import { execFileSync, spawn } from 'node:child_process';
import { closeSync, existsSync, openSync, writeSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { LANGUAGES, REPOSITORY, type Language, repositoryPath } from './areas.mts';
import { type Selection, select } from './select.mts';

type Suite = 'unit' | Language;

type Cli = {
  readonly base: string | undefined;
  readonly suite: Suite | undefined;
  readonly changed: readonly string[] | undefined;
  readonly json: boolean;
  readonly run: boolean;
  readonly extra: readonly string[];
};

type RunRequest = {
  readonly environment: NodeJS.ProcessEnv;
  readonly selection: Selection;
  readonly suite: Suite;
  readonly extra: readonly string[];
  readonly output: Output;
};

/** Where the program's output goes; the entry point passes `process.stdout`. */
export type Output = { write(text: string): unknown };

const UNIT_SUITE = 'unit';
const MAX_GIT_OUTPUT_BYTES = 1 << 28;
const GIT_TIMEOUT_MS = 60_000;
const MILLISECONDS_PER_HOUR = 60 * 60 * 1000;
const MAX_TEST_RUN_HOURS = 2;
const TEST_RUN_TIMEOUT_MS = MAX_TEST_RUN_HOURS * MILLISECONDS_PER_HOUR;

function valueOf(own: readonly string[], name: string): string | undefined {
  return own.includes(name) ? own[own.indexOf(name) + 1] : undefined;
}

function suiteOf(value: string | undefined): Suite | undefined {
  if (value === undefined || value === UNIT_SUITE) {
    return value;
  }
  const language = LANGUAGES.find((candidate) => candidate === value);
  if (language === undefined) {
    throw new Error(`--suite is ${UNIT_SUITE}, ${LANGUAGES.join(', ')}`);
  }
  return language;
}

function parseArguments(args: readonly string[]): Cli {
  const split = args.indexOf('--');
  const own = split === -1 ? args : args.slice(0, split);
  return {
    base: own.includes('--base') ? valueOf(own, '--base') : undefined,
    suite: suiteOf(valueOf(own, '--suite')),
    changed: own.includes('--changed')
      ? (valueOf(own, '--changed') ?? '').split(',').filter(Boolean)
      : undefined,
    json: own.includes('--json'),
    run: own.includes('--run'),
    extra: split === -1 ? [] : args.slice(split + 1),
  };
}

function git(...args: string[]): string[] {
  return execFileSync('git', args, {
    cwd: REPOSITORY,
    encoding: 'utf8',
    maxBuffer: MAX_GIT_OUTPUT_BYTES,
    timeout: GIT_TIMEOUT_MS,
  })
    .split('\n')
    .filter(Boolean);
}

function checkout(): string[] {
  return git('ls-files', '--cached', '--others', '--exclude-standard').filter((file) =>
    existsSync(repositoryPath(file)),
  );
}

function changedSince(base: string): string[] {
  const [mergeBase] = git('merge-base', base, 'HEAD');
  if (mergeBase === undefined) {
    throw new Error(`no merge base of ${base} and HEAD`);
  }
  return [
    ...git('diff', '--name-only', '--no-renames', mergeBase),
    ...git('ls-files', '--others', '--exclude-standard'),
  ];
}

function listed(selection: Selection, suite: Suite | undefined): readonly string[] {
  if (suite === undefined || suite === UNIT_SUITE) {
    return selection.unit;
  }
  return selection.e2e[suite];
}

function describeSelection(selection: Selection, suite: Suite | undefined): string {
  const counts = [
    `unit ${String(selection.unit.length)}`,
    ...LANGUAGES.map((language) => `${language} ${String(selection.e2e[language].length)}`),
  ].join(', ');
  const files = listed(selection, suite).map((file) => `  ${selection.why[file] ?? file}`);
  return [
    `mode: ${selection.mode}`,
    `reason: ${selection.reason}`,
    `files: ${counts}`,
    ...files,
  ].join('\n');
}

function writeSelectionFile(file: string, files: readonly string[]): void {
  const descriptor = openSync(file, 'w');
  try {
    writeSync(descriptor, '[');
    for (const [position, name] of files.entries()) {
      writeSync(descriptor, `${position === 0 ? '' : ','}${JSON.stringify(name)}`);
    }
    writeSync(descriptor, ']');
  } finally {
    closeSync(descriptor);
  }
}

function runTests(request: RunRequest, selectionFile: string | undefined): Promise<number> {
  const script = request.suite === UNIT_SUITE ? 'test' : `test:${request.suite}`;
  const child = spawn(
    'npm',
    ['run', script, ...(request.extra.length > 0 ? ['--', ...request.extra] : [])],
    {
      cwd: REPOSITORY,
      stdio: 'inherit',
      detached: true,
      timeout: TEST_RUN_TIMEOUT_MS,
      env: {
        ...request.environment,
        ...(selectionFile === undefined ? {} : { NITPICKER_TEST_SELECTION: selectionFile }),
      },
    },
  );
  function stopGroup(): void {
    if (child.pid !== undefined) {
      process.kill(-child.pid, 'SIGTERM');
    }
  }
  const timer = setTimeout(stopGroup, TEST_RUN_TIMEOUT_MS);
  process.once('SIGINT', stopGroup);
  process.once('SIGTERM', stopGroup);
  return new Promise((resolve) => {
    function finish(code: number | undefined): void {
      clearTimeout(timer);
      process.off('SIGINT', stopGroup);
      process.off('SIGTERM', stopGroup);
      resolve(code ?? 1);
    }
    child.once('error', () => {
      finish(1);
    });
    child.once('close', (code) => {
      finish(code ?? undefined);
    });
  });
}

async function runSelection(request: RunRequest): Promise<number> {
  const { selection, suite, output } = request;
  const files = listed(selection, suite);
  if (selection.mode === 'selected' && files.length === 0) {
    output.write(`No ${suite} test is affected.\n`);
    return 0;
  }
  const directory = await mkdtemp(path.join(tmpdir(), 'nitpicker-selection-'));
  try {
    const file = path.join(directory, 'selection.json');
    writeSelectionFile(file, files);
    return await runTests(request, selection.mode === 'all' ? undefined : file);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

/**
 * The command line of scripts/ci/affected-tests.mts; returns the exit code.
 *
 *   node scripts/ci/affected-tests.mts --base origin/main [--suite unit|java|kotlin|python|go]
 *     [--json] [--run] [--changed a,b] [-- <extra npm run arguments>]
 *
 * It prints the selection, or with `--run` runs the suite's npm script on it.
 */
export async function main(
  args: readonly string[],
  output: Output,
  environment: NodeJS.ProcessEnv,
): Promise<number> {
  const cli = parseArguments(args);
  if (cli.base === undefined && cli.changed === undefined) {
    throw new Error('pass --base <ref> or --changed <file,...>');
  }
  const selection = select(cli.changed ?? changedSince(cli.base ?? ''), checkout());
  if (cli.run) {
    return await runSelection({
      environment,
      selection,
      suite: cli.suite ?? UNIT_SUITE,
      extra: cli.extra,
      output,
    });
  }
  const text = cli.json
    ? JSON.stringify(selection, null, 2)
    : describeSelection(selection, cli.suite);
  output.write(`${text}\n`);
  return 0;
}
