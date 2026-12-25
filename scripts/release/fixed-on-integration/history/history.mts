import { execFileSync } from 'node:child_process';

const MAIN = 'origin/main';
const MAX_OUTPUT_BYTES = 256 * 1024 * 1024;

export type History = {
  readonly onMain: (commit: string) => boolean;
  readonly messagesOfMerge: (commit: string, head: string) => string[] | undefined;
};

function git(directory: string, args: readonly string[]): string {
  return execFileSync('git', args, {
    cwd: directory,
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
}

function words(text: string): string[] {
  return text.split(/\s+/u).filter((word) => word !== '');
}

function mergedMessages(directory: string, commit: string, head: string): string[] | undefined {
  try {
    if (git(directory, ['rev-parse', '--verify', `${commit}^2`]).trim() !== head) {
      return undefined;
    }
    const log = git(directory, ['log', '--format=%B%x00', `${commit}^1..${commit}^2`, '--']);
    return log.split('\0').filter((message) => message.trim() !== '');
  } catch {
    return undefined;
  }
}

export function localHistory(directory: string = process.cwd()): History {
  if (git(directory, ['rev-parse', '--is-shallow-repository']).trim() === 'true') {
    throw new Error('A full clone is needed: run `git fetch --unshallow` first');
  }
  const main = new Set(words(git(directory, ['rev-list', MAIN])));
  return {
    onMain: (commit) => main.has(commit),
    messagesOfMerge: (commit, head) => mergedMessages(directory, commit, head),
  };
}
