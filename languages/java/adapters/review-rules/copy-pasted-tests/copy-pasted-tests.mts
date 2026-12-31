import { numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { COPY_PASTED_TEST_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

const FORMS = {
  java: 'one parameterized test: `@ParameterizedTest` with `@CsvSource` or `@MethodSource` (TestNG: `@Test(dataProvider = ...)` with a `@DataProvider`), with a row per case',
  kotlin:
    'one parameterized test (`@ParameterizedTest` with `@CsvSource` or `@MethodSource`) or, in Kotest, one `withData` call, with a row per case',
};

export function copyPastedTestMessage({
  count,
  kotlin,
}: {
  count: number;
  kotlin: boolean;
}): string {
  return `This test repeats the body of ${String(count)} others and differs only in its literals. Put the cases in ${kotlin ? FORMS.kotlin : FORMS.java}. A test whose copies differ in a call is not a copy. An exception fits only a group that must stay separate tests, such as copies that need their own annotations.`;
}

export function readCopyPastedTestFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [COPY_PASTED_TEST_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows
    .filter(({ rule }) => rule === COPY_PASTED_TEST_RULE)
    .map(({ rule, file, kotlin, line, data }) => {
      const name = textOf(data['name']);
      return finding({
        rule,
        file,
        line,
        symbol: name,
        key: name,
        message: copyPastedTestMessage({ count: numberOr(data['count'], 0), kotlin }),
      });
    });
}
