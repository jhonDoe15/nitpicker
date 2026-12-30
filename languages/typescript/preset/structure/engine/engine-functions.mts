import { engineStepLines, type Environment } from '../../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import { isUnanswered } from '../../../../../shared/engine/notices/notice-scope.mts';
import {
  keptSets,
  type KeptTree,
  type SearchedList,
  type SearchedSets,
} from '../../../../../shared/near-duplicates/engine-search.mts';
import { unitIdOf } from '../../../../../shared/rules/near-duplicates/unit-id.mts';
import type { FactUnit } from '../../../../../shared/rules/facts/typed/fact-types.mts';
import type { UnitFact } from '../reuse/near-duplicates/typed/tree-types.mts';

type ProjectUnit = Omit<UnitFact, 'id'>;

export type FunctionSource =
  | {
      readonly path: string;
      readonly display: string;
      readonly names: Readonly<Record<string, string>>;
    }
  | { readonly unit: ProjectUnit };

export type ProjectFunctions = {
  readonly units: readonly ProjectUnit[];
  readonly nearDuplicates?: SearchedSets;
};

type Line = { readonly unit?: FactUnit & ProjectUnit } & Partial<KeptTree> & Partial<SearchedList>;

const FUNCTIONS_STEP = {
  step: 'typescript-functions',
  tool: 'structure',
  label: 'the JavaScript structure analyzer',
  unchecked: 'The near-duplicate, duplicate-branch and result-slip checks',
};

const parseLine: (text: string) => Line = JSON.parse;

function isTree(line: Line): line is KeptTree {
  return line.of !== undefined;
}

function isList(line: Line): line is SearchedList {
  return line.members !== undefined;
}

export function engineFunctions(
  lines: readonly FunctionSource[],
  environment: Environment,
): ProjectFunctions {
  const request = { lines, environment, step: FUNCTIONS_STEP };
  const kept = engineStepLines('typescript-functions', request, (out) => [
    ...readEngineLinesSync(out, parseLine),
  ]);
  if (kept === undefined || isUnanswered(kept)) {
    return { units: [] };
  }
  const units = kept.flatMap(({ unit }) => unit ?? []);
  const identified = units.map((unit) => ({ ...unit, id: unitIdOf(unit) }));
  const found = {
    units: identified,
    trees: kept.filter((line) => isTree(line)),
    lists: kept.filter((line) => isList(line)),
  };
  return { units, nearDuplicates: keptSets(found, environment) };
}
