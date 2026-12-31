import path from 'node:path';
import { writeLines } from '../../../../../shared/filesystem.mts';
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
  readonly reported?: readonly unknown[] | undefined;
};

type Line = {
  readonly unit?: FactUnit & ProjectUnit;
  readonly report?: unknown;
} & Partial<KeptTree> &
  Partial<SearchedList>;

/** The step in the notices of the checks that read the functions. */
export const FUNCTIONS_STEP = {
  step: 'typescript-functions',
  tool: 'structure',
  label: 'the JavaScript structure analyzer',
  unchecked: 'The near-duplicate, duplicate-branch and result-slip checks',
};

function isLine(value: unknown): value is Line {
  return ['unit', 'of', 'members', 'report'].some((field) => fieldOf(value, field) !== undefined);
}

function isTree(line: Line): line is KeptTree {
  return line.of !== undefined;
}

function isList(line: Line): line is SearchedList {
  return line.members !== undefined;
}

/** Asks for the functions of the files that may be copies or repeat a branch, and their copies. */
export function functionsQuestion(
  files: { readonly projectRoot: string; readonly files: readonly string[] },
  excepted?: readonly string[],
): EngineQuestion {
  const question = linesQuestion([FUNCTIONS_STEP.step], files);
  if (excepted === undefined) {
    return question;
  }
  return {
    ...question,
    argumentsIn: (folder) => {
      const listed = path.join(folder, 'excepted');
      writeLines(listed, excepted, (file) => JSON.stringify(file));
      return [...question.argumentsIn(folder), '--excepted', listed];
    },
  };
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
  const reports = kept.flatMap(({ report }) => (report === undefined ? [] : [report]));
  const reported = reports.includes(null) ? undefined : reports;
  return { units, nearDuplicates: keptSets(found, environment), reported };
}
