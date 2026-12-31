import path from 'node:path';
import { writeLines } from '../../../../../shared/filesystem.mts';
import {
  linesQuestion,
  type EngineQuestion,
} from '../../../../../shared/engine/model/engine-answers.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import type { ReportLine } from '../../../../../shared/rules/near-duplicates/report/engine-report.mts';
import type { FactUnit } from '../../../../../shared/rules/facts/typed/fact-types.mts';
import type { UnitFact } from '../reuse/near-duplicates/typed/tree-types.mts';

type ProjectUnit = Omit<UnitFact, 'id'>;

export type ProjectFunctions = {
  readonly units: readonly ProjectUnit[];
  readonly reported: readonly ReportLine[];
};

type Line = {
  readonly unit?: FactUnit & ProjectUnit;
  readonly report?: ReportLine;
};

/** The step in the notices of the checks that read the functions. */
export const FUNCTIONS_STEP = {
  step: 'typescript-functions',
  tool: 'structure',
  label: 'the JavaScript structure analyzer',
  unchecked: 'The near-duplicate, duplicate-branch and result-slip checks',
};

function isLine(value: unknown): value is Line {
  return ['unit', 'report'].some((field) => fieldOf(value, field) !== undefined);
}

/** Asks for the near duplicates of the files, and for the functions that are judged alone. */
export function functionsQuestion(
  files: { readonly projectRoot: string; readonly files: readonly string[] },
  excepted: readonly string[],
): EngineQuestion {
  const question = linesQuestion([FUNCTIONS_STEP.step], files);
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
export function functionsIn(answer: unknown): ProjectFunctions {
  const kept = listOf(answer).filter((line) => isLine(line));
  if (kept.length < listOf(answer).length) {
    throw new TypeError(`${FUNCTIONS_STEP.step} answered with lines that are not its own`);
  }
  return {
    units: kept.flatMap(({ unit }) => unit ?? []),
    reported: kept.flatMap(({ report }) => report ?? []),
  };
}
