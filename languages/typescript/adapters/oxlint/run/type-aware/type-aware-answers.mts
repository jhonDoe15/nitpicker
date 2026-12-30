import {
  type EngineFinding,
  HAND_BACK_RULE,
  isParseFailure,
  isWithoutTypes,
} from '../../../../../../shared/engine/engine-rows.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { passLinterOf } from '../../programs/typed-linter/typed-linter-choice.mts';
import type { TypeAwareRules } from './type-aware-rules.mts';

/** What the engine found for the type-aware rules, and the files it answered them for. */
export type TypeAwareAnswers = {
  readonly rules: ReadonlySet<string>;
  readonly files: ReadonlySet<string>;
  readonly rows: readonly EngineFinding[];
};

/** The answers for the type-aware rules, when the linter they stand for is still the one of the pass. */
export function typeAwareAnswers(
  { environment }: { readonly environment: Environment },
  {
    typeAware: { ids, files },
    unfilteredKeys,
  }: { readonly typeAware: TypeAwareRules; readonly unfilteredKeys: boolean },
  rows: readonly EngineFinding[],
): TypeAwareAnswers | undefined {
  if (ids.size === 0 || passLinterOf({ environment, unfilteredKeys }).name !== 'tsrs') {
    return undefined;
  }
  const unread = new Set(
    rows.filter((row) => isParseFailure(row) || isWithoutTypes(row)).map(({ file }) => file),
  );
  return {
    rules: ids,
    files: new Set([...files].filter((file) => !unread.has(file))),
    rows: rows.flatMap((row) => typeAwareRow(row, ids)),
  };
}

function handedBack(row: EngineFinding, isKept: (ruleId: string) => boolean): EngineFinding[] {
  const message = row.message.split(',').filter(isKept).join(',');
  return message === '' ? [] : [{ ...row, message }];
}

function typeAwareRow(row: EngineFinding, ids: ReadonlySet<string>): EngineFinding[] {
  if (row.rule === HAND_BACK_RULE) {
    return handedBack(row, (ruleId) => ids.has(ruleId));
  }
  return ids.has(row.rule) ? [row] : [];
}

/** The rows of the rules that ESLint and oxlint's plugin host replay. */
export function withoutTypeAwareRows(
  rows: readonly EngineFinding[],
  { ids }: TypeAwareRules,
): readonly EngineFinding[] {
  if (ids.size === 0) {
    return rows;
  }
  return rows.flatMap((row) =>
    row.rule === HAND_BACK_RULE
      ? handedBack(row, (ruleId) => !ids.has(ruleId))
      : [row].filter(({ rule }) => !ids.has(rule)),
  );
}
