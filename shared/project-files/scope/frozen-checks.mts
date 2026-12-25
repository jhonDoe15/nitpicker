import { coversScope } from './scoped-paths.mts';

type CheckedScopes = Map<string, string[]>;

const frozen: { checked: CheckedScopes | undefined } = { checked: undefined };

/**
 * Runs `read` with each folder of a repository listing checked once, at the first lookup that finds
 * the repository, so a file written during `read` is not seen. Only for a phase that reads a tree
 * nothing writes to any more, or one whose result is dropped when what it read changed, as a run
 * ahead of the build.
 */
export function withFrozenListings<T>(read: () => T): T {
  const outer = frozen.checked;
  frozen.checked = outer ?? new Map();
  try {
    return read();
  } finally {
    frozen.checked = outer;
  }
}

export function isCheckedWhileFrozen(top: string, scope: string): boolean {
  return frozen.checked?.get(top)?.some((checked) => coversScope(checked, scope)) === true;
}

export function markCheckedWhileFrozen(top: string, scope: string): void {
  frozen.checked?.set(top, [...(frozen.checked.get(top) ?? []), scope]);
}
