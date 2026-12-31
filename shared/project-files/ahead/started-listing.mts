import { checkoutModuleUrl } from '../../paths/checkout-module.mts';
import { GIT_TIMEOUT_MS } from '../../processes/deadlines.mts';
import { workerBridge } from '../../processes/workers/worker-bridge.mts';
import { fieldOf } from '../../values/readers.mts';
import type { TreeListing } from '../project-files-types.mts';
import { freezeTree, isFrozen } from '../scope/frozen-checks.mts';
import { WHOLE_TREE } from '../scope/scoped-paths.mts';

const WORKER = checkoutModuleUrl(new URL('./listing-worker.mjs', import.meta.url));

type StartedListings = {
  readonly start: (top: string) => void;
  readonly tree: (top: string) => TreeListing | undefined;
  readonly settle: (top: string) => void;
};

function isTree(value: unknown): value is TreeListing {
  return Array.isArray(fieldOf(value, 'files')) && fieldOf(value, 'links') instanceof Set;
}

function taken<Value>(waits: Map<string, () => Value>, top: string): Value | undefined {
  const wait = waits.get(top);
  waits.delete(top);
  return wait?.();
}

function startedListings(): StartedListings {
  const trees = new Map<string, () => TreeListing | undefined>();
  const stores = new Map<string, () => void>();
  return {
    start: (top) => {
      const bridge = workerBridge(WORKER);
      const listed = bridge.begin({ top, stored: false }, GIT_TIMEOUT_MS);
      const settled = bridge.begin({ top, stored: true }, GIT_TIMEOUT_MS);
      trees.set(top, () => {
        const answer = listed();
        const tree = answer.kind === 'answer' ? fieldOf(answer.reply, 'tree') : undefined;
        return isTree(tree) ? tree : undefined;
      });
      stores.set(top, () => {
        settled();
        bridge.stop();
      });
    },
    tree: (top) => taken(trees, top),
    settle: (top) => {
      trees.delete(top);
      taken(stores, top);
    },
  };
}

/**
 * `start` lists the repository at `top` in a worker, which stores the listing for the run. `tree` waits for the files
 * and gives them once, `settle` waits for the stored listing with its stamps. Without a started listing, or when it
 * failed, the caller lists the repository itself.
 */
export const listingsAhead = startedListings();

/**
 * The files of the started listing for a frozen phase. Such a phase checks a listing once, and this one was made for it
 * moments ago, so it does not wait for the stamps. A later phase does, and sees what changed since.
 */
export function frozenTreeAhead(top: string): TreeListing | undefined {
  const tree = isFrozen() ? listingsAhead.tree(top) : undefined;
  if (tree !== undefined) {
    freezeTree(top, { scope: WHOLE_TREE, tree });
  }
  return tree;
}
