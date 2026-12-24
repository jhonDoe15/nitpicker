import { labelOfTag } from '../../../../logic/bitvectors/widths.mts';
import { nodesOf, present, rebuild } from '../../../../near-duplicates/tree/nodes.mts';
import type { WidthLabel } from '../../../../logic/typed/term-types.mts';
import type { FlowNode, FlowScope } from '../../typed/decided-types.mts';

type Sides = readonly [FlowNode, FlowNode];

const OBJECTS = 'java.util.Objects';
const BOX_WIDTHS = new Map<string, WidthLabel>([
  ['Integer', 'int'],
  ['Long', 'long'],
  ['Character', 'char'],
]);

function isValueLiteral(node: FlowNode): boolean {
  return (
    node.kind === 'literal' &&
    (node.literal === 'string' || node.literal === 'boolean' || node.literal === 'enum')
  );
}

function isBoxed(literal: FlowNode, other: FlowNode, scope: FlowScope): boolean {
  const type =
    other.kind === 'name' && other.value !== undefined ? scope.types.get(other.value) : undefined;
  if (literal.kind !== 'literal') {
    return false;
  }
  const width = type === undefined ? undefined : BOX_WIDTHS.get(type);
  const written = literal.bits === undefined ? undefined : labelOfTag(literal);
  return width !== undefined && (written ?? literal.literal) === width;
}

function isValueEquality([left, right]: Sides, scope: FlowScope): boolean {
  return (
    isValueLiteral(left) ||
    isValueLiteral(right) ||
    isBoxed(left, right, scope) ||
    isBoxed(right, left, scope)
  );
}

function equalsCallee(call: FlowNode): FlowNode | undefined {
  const [callee] = call.children;
  const isEquals = callee?.kind === 'member' && callee.value === 'equals';
  return call.kind === 'call' && isEquals ? callee : undefined;
}

function isObjectsClass(owner: FlowNode | undefined): boolean {
  return owner?.kind === 'name' && owner.binding === 'free' && owner.value === OBJECTS;
}

function argumentSides(passed: readonly FlowNode[]): Sides | undefined {
  return passed.length === 2 ? [present(passed[0]), present(passed[1])] : undefined;
}

function receiverSides(
  owner: FlowNode | undefined,
  passed: readonly FlowNode[],
): Sides | undefined {
  return passed.length === 1 && owner !== undefined ? [owner, present(passed[0])] : undefined;
}

function equalsSides(call: FlowNode): Sides | undefined {
  const callee = equalsCallee(call);
  if (callee === undefined) {
    return undefined;
  }
  const passed = call.children.slice(1);
  const [owner] = callee.children;
  return isObjectsClass(owner) ? argumentSides(passed) : receiverSides(owner, passed);
}

function equalityOf(call: FlowNode, scope: FlowScope): FlowNode | undefined {
  const sides = equalsSides(call);
  if (sides === undefined || !isValueEquality(sides, scope)) {
    return undefined;
  }
  return { ...call, kind: 'binary', value: '==', equal: true, children: sides };
}

function enumOf(node: FlowNode, scope: FlowScope): FlowNode | undefined {
  const [owner] = node.children;
  const constant =
    owner?.kind === 'name' ? `${String(owner.text)}.${String(node.value)}` : undefined;
  return node.kind === 'member' && constant !== undefined && scope.enums.has(constant)
    ? { kind: 'literal', literal: 'enum', value: constant, text: constant, children: [] }
    : undefined;
}

function isRewritable(node: FlowNode): boolean {
  return node.kind === 'member';
}

export function withValueEquality(node: FlowNode, scope: FlowScope): FlowNode {
  if (!nodesOf(node).some(isRewritable)) {
    return node;
  }
  return rebuild(node, (current: FlowNode, children: FlowNode[]): FlowNode => {
    const built = { ...current, children };
    return enumOf(built, scope) ?? equalityOf(built, scope) ?? built;
  });
}
