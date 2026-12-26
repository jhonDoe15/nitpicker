import { pairOf, tripleOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearMatch, NearRun, NearSide } from '../near-types.mts';
import { isPlainValue } from './plain-values.mts';

const CONSTRUCTOR = /\.(?:<init>\(.*|constructor)$/u;
const CALLS = new Set(['call', 'new']);
const OTHER_CONSTRUCTORS = new Set<string | undefined>(['super', 'this']);

function isPassedOn(value: TreeNode): boolean {
  const parts = CALLS.has(value.kind) ? value.children : [value];
  return isPlainValue(value) && !parts.some(holdsCall);
}

function holdsCall({ kind, children }: TreeNode): boolean {
  return CALLS.has(kind) || children.some(({ kind: inner }) => CALLS.has(inner));
}

function isField({ kind, children }: TreeNode): boolean {
  return kind === 'name' || children[0]?.kind === 'this';
}

function isStore(node: TreeNode): boolean {
  if (node.kind !== 'assign' || node.value !== '=') {
    return false;
  }
  const [target, stored] = pairOf(node);
  return isField(target) && isPassedOn(stored);
}

function isOtherConstructor({ kind, children: [callee, ...given] }: TreeNode): boolean {
  return kind === 'call' && OTHER_CONSTRUCTORS.has(callee?.value) && given.every(isPassedOn);
}

function onlyFills({ kind, children: [done] }: TreeNode): boolean {
  return kind === 'evaluate' && done !== undefined && (isStore(done) || isOtherConstructor(done));
}

function statementsOf(tree: TreeNode, run: NearRun | undefined): readonly TreeNode[] {
  const statements = tripleOf(tree)[2].children;
  return run === undefined
    ? statements
    : statements.filter(({ start, end }) => Number(start) <= run.end && Number(end) >= run.start);
}

function classOf({ file, name }: NearSide): string {
  return `${file}#${name.replace(CONSTRUCTOR, '')}`;
}

export function onlyFillsFields({ finding, pair }: NearMatch): boolean {
  const [here, other] = pair;
  return (
    classOf(here) !== classOf(other) &&
    pair.every(
      ({ name, side, tree }) =>
        CONSTRUCTOR.test(name) && statementsOf(tree, finding.run?.[side]).every(onlyFills),
    )
  );
}
