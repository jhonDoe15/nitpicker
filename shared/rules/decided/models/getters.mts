import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { DecidedUnit, FlowNode } from '../typed/decided-types.mts';

const LABEL = /^(?<owner>[\w$]+)\.(?<name>[\w$]+)\(/u;

function returnedValue(tree: FlowNode): FlowNode | undefined {
  const body = tree.children[2];
  const [only, ...rest] = body?.kind === 'block' ? body.children : [];
  return rest.length === 0 && only?.kind === 'return' ? only.children[0] : undefined;
}

function isOwnField(value: FlowNode): boolean {
  return (
    (value.kind === 'name' && value.binding === 'free') ||
    (value.kind === 'member' && value.children[0]?.kind === 'this')
  );
}

function returnedField(tree: FlowNode): boolean {
  const value = returnedValue(tree);
  return value !== undefined && isOwnField(value) && value.unstable !== true;
}

function isFieldGetter({ final, tree }: DecidedUnit): boolean {
  return (
    final &&
    tree.kind === 'function' &&
    present(tree.children[1]).children.length === 0 &&
    returnedField(tree)
  );
}

function getterName(unit: DecidedUnit): string | undefined {
  const groups = LABEL.exec(unit.name)?.groups;
  const owner = groups?.['owner'];
  const name = groups?.['name'];
  const isLabelled = owner !== undefined && name !== undefined;
  return isLabelled && isFieldGetter(unit) ? `${owner}#${name}` : undefined;
}

export function getterTable(units: readonly DecidedUnit[]): Map<string, Set<string>> {
  const getters = new Map<string, Set<string>>();
  for (const unit of units) {
    const getter = getterName(unit);
    if (getter !== undefined) {
      getters.set(unit.file, (getters.get(unit.file) ?? new Set<string>()).add(getter));
    }
  }
  return getters;
}
