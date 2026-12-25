import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import { textOf } from '../../values/readers.mts';
import { isArgumentAs, sameLibraryType, simpleName } from './contracts/argument.mts';
import { onlyTreatsFields } from './contracts/plain-contract.mts';
import { onlyCombinesFields } from './contracts/shared-lines.mts';
import type { NearFinding, NearHole, NearPair, NearSide } from './near-types.mts';
import { isJvmFile } from './unit-id.mts';

const CONTRACT_METHOD = /^(?<owner>.+)\.(?<method>equals|hashCode|toString)\(/u;

type Contract = { readonly owner: string; readonly method: string; readonly tree: TreeNode };

function contractOf(side: NearSide): Contract | undefined {
  const { name, tree } = side;
  const groups = isJvmFile(side) ? CONTRACT_METHOD.exec(name)?.groups : undefined;
  const owner = groups?.['owner']?.split('.').at(-1);
  const method = groups?.['method'];
  return owner === undefined || method === undefined ? undefined : { owner, method, tree };
}

function ownMember(node: TreeNode, { owner }: Contract): string | undefined {
  if (node.kind === 'member' && node.children[0]?.kind === 'this') {
    return node.value;
  }
  const [holder, member] = (node.value ?? '').split('#');
  return node.kind === 'name' && member !== undefined && simpleName(textOf(holder)) === owner
    ? member
    : undefined;
}

function argumentMember(node: TreeNode, { owner, tree }: Contract): string | undefined {
  const [holder] = node.children;
  return node.kind === 'member' && holder !== undefined && isArgumentAs(owner, holder, tree)
    ? node.value
    : undefined;
}

function plainName({ kind, binding, value }: TreeNode): string | undefined {
  return kind === 'name' && binding === 'free' && value !== undefined && /^\w+$/u.test(value)
    ? value
    : undefined;
}

function ownName(node: TreeNode, contract: Contract): string | undefined {
  return ownMember(node, contract) ?? plainName(node);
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
  readonly ownPairs: ReadonlySet<string>;
  readonly argumentPairs: ReadonlySet<string>;
};

function pairOf(left: string | undefined, right: string | undefined): string | undefined {
  return left === undefined || right === undefined ? undefined : `${left}|${right}`;
}

function isSameFieldOfArgument({ a, b }: NearHole, sides: Sides): boolean {
  const { left, right, ownPairs, argumentPairs } = sides;
  const read = pairOf(argumentMember(a, left), argumentMember(b, right));
  const named = pairOf(ownName(a, left), ownName(b, right));
  return (
    (read !== undefined && ownPairs.has(read)) || (named !== undefined && argumentPairs.has(named))
  );
}

function isNameHole(hole: NearHole, sides: Sides): boolean {
  const { a, b } = hole;
  const { left, right, leftNames, rightNames } = sides;
  if (
    pairOf(ownMember(a, left), ownMember(b, right)) !== undefined ||
    (isOwnType(a, left) && isOwnType(b, right)) ||
    isSameFieldOfArgument(hole, sides) ||
    sameLibraryType(a, b)
  ) {
    return true;
  }
  return isString(a) && isString(b) && withoutNames(a, leftNames) === withoutNames(b, rightNames);
}

function namesOf(holes: readonly TreeNode[], contract: Contract): string[] {
  const members = holes.map((node) => ownMember(node, contract));
  return [contract.owner, ...members.filter((member) => member !== undefined)];
}

function sidesOf(holes: readonly NearHole[], left: Contract, right: Contract): Sides {
  function pairsOf(read: (node: TreeNode, contract: Contract) => string | undefined): Set<string> {
    const pairs = holes.map(({ a, b }) => pairOf(read(a, left), read(b, right)));
    return new Set(pairs.filter((pair) => pair !== undefined));
  }
  return {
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
    ownPairs: pairsOf(ownName),
    argumentPairs: pairsOf(argumentMember),
  };
}

function separateContracts([here, other]: NearPair): [Contract, Contract] | undefined {
  const [first, second] = here.side === 0 ? [here, other] : [other, here];
  const left = contractOf(first);
  const right = contractOf(second);
  return left && right && left.method === right.method && left.owner !== right.owner
    ? [left, right]
    : undefined;
}

export function isObjectContractBoilerplate(finding: NearFinding, pair: NearPair): boolean {
  const contracts = separateContracts(pair);
  if (contracts === undefined) {
    return false;
  }
  const [left, right] = contracts;
  if (
    finding.verdict === 'parameterizable' &&
    contracts.every(({ method, tree }) => onlyTreatsFields(method, tree))
  ) {
    return true;
  }
  if (finding.verdict === 'parameterizable') {
    const holes = finding.parameters;
    const sides = sidesOf(holes, left, right);
    return holes.every((hole) => isNameHole(hole, sides));
  }
  const run = finding.run?.[0];
  return run !== undefined && onlyCombinesFields(left.method, left, run);
}
