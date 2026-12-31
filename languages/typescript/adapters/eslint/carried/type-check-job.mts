import type { Environment } from '../../../../../shared/processes/environment.mts';

/** Names the file with the type check job that a lint's engine call answers beside its rules. */
export const TYPE_CHECK_JOB = 'NITPICKER_LINT_TYPE_CHECK';

export function answerFile(job: string): string {
  return `${job}.answer`;
}

/** What tells the engine call of a lint to check the types too; nothing when the lint carries no type check. */
export function typeCheckArguments(environment: Environment): string[] {
  const job = environment[TYPE_CHECK_JOB];
  return job === undefined ? [] : ['--type-check', job, '--type-check-out', answerFile(job)];
}
