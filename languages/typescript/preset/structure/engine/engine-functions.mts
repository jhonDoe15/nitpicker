import {
  linesQuestion,
  type EngineQuestion,
} from '../../../../../shared/engine/model/engine-answers.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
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

export type ProjectFunctions = {
  readonly units: readonly ProjectUnit[];
  readonly nearDuplicates?: SearchedSets;
};

type Line = { readonly unit?: FactUnit & ProjectUnit } & Partial<KeptTree> & Partial<SearchedList>;

/** The step in the notices of the checks that read the functions. */
export const FUNCTIONS_STEP = {
  step: 'typescript-functions',
  tool: 'structure',
  label: 'the JavaScript structure analyzer',
  unchecked: 'The near-duplicate, duplicate-branch and result-slip checks',
};

function isLine(value: unknown): value is Line {
  return ['unit', 'of', 'members'].some((field) => fieldOf(value, field) !== undefined);
}

function isTree(line: Line): line is KeptTree {
  return line.of !== undefined;
}

function isList(line: Line): line is SearchedList {
  return line.members !== undefined;
}

/** Asks for the functions of the files that may be copies or repeat a branch. */
export function functionsQuestion(files: {
  readonly projectRoot: string;
  readonly files: readonly string[];
}): EngineQuestion {
  return linesQuestion([FUNCTIONS_STEP.step], files);
}

/** The functions in the answer to `functionsQuestion`. */
export function functionsIn(answer: unknown, environment: Environment): ProjectFunctions {
  const kept = listOf(answer).filter((line) => isLine(line));
  const units = kept.flatMap(({ unit }) => unit ?? []);
  const identified = units.map((unit) => ({ ...unit, id: unitIdOf(unit) }));
  const found = {
    units: identified,
    trees: kept.filter((line) => isTree(line)),
    lists: kept.filter((line) => isList(line)),
  };
  return { units, nearDuplicates: keptSets(found, environment) };
}
