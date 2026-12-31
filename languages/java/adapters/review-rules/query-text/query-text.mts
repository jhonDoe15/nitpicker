import { queryProblemMessage } from '../../../../../shared/rules/query-text/query-text.mts';
import { numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { QUERY_TEXT_RULE } from '../../../catalog/rules/review-rule-names.mts';
import type { MinedRule } from '../review-types.mts';

export const QUERY_TEXT_EXCEPTION_RULE = `pmd/${QUERY_TEXT_RULE}`;

export const queryTextRule: MinedRule = {
  id: QUERY_TEXT_RULE,
  message: (data) =>
    queryProblemMessage({
      kind: textOf(data['name']),
      snippet: textOf(data['key']),
      columns: numberOr(data['columns'], 0),
      values: numberOr(data['values'], 0),
    }),
};

export const QUERY_TEXT_ALLOWED = queryProblemMessage({
  kind: 'operand',
  snippet: 'AND group_id LIKE',
});
