import { nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { Arm } from '../arm-types.mts';
import { hasNoSideEffects } from './side-effects.mts';

function inputsOf({ condition }: Arm): string[] | undefined {
  if (condition === undefined) {
    return [];
  }
  if (!hasNoSideEffects(condition)) {
    return undefined;
  }
  return nodesOf(condition).flatMap(({ kind, value, children }) => {
    const field = kind === 'member' && children[0]?.kind === 'this';
    return (kind === 'name' || field) && value !== undefined ? [value] : [];
  });
}

const EQUALITY = new Set<string | undefined>(['==', '===']);

type Comparison = { readonly subject: string; readonly literal: string };

const CHAIN_KINDS = new Set<string>(['name', 'member', 'this']);

function subjectOf(node: TreeNode): string | undefined {
  const chain = nodesOf(node);
  return chain.every(({ kind }) => CHAIN_KINDS.has(kind))
    ? chain.map(({ kind, value }) => `${kind}:${value ?? ''}`).join()
    : undefined;
}

function literalOf(node: TreeNode | undefined): string | undefined {
  return node?.kind === 'literal' ? node.value : undefined;
}

function comparisonOf({ condition }: Arm): Comparison | undefined {
  if (condition?.kind !== 'binary' || !EQUALITY.has(condition.value)) {
    return undefined;
  }
  const [left, right] = condition.children;
  const subject = left === undefined ? undefined : subjectOf(left);
  const literal = literalOf(right);
  return subject === undefined || literal === undefined ? undefined : { subject, literal };
}

function exclusive(left: readonly Arm[], right: readonly Arm[]): boolean {
  return left.every((arm) => {
    const own = comparisonOf(arm);
    return right.every((other) => {
      const theirs = comparisonOf(other);
      return own !== undefined && own.subject === theirs?.subject && own.literal !== theirs.literal;
    });
  });
}

function independent(left: readonly Arm[], right: readonly Arm[]): boolean {
  if (exclusive(left, right)) {
    return true;
  }
  const inputs = new Set<string>();
  for (const arm of left) {
    const names = inputsOf(arm);
    if (names === undefined) {
      return false;
    }
    for (const name of names) {
      inputs.add(name);
    }
  }
  return right.every((arm) => inputsOf(arm)?.every((name) => !inputs.has(name)));
}

export function unguardedRuns(chain: readonly Arm[], equal: readonly Arm[]): Arm[][] {
  const matches = new Set(equal);
  const runs: Arm[][] = [];
  let current: Arm[] = [];
  let between: Arm[] = [];
  for (const arm of chain) {
    if (!matches.has(arm)) {
      between.push(arm);
      continue;
    }
    if (current.length === 0 || (between.length > 0 && !independent(between, [...current, arm]))) {
      current = [];
      runs.push(current);
    }
    current.push(arm);
    between = [];
  }
  return runs.filter((run) => run.length > 1);
}
