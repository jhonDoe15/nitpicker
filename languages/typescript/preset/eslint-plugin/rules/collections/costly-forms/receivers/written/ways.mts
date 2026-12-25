import type { TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import type { FileContext } from '../../../../typed/node-views.mts';

export const ANY_MEMBER = '*';
const MAX_WAYS = 200;
const MAX_MEMBERS = 6;

export type Stated = {
  readonly module: FileContext;
  readonly node: TSESTree.Node;
  readonly path: readonly string[];
};
export type Next = boolean | readonly Stated[];

function isNew(seen: Map<TSESTree.Node, Set<string>>, { node, path }: Stated): boolean {
  const paths = seen.get(node) ?? new Set();
  const isKnown = paths.has(path.join('.'));
  seen.set(node, paths.add(path.join('.')));
  return !isKnown;
}

export function everyWay(start: Stated, stepOf: (at: Stated) => Next): boolean {
  const seen = new Map<TSESTree.Node, Set<string>>();
  const ways = [start];
  let left = MAX_WAYS;
  for (const at of ways) {
    if (!isNew(seen, at)) {
      continue;
    }
    left -= 1;
    const next = left >= 0 && at.path.length <= MAX_MEMBERS && stepOf(at);
    if (next === false) {
      return false;
    }
    if (next !== true) {
      appendAll(ways, next);
    }
  }
  return true;
}
