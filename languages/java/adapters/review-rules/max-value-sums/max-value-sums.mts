import { textOf } from '../../../../../shared/values/readers.mts';
import { MAX_VALUE_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

type NumberKind = 'int' | 'long';

const LIMITS: Readonly<Record<NumberKind, string>> = {
  int: 'Integer.MAX_VALUE',
  long: 'Long.MAX_VALUE',
};

function maxValueMessage({
  expression,
  name,
  kind,
  kotlin,
}: {
  expression: string;
  name: string;
  kind: NumberKind;
  kotlin: boolean;
}): string {
  const widen = kotlin ? '`start.toLong() + width`' : '`(long) start + width`';
  return (
    `\`${name}\` can hold ${LIMITS[kind]} (a "no limit" value), so \`${expression}\` overflows to a negative number ` +
    `that is then used as an index, length, bound or comparison. Compare without adding (\`width >= length - start\`), ` +
    `widen first (${widen}), use \`Math.addExact\`, or check the sentinel before the arithmetic ` +
    `(\`if (${name} == ${LIMITS[kind]}) ...\`).`
  );
}

export function readMaxValueFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [MAX_VALUE_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows
    .filter(({ rule }) => rule === MAX_VALUE_RULE)
    .map(({ rule, file, kotlin, line, data }) => {
      const name = textOf(data['name']);
      const expression = textOf(data['text']);
      const kind = data['kind'] === 'long' ? 'long' : 'int';
      return finding({
        rule,
        file,
        line,
        symbol: name,
        key: `${file}:${expression}`,
        message: maxValueMessage({ expression, name, kind, kotlin }),
      });
    });
}

export const MAX_VALUE_ALLOWED = maxValueMessage({
  expression: '<start> + <width>',
  name: '<width>',
  kind: 'int',
  kotlin: false,
});
