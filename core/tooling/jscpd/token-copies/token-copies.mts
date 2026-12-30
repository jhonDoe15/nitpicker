import { type Environment, engineStepLines } from '../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../shared/engine/engine-rows.mts';
import { isUnanswered } from '../../../../shared/engine/notices/notice-scope.mts';
import { fieldOf, optionalText, parseJson } from '../../../../shared/values/readers.mts';

export type CopyScan = Readonly<Record<string, unknown>> & {
  readonly project: string;
  readonly path: readonly string[];
};

export const JSCPD_VERSION = '5.0.16';
const TOKEN_COPIES = 'token-copies';
const STEP = {
  step: TOKEN_COPIES,
  tool: 'duplicates',
  label: 'jscpd',
  unchecked: 'The check for copied code',
};

function answered(answer: unknown): unknown {
  const problem = optionalText(fieldOf(answer, 'problem'));
  if (problem !== undefined) {
    throw new Error(problem);
  }
  return answer;
}

export function tokenCopies(
  scans: readonly CopyScan[],
  environment: Environment,
): readonly unknown[] | undefined {
  const answers = engineStepLines(
    TOKEN_COPIES,
    { lines: scans, environment, step: STEP },
    (out) => [...readEngineLinesSync(out, parseJson)],
  );
  return isUnanswered(answers) ? undefined : (answers ?? []).map(answered);
}
