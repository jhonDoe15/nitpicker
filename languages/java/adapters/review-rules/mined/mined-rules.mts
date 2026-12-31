import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import { reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';
import type { MinedRule } from '../review-types.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { affixBoundaryRule } from '../affix-boundaries/affix-boundaries.mts';
import { preconditionMessageRule } from '../precondition-messages/precondition-messages.mts';
import { unpagedListingRule } from '../object-listings/object-listings.mts';
import { queryTextRule } from '../query-text/query-text.mts';
import { caseLookupRule } from '../case-lookups/case-lookups.mts';
import { affixReplaceRule } from '../affix-replace/affix-replace.mts';

const MINED_RULES: ReadonlyMap<string, MinedRule> = new Map(
  [
    affixBoundaryRule,
    affixReplaceRule,
    caseLookupRule,
    preconditionMessageRule,
    queryTextRule,
    unpagedListingRule,
  ].map((rule) => [rule.id, rule]),
);

export function readMinedFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [...MINED_RULES.keys()]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows.flatMap(({ rule, file, kotlin, line, data }) => {
    const mined = MINED_RULES.get(rule);
    return mined === undefined
      ? []
      : [
          finding({
            rule,
            file,
            line,
            symbol: textOf(data['name']),
            key: `${file}:${textOf(data['key'])}`,
            message: mined.message(data, kotlin),
          }),
        ];
  });
}
