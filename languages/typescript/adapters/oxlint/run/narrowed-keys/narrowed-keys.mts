import {
  type EngineFinding,
  isWithoutTypes,
} from '../../../../../../shared/engine/engine-rows.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import type { LintResult, OxlintPlan } from '../../plan/oxlint-shapes.mts';
import { typedLinterOf } from '../../programs/typed-linter/typed-linter-choice.mts';

/** The engine rule that names the object keys a union deprecates, though not in every member the object can be. */
export const NARROWED_KEYS_RULE = '_NarrowedDeprecatedKeys';

const NO_DEPRECATED = '@typescript-eslint/no-deprecated';
const REPORTED_NAME = `nitpicker/${NARROWED_KEYS_RULE}`;

function hasDeprecationRule(rules: Readonly<Record<string, unknown>>): boolean {
  return Object.hasOwn(rules, NO_DEPRECATED);
}

/** The files whose linter reports such keys: the one inside tsrs does, the pinned tsgolint does not. */
export function filesToNarrow(plan: OxlintPlan, environment: Environment): ReadonlySet<string> {
  const files = plan.groups
    .filter(({ rules }) => hasDeprecationRule(rules))
    .flatMap((group) => group.files);
  const reported =
    files.length > 0 && typedLinterOf(readHeadPolicyFile(environment), environment).name === 'tsrs';
  return new Set(reported ? files : []);
}

/** Whether the engine had the types of every file it was asked about such keys. */
export function answersFor(files: ReadonlySet<string>, rows: readonly EngineFinding[]): boolean {
  return files.size > 0 && !rows.some((row) => files.has(row.file) && isWithoutTypes(row));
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

/** Drops the reports of a deprecated key where the object can be a member of the union that does not deprecate it. */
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
