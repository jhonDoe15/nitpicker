import { nodesOf, onlyStatement, present } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearMatch } from '../near-types.mts';
import { isPlainValue } from './plain-values.mts';

const CALLS = new Set(['call', 'new']);
const CALLS_WORTH_SHARING = 3;
const PASSING = new Set(['return', 'evaluate', 'throw']);
const RUST_FILE = /\.rs$/u;
const WRAPPERS = new Set(['unary', 'expression']);

function isPlainStatement({ kind, children }: TreeNode): boolean {
  return PASSING.has(kind) && children.every(isPlainValue);
}

function isPlainHandler({ kind, value, children }: TreeNode): boolean {
  return (
    kind === 'statement' &&
    value === 'catch' &&
    present(children.at(-1)).children.every(isPlainStatement)
  );
}

function guardedStatement(statement: TreeNode): TreeNode | undefined {
  const [block, ...handlers] = statement.children;
  const isGuard = statement.kind === 'statement' && statement.value === 'try';
  return isGuard && handlers.every(isPlainHandler) ? onlyStatement(block) : statement;
}

function holdsCall(value: TreeNode): boolean {
  const layers = [value];
  for (const { kind, children } of layers) {
    const inner = WRAPPERS.has(kind) ? children.at(-1) : undefined;
    if (inner !== undefined) {
      layers.push(inner);
    }
  }
  return CALLS.has(String(layers.at(-1)?.kind));
}

function onlyCalls({ children }: TreeNode): boolean {
  const statement = onlyStatement(children[2]);
  const passed = statement && guardedStatement(statement);
  return passed !== undefined && isPlainStatement(passed) && passed.children.some(holdsCall);
}

function composesCalls({ finding, pair: [{ tree }] }: NearMatch): boolean {
  const calls = nodesOf(tree).filter(({ kind }) => CALLS.has(kind));
  return finding.verdict === 'same' && calls.length >= CALLS_WORTH_SHARING;
}

export function onlyPassOnCall(match: NearMatch): boolean {
  return (
    match.pair.every(({ file, tree }) => !RUST_FILE.test(file) && onlyCalls(tree)) &&
    !composesCalls(match)
  );
}
