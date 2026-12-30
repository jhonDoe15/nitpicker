import { withFrozenReads } from '../../values/caching/frozen-reads.mts';
import type { TreeListing } from '../project-files-types.mts';
import { coversScope } from './scoped-paths.mts';

type CheckedScope = { readonly scope: string; readonly tree: TreeListing };

const frozen: { checked: Map<string, CheckedScope[]> | undefined } = { checked: undefined };

/**
 * Runs `read` with each folder of a repository listing checked once, at the first lookup that asks
 * about it. Every later lookup of that folder gets the same listing, so a file written there after
 * the first one is not seen. Only for a phase that reads a tree nothing writes to any more, or one
 * whose result is dropped when what it read changed, as a run ahead of the build.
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

/** `withFrozenListings` and `withFrozenReads` in one, for an analyzer's own read of a finished checkout. */
export function withFrozenProject<T>(read: () => T): T {
  return withFrozenListings(() => withFrozenReads(read));
}

export function isFrozen(): boolean {
  return frozen.checked !== undefined;
}

export function frozenTree(top: string, scope: string): TreeListing | undefined {
  return frozen.checked?.get(top)?.find((checked) => coversScope(checked.scope, scope))?.tree;
}

export function freezeTree(top: string, checked: CheckedScope): void {
  frozen.checked?.set(top, [...(frozen.checked.get(top) ?? []), checked]);
}
