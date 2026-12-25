import { execFileSync } from 'node:child_process';

const MAIN = 'origin/main';
const MAX_OUTPUT_BYTES = 256 * 1024 * 1024;
const GIT_TIMEOUT_MS = 120_000;
const MERGE_SUBJECT = /^Merge pull request #(\d+) from [^/\s]+\/(\S+)$/u;
const NUMBERED_SUBJECT = / \(#(\d+)\)$/u;

type Landing = {
  readonly number: number;
  readonly title: string;
  readonly branch: string;
  readonly mergeCommit: string;
};

export type History = {
  readonly onMain: (pullRequest: Landing) => boolean;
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

type MainHistory = {
  readonly commits: ReadonlySet<string>;
  readonly mergedBranches: ReadonlySet<string>;
  readonly subjects: ReadonlyMap<number, readonly string[]>;
};

function addNumbered(subjects: Map<number, string[]>, subject: string): void {
  const numbered = NUMBERED_SUBJECT.exec(subject);
  if (numbered === null) {
    return;
  }
  const number = Number(numbered[1]);
  const group = subjects.get(number);
  if (group) {
    group.push(subject);
  } else {
    subjects.set(number, [subject]);
  }
}

function mainHistory(directory: string): MainHistory {
  const commits = new Set<string>();
  const mergedBranches = new Set<string>();
  const subjects = new Map<number, string[]>();
  for (const line of git(directory, ['log', '--format=%H%x09%P%x09%s', MAIN]).split('\n')) {
    const [commit, parents = '', subject = ''] = line.split('\t');
    if (commit === undefined || commit === '') {
      continue;
    }
    commits.add(commit);
    const merge = MERGE_SUBJECT.exec(subject);
    if (merge !== null && words(parents).length > 1) {
      mergedBranches.add(`${String(merge[1])} ${String(merge[2])}`);
    }
    addNumbered(subjects, subject);
  }
  return { commits, mergedBranches, subjects };
}

function landed(main: MainHistory, { number, title, branch, mergeCommit }: Landing): boolean {
  if (main.commits.has(mergeCommit) || main.mergedBranches.has(`${String(number)} ${branch}`)) {
    return true;
  }
  const subjects = main.subjects.get(number) ?? [];
  return title !== '' && subjects.some((subject) => subject.startsWith(title));
}

export function localHistory(directory: string = process.cwd()): History {
  if (git(directory, ['rev-parse', '--is-shallow-repository']).trim() === 'true') {
    throw new Error('A full clone is needed: run `git fetch --unshallow` first');
  }
  const main = mainHistory(directory);
  const parents = parentsByCommit(directory);
  return {
    onMain: (pullRequest) => landed(main, pullRequest),
    messagesOfMerge: (commit, head) => {
      if (parents.get(commit)?.[1] !== head) {
        return undefined;
      }
      const log = git(directory, ['log', '--format=%B%x00', `${commit}^1..${commit}^2`, '--']);
      return log.split('\0').filter((message) => message.trim() !== '');
    },
  };
}
