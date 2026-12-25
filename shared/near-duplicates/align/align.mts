import { depthFirst } from '../../traversal.mts';
import { createKeyCache } from '../tree/keys.mts';
import { NONE, categoryOf, isBound, present } from '../tree/nodes.mts';
import type { AlignState, KeyCache, TreeNode } from '../tree/tree-types.mts';
import { ROOT_CONTEXT, childContext, patternContext } from './context.mts';
import type { AlignContext } from './context.mts';
import { alignedSlots } from './lists.mts';
import { isUnlike, sameMeaning } from './meaning.mts';
import { addConflict, addGap, addHole, createState, mapBound, sharedNode } from './state.mts';

type Entry = {
  readonly left: TreeNode;
  readonly right: TreeNode;
  readonly context: AlignContext;
  readonly into: { readonly children: TreeNode[] };
  readonly slot: number;
  next?: readonly Entry[];
};

type Decision = { readonly template: TreeNode; readonly next: readonly Entry[] };

export type Alignment = {
  readonly state: AlignState;
  readonly template: TreeNode;
  readonly statements?: readonly [readonly TreeNode[], readonly TreeNode[]];
};

function sameHead(left: TreeNode, right: TreeNode): boolean {
  return (
    left.kind === right.kind &&
    sameMeaning(left, right) &&
    left.literal === right.literal &&
    left.children.length === right.children.length
  );
}

function leaf(template: TreeNode): Decision {
  return { template, next: [] };
}

function descend(state: AlignState, entry: Entry, pattern = false): Decision {
  const { left, right } = entry;
  const template = sharedNode(state, left);
  const next = left.children.map((child, slot) => ({
    left: child,
    right: present(right.children[slot]),
    context: pattern ? patternContext(childContext(left, slot)) : childContext(left, slot),
    into: template,
    slot,
  }));
  return { template, next };
}

function alignName(state: AlignState, { left, right }: Entry): TreeNode | undefined {
  if (isBound(left) && isBound(right)) {
    return mapBound(state, [left, right]);
  }
  if (!isBound(left) && !isBound(right) && sameMeaning(left, right)) {
    return sharedNode(state, left);
  }
  return undefined;
}

function alignTarget(state: AlignState, entry: Entry): Decision {
  const { left, right } = entry;
  if (left.kind === 'name' && right.kind === 'name') {
    return leaf(alignName(state, entry) ?? addConflict(state));
  }
  if (!sameHead(left, right)) {
    return leaf(addConflict(state));
  }
  return descend(state, entry, left.kind === 'expression');
}

function boundMethod(node: TreeNode): boolean {
  return node.kind === 'member' || node.kind === 'index';
}

function valueHole(state: AlignState, { left, right, context }: Entry): Decision {
  if (isUnlike(left, right) || (context.callee && (boundMethod(left) || boundMethod(right)))) {
    return leaf(addConflict(state));
  }
  return leaf(addHole(state, { kind: 'value', pair: [left, right] }));
}

function alignExpression(state: AlignState, entry: Entry): Decision {
  const { left, right } = entry;
  if (left.kind === 'name' && right.kind === 'name') {
    const name = alignName(state, entry);
    return name === undefined ? valueHole(state, entry) : leaf(name);
  }
  if (!sameHead(left, right) || left.kind === 'name') {
    return valueHole(state, entry);
  }
  return descend(state, entry);
}

function alignType(state: AlignState, entry: Entry): Decision {
  const { left, right } = entry;
  if (left.kind === 'none' || right.kind === 'none') {
    return leaf(NONE);
  }
  if (left.kind !== 'type' || right.kind !== 'type') {
    return leaf(addConflict(state));
  }
  if (sameMeaning(left, right)) {
    return leaf(sharedNode(state, left));
  }
  if (isUnlike(left, right)) {
    return leaf(addConflict(state));
  }
  return leaf(addHole(state, { kind: 'type', pair: [left, right] }));
}

function alignBlock(state: AlignState, entry: Entry): Decision {
  const template = sharedNode(state, entry.left, 0);
  const next: Entry[] = [];
  for (const slot of alignedSlots(entry.left.children, entry.right.children, state.cachedKey)) {
    if ('node' in slot) {
      template.children.push(addGap(state, slot));
    } else {
      const [left, right] = slot.pair;
      next.push({
        left,
        right,
        context: entry.context,
        into: template,
        slot: template.children.length,
      });
      template.children.push(NONE);
    }
  }
  return { template, next };
}

function alignStructure(state: AlignState, entry: Entry): Decision {
  const { left, right } = entry;
  if (left.kind === 'block' && right.kind === 'block') {
    return alignBlock(state, entry);
  }
  if (
    left.kind === 'parameters' &&
    right.kind === 'parameters' &&
    left.children.length !== right.children.length
  ) {
    return leaf({ kind: 'parameters', children: [] });
  }
  return sameHead(left, right) ? descend(state, entry) : leaf(addConflict(state));
}

function concernsType({ left, right, context }: Entry): boolean {
  return context.type || categoryOf(left) === 'type' || categoryOf(right) === 'type';
}

function decide(state: AlignState, entry: Entry): Decision {
  const { left, right, context } = entry;
  if (left.kind === 'none' && right.kind === 'none') {
    return leaf(NONE);
  }
  if (context.write) {
    return alignTarget(state, entry);
  }
  if (concernsType(entry)) {
    return alignType(state, entry);
  }
  if (categoryOf(left) === 'expression' && categoryOf(right) === 'expression') {
    return alignExpression(state, entry);
  }
  return alignStructure(state, entry);
}

function run(state: AlignState, start: Entry): void {
  for (const entry of depthFirst(start, (current) => present(current.next))) {
    const { template, next } = decide(state, entry);
    entry.into.children[entry.slot] = template;
    entry.next = next;
  }
}

export function alignPair(
  state: AlignState,
  [left, right]: readonly [TreeNode, TreeNode],
): TreeNode {
  const root: { children: TreeNode[] } = { children: [NONE] };
  run(state, { left, right, context: ROOT_CONTEXT, into: root, slot: 0 });
  return present(root.children[0]);
}

export function alignTrees(
  left: TreeNode,
  right: TreeNode,
  cachedKey: KeyCache = createKeyCache(),
): Alignment {
  const state = createState(cachedKey);
  return { state, template: alignPair(state, [left, right]) };
}

function blockOf(children: readonly TreeNode[]): TreeNode {
  return { kind: 'block', children };
}

export function alignLists(
  [left, right]: readonly [readonly TreeNode[], readonly TreeNode[]],
  cachedKey: KeyCache = createKeyCache(),
): Alignment {
  const alignment = alignTrees(blockOf(left), blockOf(right), cachedKey);
  alignment.state.shared -= 1;
  return alignment;
}
