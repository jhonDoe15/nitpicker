import { nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import { readsSameMembers } from './compared-members.mts';

type Allowed = {
  readonly kinds: ReadonlySet<string>;
  readonly operators: ReadonlySet<string | undefined>;
  readonly expressions: ReadonlySet<string | undefined>;
  readonly calls: RegExp;
};

const VALUES = ['name', 'this', 'literal', 'member', 'type', 'conditional', 'none'];
const STATEMENTS = ['function', 'parameters', 'parameter', 'block', 'if', 'declare', 'return'];
const COMPARED = ['==', '!=', '===', '!=='];
const LIBRARY = /^(?:Objects|Arrays|Boolean|Byte|Character|Short|Integer|Long|Float|Double)$/u;
const TYPE_NAME = /^(?:[a-z]\w*\.)*(?<type>[A-Z]\w*)$/u;

const EQUALS: Allowed = {
  kinds: new Set([...VALUES, ...STATEMENTS, 'evaluate']),
  operators: new Set([...COMPARED, '&&', '||', '!', 'instanceof', 'is', '!is', '?:']),
  expressions: new Set(['cast', 'as', 'as?', 'class']),
  calls: /^(?:\?\.)?(?:equals|deepEquals|contentEquals|compare|compareTo|canEqual)$/u,
};

const HASH_CODE: Allowed = {
  kinds: new Set([...VALUES, ...STATEMENTS, 'evaluate', 'assign']),
  operators: new Set([...COMPARED, '+', '-', '*', '^', '|', '&', '<<', '>>', '>>>', '?:']),
  expressions: new Set(['cast']),
  calls: /hash|to(?:raw)?(?:int|long)bits$/iu,
};

const CONTRACTS: ReadonlyMap<string, Allowed> = new Map([
  ['equals', EQUALS],
  ['hashCode', HASH_CODE],
]);

function isOwnHelper(callee: TreeNode): boolean {
  const type = TYPE_NAME.exec(String(callee.children[0]?.value))?.groups?.['type'];
  return type !== undefined && !LIBRARY.test(type);
}

function isPlainCall({ children: [callee, ...given] }: TreeNode, { calls }: Allowed): boolean {
  return (
    callee !== undefined &&
    (given.length === 0 || (calls.test(String(callee.value)) && !isOwnHelper(callee)))
  );
}

function isPlainPart(node: TreeNode, allowed: Allowed): boolean {
  if (node.kind === 'binary' || node.kind === 'unary') {
    return allowed.operators.has(node.value);
  }
  if (node.kind === 'expression') {
    return allowed.expressions.has(node.value);
  }
  return node.kind === 'call' ? isPlainCall(node, allowed) : allowed.kinds.has(node.kind);
}

export function onlyTreatsFields(method: string, tree: TreeNode): boolean {
  const allowed = CONTRACTS.get(method);
  return (
    allowed !== undefined &&
    nodesOf(tree).every((node) => isPlainPart(node, allowed)) &&
    readsSameMembers(tree)
  );
}
