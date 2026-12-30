import { textOf } from '../../../../../shared/values/readers.mts';
import { NULL_FALL_THROUGH_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { endingCalls } from '../../reporting/null-findings/ending-calls/ending-calls.mts';
import { textIndex } from '../../reporting/source-facts/source-index.mts';
import { type ReviewRow, reviewRows } from '../engine-rows/review-rows.mts';
import { type MainSourceOptions, mainSourceTexts } from '../java-sources.mts';

function fallThroughMessage(name: string, kotlin: boolean, use?: string): string {
  const target = use === undefined ? 'code that uses' : `\`${use}\`, which uses`;
  const form = kotlin ? 'an `else`, `return` or `throw`' : '`return` (or an `else`)';
  return (
    `The null branch handles \`${name}\` and then falls through to ${target} \`${name}\`; ` +
    `add ${form} so the null case is handled once.`
  );
}

function withoutEndedBranches(
  projectRoot: string,
  options: MainSourceOptions,
  rows: readonly ReviewRow[],
): readonly ReviewRow[] {
  if (rows.length === 0) {
    return rows;
  }
  const texts = mainSourceTexts(projectRoot, options).filter(({ kotlin }) => !kotlin);
  const ending = endingCalls(textIndex(texts), options.policy?.neverReturns ?? []);
  return rows.filter(({ file, line, data }) => !ending.endsIfAt(file, line, textOf(data['name'])));
}

export function readNullFallThroughFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [NULL_FALL_THROUGH_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  const found = rows.filter(({ rule }) => rule === NULL_FALL_THROUGH_RULE);
  return withoutEndedBranches(projectRoot, options, found).map(
    ({ rule, file, kotlin, line, data }) => {
      const name = textOf(data['name']);
      return finding({
        rule,
        file,
        line,
        symbol: name,
        key: `${file}:${textOf(data['method'])}:${name}`,
        message: fallThroughMessage(name, kotlin, textOf(data['use'])),
      });
    },
  );
}

export const NULL_FALL_THROUGH_ALLOWED = fallThroughMessage('<value>', false);
