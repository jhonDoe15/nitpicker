import { isBound, nodesOf, present, tripleOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearHole, NearMatch, NearSide } from '../near-types.mts';

const OVERLOADING_FILE = /\.(?:java|kts?)$/u;
const TYPE_LIST = /\([^()]*(?:\([^()]*\)[^()]*)*\)(?:#\d+)?$/u;
const CONSTRUCTOR = /\.<init>\(/u;
const ANY_VALUE = new Set(['Object', 'Any', 'Any?']);
const CALLS = new Set(['call', 'new']);
const BRANCHES = new Set(['if', 'for', 'foreach', 'while', 'do', 'conditional']);
const BRANCHING_VALUES = new Set<string | undefined>(['switch', 'when', '&&', '||', '?:']);
const BRANCHES_WORTH_SHARING = 2;
const BOXED = new Map([
  ['Boolean', 'boolean'],
  ['Byte', 'byte'],
  ['Character', 'char'],
  ['Double', 'double'],
  ['Float', 'float'],
  ['Integer', 'int'],
  ['Long', 'long'],
  ['Short', 'short'],
]);

function methodOf({ file, name }: NearSide): string {
  return `${file}#${name.replace(TYPE_LIST, '')}`;
}

function parametersOf(tree: TreeNode): readonly TreeNode[] {
  return tripleOf(tree)[1].children;
}

function typeOf({ children }: TreeNode): string {
  const type = String(present(children[0]).value);
  return BOXED.get(type) ?? type;
}

function isTypeHole({ a, b }: NearHole): boolean {
  return a.kind === 'type' && b.kind === 'type';
}

function namesOf(parameters: readonly TreeNode[]): Set<string> {
  return new Set(
    parameters
      .flatMap((parameter) => nodesOf(parameter))
      .filter(isBound)
      .map(({ value }) => value),
  );
}

function isBranch({ kind, value }: TreeNode): boolean {
  return BRANCHES.has(kind) || BRANCHING_VALUES.has(value);
}

function onlyPassesOn(tree: TreeNode, names: ReadonlySet<string>): boolean {
  const nodes = nodesOf(tripleOf(tree)[2]);
  const uses = nodes.filter((node) => isBound(node) && names.has(node.value));
  const given = nodes
    .filter(({ kind }) => CALLS.has(kind))
    .flatMap(({ children }) => children.slice(1))
    .filter((node) => isBound(node) && names.has(node.value));
  return (
    given.length > 0 &&
    given.length === uses.length &&
    nodes.filter(isBranch).length < BRANCHES_WORTH_SHARING
  );
}

function changedParameters(here: NearSide, other: NearSide): TreeNode[] {
  const others = parametersOf(other.tree);
  return parametersOf(here.tree).filter(
    (parameter, index) => typeOf(parameter) !== typeOf(present(others[index])),
  );
}

function passesOnChanged(here: NearSide, other: NearSide): boolean {
  const changed = changedParameters(here, other);
  const takesAnyValue = changed.some((parameter) => ANY_VALUE.has(typeOf(parameter)));
  return !takesAnyValue && onlyPassesOn(here.tree, namesOf(changed));
}

function areOverloads([here, other]: NearMatch['pair']): boolean {
  return (
    OVERLOADING_FILE.test(here.file) &&
    !CONSTRUCTOR.test(here.name) &&
    methodOf(here) === methodOf(other) &&
    parametersOf(here.tree).length === parametersOf(other.tree).length
  );
}

export function areOverloadsThatPassOn({ finding, pair }: NearMatch): boolean {
  const [here, other] = pair;
  return (
    finding.run === undefined &&
    finding.parameters.every(isTypeHole) &&
    areOverloads(pair) &&
    passesOnChanged(here, other) &&
    passesOnChanged(other, here)
  );
}
