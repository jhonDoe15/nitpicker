import { AsyncLocalStorage } from 'node:async_hooks';
import { execFile, spawnSync } from 'node:child_process';
import { fieldOf } from '../values/readers.mts';
import type { GitResult } from './project-files-types.mts';

const ENV_PROGRAM = 'env';
const GIT_PROGRAM = 'git';
const MISSING_PROGRAM = 'ENOENT';
const SCRUBBED_VARIABLES = [
  'GIT_DIR',
  'GIT_WORK_TREE',
  'GIT_INDEX_FILE',
  'GIT_COMMON_DIR',
  'GIT_PREFIX',
];
const NEUTRAL_ENVIRONMENT = [...SCRUBBED_VARIABLES.flatMap((name) => ['-u', name]), 'LC_ALL=C'];
const NEUTRAL_CONFIGURATION = ['-c', 'core.excludesFile=', '-c', 'safe.directory=*'];
const NOT_A_REPOSITORY =
  /not a git repository|gitfile does not point to a valid repository|invalid gitfile format/iu;
const SUCCESS = 0;
const GIT_TIMEOUT_MS = 10 * 60 * 1000;

type Answers = ReadonlyMap<string, GitResult>;

const answersAhead = new AsyncLocalStorage<Answers>();

function keyOf(directory: string, args: readonly string[]): string {
  return JSON.stringify([directory, ...args]);
}

function optionsIn(directory: string) {
  return {
    cwd: directory,
    encoding: 'utf8' as const,
    maxBuffer: Number.POSITIVE_INFINITY,
    timeout: GIT_TIMEOUT_MS,
  };
}

function scrubbedArguments(args: readonly string[]): string[] {
  return [...NEUTRAL_ENVIRONMENT, GIT_PROGRAM, ...NEUTRAL_CONFIGURATION, ...args];
}

function answerTo(
  directory: string,
  args: readonly string[],
): Promise<readonly [string, GitResult] | undefined> {
  return new Promise((resolve) => {
    execFile(ENV_PROGRAM, scrubbedArguments(args), optionsIn(directory), (error, stdout) => {
      resolve(error === null ? [keyOf(directory, args), { status: SUCCESS, stdout }] : undefined);
    });
  });
}

/**
 * Asks git the `queries` side by side and runs `read` with their answers, which `neutralGit` then returns without
 * starting git. A query that fails is asked again by `neutralGit`, which says why.
 */
export async function withGitAnswers<Value>(
  directory: string,
  queries: readonly (readonly string[])[],
  read: () => Value,
): Promise<Value> {
  const answers = await Promise.all(queries.map((args) => answerTo(directory, args)));
  return answersAhead.run(new Map(answers.filter((answer) => answer !== undefined)), read);
}

function spawnGit(directory: string, args: readonly string[]) {
  const options = optionsIn(directory);
  const scrubbed = spawnSync(ENV_PROGRAM, scrubbedArguments(args), options);
  if (fieldOf(scrubbed.error, 'code') !== MISSING_PROGRAM) {
    return scrubbed;
  }
  return spawnSync(GIT_PROGRAM, [...NEUTRAL_CONFIGURATION, ...args], options);
}

export function neutralGit(
  directory: string,
  args: readonly string[],
  options: { readonly accepted?: readonly number[] } = {},
): GitResult | undefined {
  const { accepted = [SUCCESS] } = options;
  const answered = answersAhead.getStore()?.get(keyOf(directory, args));
  if (answered !== undefined) {
    return answered;
  }
  const result = spawnGit(directory, args);
  if (result.error !== undefined) {
    throw new Error(`Cannot run git in ${directory}: ${result.error.message}`, {
      cause: result.error,
    });
  }
  if (result.status !== null && accepted.includes(result.status)) {
    return { status: result.status, stdout: result.stdout };
  }
  if (NOT_A_REPOSITORY.test(result.stderr)) {
    return undefined;
  }
  const outcome = result.status ?? result.signal;
  throw new Error(
    `git ${String(args[0])} failed in ${directory} (${String(outcome)}): ${result.stderr.trim()}`,
  );
}
