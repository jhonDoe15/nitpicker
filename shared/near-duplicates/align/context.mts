import { isTypeSlot } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';

export type AlignContext = {
  readonly write: boolean;
  readonly type: boolean;
  readonly callee: boolean;
};

export const ROOT_CONTEXT: AlignContext = Object.freeze({
  write: false,
  type: false,
  callee: false,
});

const PATTERN_HOLDERS = new Set<string | undefined>(['let_condition', 'match_pattern']);
const WRITE_TARGETS: Readonly<Record<string, number>> = {
  declare: 1,
  parameter: 1,
  foreach: 1,
  assign: 0,
  update: 0,
};

function isWritten({ kind, value }: TreeNode, index: number): boolean {
  return (
    WRITE_TARGETS[kind] === index ||
    (kind === 'expression' && PATTERN_HOLDERS.has(value) && index === 0)
  );
}

export function childContext(node: TreeNode, index: number): AlignContext {
  return {
    write: isWritten(node, index),
    type: isTypeSlot(node, index),
    callee: node.kind === 'call' && index === 0,
  };
}

export function patternContext(context: AlignContext): AlignContext {
  return { ...context, write: true };
}
