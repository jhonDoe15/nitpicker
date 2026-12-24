import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import { textOf } from '../../values/readers.mts';
import type { NearFinding, NearHole, NearPair, NearSide } from './near-types.mts';

const CONTRACT_METHOD = /^(?<owner>.+)\.(?<method>equals|hashCode|toString)\(/u;
const JVM_FILE = /\.(?:java|kts?)$/u;

type Contract = { readonly owner: string; readonly method: string };

function contractOf({ file, name }: NearSide): Contract | undefined {
  const groups = JVM_FILE.test(file) ? CONTRACT_METHOD.exec(name)?.groups : undefined;
  const owner = groups?.['owner']?.split('.').at(-1);
  const method = groups?.['method'];
  return owner === undefined || method === undefined ? undefined : { owner, method };
}

function simpleName(qualified: string): string {
  return qualified.slice(qualified.search(/[^.$]*$/u));
}

function ownMember(node: TreeNode, { owner }: Contract): string | undefined {
  const [holder, member] = (node.value ?? '').split('#');
  return node.kind === 'name' && member !== undefined && simpleName(textOf(holder)) === owner
    ? member
    : undefined;
}

function isOwnType(node: TreeNode, { owner }: Contract): boolean {
  return node.kind === 'type' && simpleName(node.value ?? node.text ?? '') === owner;
}

function isString(node: TreeNode): boolean {
  return node.kind === 'literal' && node.literal === 'string';
}

function withoutNames(node: TreeNode, names: readonly string[]): string {
  return names.reduce((text, name) => text.replaceAll(name, ''), node.value ?? node.text ?? '');
}

type Sides = {
  readonly left: Contract;
  readonly right: Contract;
  readonly leftNames: readonly string[];
  readonly rightNames: readonly string[];
};

function isNameHole({ a, b }: NearHole, { left, right, leftNames, rightNames }: Sides): boolean {
  if (ownMember(a, left) !== undefined && ownMember(b, right) !== undefined) {
    return true;
  }
  if (isOwnType(a, left) && isOwnType(b, right)) {
    return true;
  }
  return isString(a) && isString(b) && withoutNames(a, leftNames) === withoutNames(b, rightNames);
}

function namesOf(holes: readonly TreeNode[], contract: Contract): string[] {
  const members = holes.map((node) => ownMember(node, contract));
  return [contract.owner, ...members.filter((member) => member !== undefined)];
}

export function isObjectContractBoilerplate(
  finding: NearFinding,
  [here, other]: NearPair,
): boolean {
  const [first, second] = here.side === 0 ? [here, other] : [other, here];
  const left = contractOf(first);
  const right = contractOf(second);
  const holes = finding.parameters ?? [];
  if (
    finding.verdict !== 'parameterizable' ||
    left === undefined ||
    right === undefined ||
    left.method !== right.method ||
    left.owner === right.owner
  ) {
    return false;
  }
  const sides = {
    left,
    right,
    leftNames: namesOf(
      holes.map(({ a }) => a),
      left,
    ),
    rightNames: namesOf(
      holes.map(({ b }) => b),
      right,
    ),
  };
  return holes.every((hole) => isNameHole(hole, sides));
}
