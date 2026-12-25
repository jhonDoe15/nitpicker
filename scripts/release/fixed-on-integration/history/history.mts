import { execFileSync } from 'node:child_process';

const MAIN = 'origin/main';
const MAX_OUTPUT_BYTES = 256 * 1024 * 1024;
const GIT_TIMEOUT_MS = 120_000;

export type History = {
  readonly onMain: (commit: string) => boolean;
  readonly messagesOfMerge: (commit: string, head: string) => string[] | undefined;
};

function git(directory: string, args: readonly string[]): string {
  return execFileSync('git', args, {
    cwd: directory,
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    timeout: GIT_TIMEOUT_MS,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
}

function words(text: string): string[] {
  return text.split(/\s+/u).filter((word) => word !== '');
}

function parentsByCommit(directory: string): Map<string, string[]> {
  const lines = git(directory, ['rev-list', '--all', '--parents']).split('\n');
  return new Map(
    lines.map((line): [string, string[]] => {
      const [commit = '', ...parents] = words(line);
      return [commit, parents];
    }),
  );
}

export function localHistory(directory: string = process.cwd()): History {
  if (git(directory, ['rev-parse', '--is-shallow-repository']).trim() === 'true') {
    throw new Error('A full clone is needed: run `git fetch --unshallow` first');
  }
  const main = new Set(words(git(directory, ['rev-list', MAIN])));
  const parents = parentsByCommit(directory);
  return {
    onMain: (commit) => main.has(commit),
    messagesOfMerge: (commit, head) => {
      if (parents.get(commit)?.[1] !== head) {
        return undefined;
      }
      const log = git(directory, ['log', '--format=%B%x00', `${commit}^1..${commit}^2`, '--']);
      return log.split('\0').filter((message) => message.trim() !== '');
    },
  };
}
