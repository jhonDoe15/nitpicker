import { nodesOf, onlyStatement, present, tripleOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearMatch, NearSide } from '../near-types.mts';
import { isPlainValue } from './plain-values.mts';

const CALLS = new Set(['call', 'new']);
const CALLS_WORTH_SHARING = 3;
const CALLS_OF_A_CHAIN = 6;
const OWN_MEMBER = /^(?:[a-z]\w*\.)*(?<owner>[\w$.]+)#(?<member>.+)$/u;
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

function callsIn({ tree }: NearSide): number {
  return nodesOf(tripleOf(tree)[2]).filter(({ kind }) => CALLS.has(kind)).length;
}

function ownMember({ value = '' }: TreeNode, { name }: NearSide): string | undefined {
  const { owner, member } = OWN_MEMBER.exec(value)?.groups ?? {};
  return owner !== undefined && name.startsWith(`${owner}.`) ? member : undefined;
}

function areEqualForTheirClass({ finding, pair }: NearMatch): boolean {
  const [here, other] = pair.toSorted((left, right) => left.side - right.side);
  const holesOfTheirClass = finding.parameters.filter(({ a, b }) => {
    const member = ownMember(a, present(here));
    return member !== undefined && member === ownMember(b, present(other));
  });
  return (
    finding.verdict === 'same' ||
    (finding.verdict === 'parameterizable' &&
      holesOfTheirClass.length === finding.parameters.length)
  );
}

function composesCalls(match: NearMatch): boolean {
  const calls = match.pair.map(callsIn);
  return (
    calls.every((count) => count >= CALLS_OF_A_CHAIN) ||
    (calls.every((count) => count >= CALLS_WORTH_SHARING) && areEqualForTheirClass(match))
  );
}

export function onlyPassOnCall(match: NearMatch): boolean {
  return (
    match.pair.every(({ file, tree }) => !RUST_FILE.test(file) && onlyCalls(tree)) &&
    !composesCalls(match)
  );
}
