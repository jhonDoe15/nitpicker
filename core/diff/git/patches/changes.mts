import { runGit } from '../repository/command.mts';
import { normalizeGitPath } from '../normalize.mts';
import { memoized } from '../../../../shared/values/caching/memoized.mts';

export type RepositoryChanges = {
  readonly renames: readonly (readonly [string, string])[];
  readonly added: ReadonlySet<string>;
  readonly deleted: ReadonlySet<string>;
  readonly touched: ReadonlySet<string>;
};

type CollectedChanges = {
  readonly renames: [string, string][];
  readonly added: Set<string>;
  readonly deleted: Set<string>;
  readonly touched: Set<string>;
};

type CommitRange = {
  readonly repositoryRoot: string;
  readonly mergeBaseSha: string;
  readonly headSha: string;
};

type ChangeEntry = { status: string; paths: string[] };

const changesOfRange = memoized((key: string): RepositoryChanges => {
  const [repositoryRoot = '', mergeBaseSha = '', headSha = ''] = key.split('\0');
  const output = runGit(repositoryRoot, [
    '-c',
    RENAME_LIMIT_SETTING,
    'diff',
    RENAME_DETECTION,
    '--name-status',
    '-z',
    `${mergeBaseSha}...${headSha}`,
  ]);
  return parseNameStatus(output.split('\0'));
});

/** Reads the changes between two commits, given as full ids, once per process: every project of a run asks. */
export function readRepositoryChanges(range: CommitRange): RepositoryChanges {
  return changesOfRange([range.repositoryRoot, range.mergeBaseSha, range.headSha].join('\0'));
}

export function touchesFolder({ touched }: RepositoryChanges, folder: string): boolean {
  return [...touched].some(
    (file) => folder === '' || file === folder || file.startsWith(`${folder}/`),
  );
}

export const RENAME_LIMIT_SETTING = 'diff.renameLimit=20000';

export const RENAME_DETECTION = '--find-renames=50%';

function parseNameStatus(fields: readonly string[]): RepositoryChanges {
  const changes: CollectedChanges = {
    renames: [],
    added: new Set(),
    deleted: new Set(),
    touched: new Set(),
  };
  const entry: ChangeEntry = { status: '', paths: [] };
  for (const field of fields) {
    if (entry.status === '') {
      entry.status = field;
    } else {
      entry.paths.push(field);
    }
    if (entry.paths.length === pathCount(entry.status)) {
      recordChange(changes, entry);
      entry.status = '';
      entry.paths = [];
    }
  }
  if (entry.status !== '') {
    throw new Error('Malformed git rename output: missing changed path');
  }
  return changes;
}

function pathCount(status: string): number {
  if (status === '') {
    return -1;
  }
  return status.startsWith('R') ? 2 : 1;
}

function recordChange(changes: CollectedChanges, { status, paths }: ChangeEntry): void {
  const normalized = paths.map(normalizeGitPath);
  const [first = '', second = ''] = normalized;
  for (const touched of normalized) {
    changes.touched.add(touched);
  }
  const recorders = new Map<string, () => unknown>([
    ['R', () => changes.renames.push([first, second])],
    ['A', () => changes.added.add(first)],
    ['D', () => changes.deleted.add(first)],
  ]);
  recorders.get(status.charAt(0))?.();
}
