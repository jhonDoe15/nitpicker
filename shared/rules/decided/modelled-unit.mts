import { labelParts } from '../../near-duplicates/proof/inline.mts';
import { predicateTable, withPredicates } from './predicate-reading/predicates.mts';
import { getterTable } from './models/getters.mts';
import { modelledTree } from './models/annotate.mts';
import { declaredTypes } from './models/types.mts';
import { goTypedTree } from './widths/go-typed-tree.mts';
import { typedTree } from './widths/typed-tree.mts';
import { present } from '../../near-duplicates/tree/nodes.mts';
import type { DecidedUnit, FlowNode, ModelScope, SharedTables } from './typed/decided-types.mts';

export function modelledUnit(unit: DecidedUnit, shared: SharedTables): FlowNode {
  const getters = shared.getters;
  const tree = present(unit.tree);
  const scope: ModelScope = {
    types: declaredTypes(tree),
    getters: new Set(getters.get(unit.file)),
    owner: /^(?<owner>[\w$]+)\./u.exec(unit.name)?.groups?.['owner'],
    python: unit.file.endsWith('.py'),
    kotlin: unit.file.endsWith('.kt'),
    go: unit.file.endsWith('.go'),
    resolver:
      unit.imports === undefined
        ? undefined
        : { imports: unit.imports, classes: shared.classes, kotlin: unit.file.endsWith('.kt') },
  };
  const modelledOnes = modelledTree(withPredicates(tree, { table: shared.helpers, unit }), scope);
  if (scope.python) {
    return modelledOnes;
  }
  return scope.go ? goTypedTree(modelledOnes, scope) : typedTree(modelledOnes, scope);
}

function topLevelKotlinNames(units: readonly DecidedUnit[]): Set<string> {
  return new Set(
    units
      .filter((unit) => unit.file.endsWith('.kt'))
      .map((unit) => labelParts(unit.name))
      .flatMap((parts) => (parts?.owner === '' ? [parts.name] : [])),
  );
}

export function sharedTables(units: readonly DecidedUnit[]): SharedTables {
  return {
    getters: getterTable(units),
    helpers: predicateTable(units),
    defined: topLevelKotlinNames(units),
    classes: new Set(units.flatMap((unit) => unit.imports?.classes ?? [])),
  };
}
