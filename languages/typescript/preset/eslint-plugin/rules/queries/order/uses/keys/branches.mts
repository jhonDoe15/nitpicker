import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import { unwrapped } from '../../../../security/security-values.mts';
import type { Tables } from './column-facts.mts';

type Way = typeof HELD | typeof OTHER;
export type PickBranch = (condition: string) => Way | undefined;
type Branches = ReadonlyMap<string, Way>;

const HELD = 0;
const OTHER = 1;
const MAX_BRANCHES = 32;

export function holdsInEachBranch(holds: (pick: PickBranch) => boolean): boolean {
  const pending: Branches[] = [new Map()];
  for (const branches of pending) {
    const open: string[] = [];
    const isHeld = holds((condition) => {
      const way = branches.get(condition);
      if (way === undefined) {
        open.push(condition);
      }
      return way;
    });
    const [condition] = open;
    if (!isHeld && (condition === undefined || pending.length >= MAX_BRANCHES)) {
      return false;
    }
    if (!isHeld && condition !== undefined) {
      pending.push(new Map([...branches, [condition, HELD]]));
      pending.push(new Map([...branches, [condition, OTHER]]));
    }
  }
  return true;
}

type Choice = { readonly test: TSESTree.Node; readonly parts: readonly TSESTree.Node[] };

function choiceOf(node: TSESTree.Node): Choice | undefined {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return { test: node.test, parts: [node.consequent, node.alternate] };
  }
  return node.type === AST_NODE_TYPES.LogicalExpression && node.operator === '&&'
    ? { test: node.left, parts: [node.right] }
    : undefined;
}

export function chosen(tables: Tables, node: TSESTree.Node): TSESTree.Node | undefined {
  const pending = [node];
  for (const current of pending) {
    const target = unwrapped(tables.resolve(current));
    const choice = choiceOf(target);
    if (choice === undefined) {
      return target;
    }
    const way = tables.pick(tables.labelOf(choice.test));
    const part = way === undefined ? undefined : choice.parts[way];
    appendAll(pending, part === undefined ? [] : [part]);
  }
  return undefined;
}
