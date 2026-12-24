import type { EngineFinding } from '../../../../../../shared/engine/engine-rows.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import type { LintResult, OxlintPlan } from '../../plan/oxlint-shapes.mts';
import { typedLinterOf } from '../../programs/typed-linter/typed-linter-choice.mts';

/** The engine rule that names the object keys only union members the object is not deprecate. */
export const NARROWED_KEYS_RULE = '_NarrowedDeprecatedKeys';

const NO_DEPRECATED = '@typescript-eslint/no-deprecated';
const REPORTED_NAME = `nitpicker/${NARROWED_KEYS_RULE}`;

export function hasDeprecationRule(rules: Readonly<Record<string, unknown>>): boolean {
  return Object.hasOwn(rules, NO_DEPRECATED);
}

/** Whether the linter of this run reports such keys: the one inside tsrs does, the pinned tsgolint does not. */
export function asksForNarrowedKeys(plan: OxlintPlan, environment: Environment): boolean {
  return (
    plan.groups.some(({ rules }) => hasDeprecationRule(rules)) &&
    typedLinterOf(readHeadPolicyFile(environment), environment).name === 'tsrs'
  );
}

/** Splits the rows about such keys from the findings of the other rules. */
export function withNarrowedKeys(rows: readonly EngineFinding[]): {
  readonly findings: EngineFinding[];
  readonly narrowedKeys: readonly EngineFinding[];
} {
  return {
    findings: rows.filter(({ rule }) => rule !== REPORTED_NAME),
    narrowedKeys: rows.filter(({ rule }) => rule === REPORTED_NAME),
  };
}

function placeOf(file: string, { line, column }: { line: number; column: number }): string {
  return `${String(line)}:${String(column)}:${file}`;
}

/** Drops the reports of a deprecated key where the object is a member of the union that does not deprecate it. */
export function withoutNarrowedKeys(
  results: readonly LintResult[],
  narrowedKeys: readonly EngineFinding[],
): readonly LintResult[] {
  if (narrowedKeys.length === 0) {
    return results;
  }
  const places = new Set(narrowedKeys.map((key) => placeOf(key.file, key)));
  return results.map((result) => ({
    ...result,
    messages: result.messages.filter(
      (message) =>
        message.ruleId !== NO_DEPRECATED || !places.has(placeOf(result.filePath, message)),
    ),
  }));
}
