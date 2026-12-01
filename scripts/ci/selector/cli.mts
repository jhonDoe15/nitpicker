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

/** Where the program's output goes; the entry point passes `process.stdout`. */
export type Output = { write(text: string): unknown };

/** A command that runs a suite's tests: an executable, its arguments and its environment. */
export type TestCommand = {
  readonly file: string;
  readonly args: readonly string[];
  readonly cwd: string;
  readonly environment: NodeJS.ProcessEnv;
  readonly timeoutMs: number;
};

/** What the command reads and starts; main passes the checkout's git and npm, tests fakes. */
export type SelectorEffects = {
  readonly output: Output;
  readonly environment: NodeJS.ProcessEnv;
  readonly changedSince: (base: string) => readonly string[];
  readonly checkout: () => readonly string[];
  readonly select: (changed: readonly string[], checkout: readonly string[]) => Selection;
  readonly runTests: (command: TestCommand) => Promise<number>;
};

type RunRequest = {
  readonly selection: Selection;
  readonly suite: Suite;
  readonly extra: readonly string[];
  readonly effects: SelectorEffects;
};

const UNIT_SUITE = 'unit';
const MAX_GIT_OUTPUT_BYTES = 1 << 28;
const GIT_TIMEOUT_MS = 60_000;
const MILLISECONDS_PER_HOUR = 60 * 60 * 1000;
const MAX_TEST_RUN_HOURS = 2;
const TEST_RUN_TIMEOUT_MS = MAX_TEST_RUN_HOURS * MILLISECONDS_PER_HOUR;
const BACKSTOP_DELAY_MS = 10_000;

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
    base: valueOf(own, '--base'),
    suite: suiteOf(valueOf(own, '--suite')),
    changed: own.includes('--changed')
      ? (valueOf(own, '--changed') ?? '').split(',').filter(Boolean)
      : undefined,
    json: own.includes('--json'),
    run: own.includes('--run'),
    extra: split === -1 ? [] : args.slice(split + 1),
  };
}

function git(...args: string[]): string {
  return execFileSync('git', args, {
    cwd: REPOSITORY,
    encoding: 'utf8',
    maxBuffer: MAX_GIT_OUTPUT_BYTES,
    timeout: GIT_TIMEOUT_MS,
  });
}

function lines(text: string): string[] {
  return text.split('\n').filter(Boolean);
}

function checkout(): string[] {
  return lines(git('ls-files', '--cached', '--others', '--exclude-standard')).filter((file) =>
    existsSync(repositoryPath(file)),
  );
}

function changedSince(base: string): string[] {
  const mergeBase = git('merge-base', base, 'HEAD').trim();
  return [
    ...lines(git('diff', '--name-only', '--no-renames', mergeBase)),
    ...lines(git('ls-files', '--others', '--exclude-standard')),
  ];
}

function changedFiles(cli: Cli, effects: SelectorEffects): readonly string[] {
  if (cli.changed !== undefined) {
    return cli.changed;
  }
  if (cli.base === undefined) {
    throw new Error('pass --base <ref> or --changed <file,...>');
  }
  return effects.changedSince(cli.base);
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

function testCommand(request: RunRequest, selectionFile: string | undefined): TestCommand {
  const script = request.suite === UNIT_SUITE ? 'test' : `test:${request.suite}`;
  return {
    file: 'npm',
    args: ['run', script, ...(request.extra.length > 0 ? ['--', ...request.extra] : [])],
    cwd: REPOSITORY,
    environment: {
      ...request.effects.environment,
      ...(selectionFile === undefined ? {} : { NITPICKER_TEST_SELECTION: selectionFile }),
    },
    timeoutMs: TEST_RUN_TIMEOUT_MS,
  };
}

/** Stops the process group a detached child leads; a child that never started leads none. */
export function stopGroup(pid: number | undefined): void {
  if (pid !== undefined) {
    process.kill(-pid, 'SIGTERM');
  }
}

/**
 * Runs a command in its own process group, sharing the terminal, and resolves its exit code: 1 when
 * it cannot start or a signal ends it. The deadline, SIGINT and SIGTERM stop the whole group; the
 * spawn timeout only backs that up, later, because a group whose leader it already ended can
 * refuse the group signal (EPERM on macOS).
 */
export function runInGroup(command: TestCommand): Promise<number> {
  const child = spawn(command.file, command.args, {
    cwd: command.cwd,
    stdio: 'inherit',
    detached: true,
    timeout: command.timeoutMs + BACKSTOP_DELAY_MS,
    env: command.environment,
  });
  function stop(): void {
    stopGroup(child.pid);
  }
  const timer = setTimeout(stop, command.timeoutMs);
  process.once('SIGINT', stop);
  process.once('SIGTERM', stop);
  return new Promise((resolve) => {
    function finish(code: number): void {
      clearTimeout(timer);
      process.off('SIGINT', stop);
      process.off('SIGTERM', stop);
      resolve(code);
    }
    child.once('error', () => {
      finish(1);
    });
    child.once('close', (code) => {
      finish(code ?? 1);
    });
  });
}

async function runSelection(request: RunRequest): Promise<number> {
  const { selection, suite, effects } = request;
  const files = listed(selection, suite);
  if (selection.mode === 'selected' && files.length === 0) {
    effects.output.write(`No ${suite} test is affected.\n`);
    return 0;
  }
  const directory = await mkdtemp(path.join(tmpdir(), 'nitpicker-selection-'));
  try {
    const file = path.join(directory, 'selection.json');
    writeSelectionFile(file, files);
    return await effects.runTests(
      testCommand(request, selection.mode === 'all' ? undefined : file),
    );
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

/**
 * The command line of scripts/ci/affected-tests.mts with its effects given; returns the exit code.
 *
 *   node scripts/ci/affected-tests.mts --base origin/main [--suite unit|java|kotlin|python|go]
 *     [--json] [--run] [--changed a,b] [-- <extra npm run arguments>]
 *
 * It prints the selection, or with `--run` runs the suite's npm script on it.
 */
export async function runSelector(
  args: readonly string[],
  effects: SelectorEffects,
): Promise<number> {
  const cli = parseArguments(args);
  const selection = effects.select(changedFiles(cli, effects), effects.checkout());
  if (cli.run) {
    return await runSelection({
      selection,
      suite: cli.suite ?? UNIT_SUITE,
      extra: cli.extra,
      effects,
    });
  }
  const text = cli.json
    ? JSON.stringify(selection, null, 2)
    : describeSelection(selection, cli.suite);
  effects.output.write(`${text}\n`);
  return 0;
}

/** runSelector on this checkout: git lists the files, npm runs the tests. */
export async function main(
  args: readonly string[],
  output: Output,
  environment: NodeJS.ProcessEnv,
): Promise<number> {
  return await runSelector(args, {
    output,
    environment,
    changedSince,
    checkout,
    select: (changed, files) => select(changed, files),
    runTests: runInGroup,
  });
}
