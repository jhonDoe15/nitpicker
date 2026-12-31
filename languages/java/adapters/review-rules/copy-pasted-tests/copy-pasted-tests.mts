import { numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { COPY_PASTED_TEST_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { ruleReader } from '../engine-rows/rule-reader.mts';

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

export const readCopyPastedTestFindings = ruleReader(COPY_PASTED_TEST_RULE, ({ kotlin, data }) => {
  const name = textOf(data['name']);
  return {
    symbol: name,
    key: name,
    message: copyPastedTestMessage({ count: numberOr(data['count'], 0), kotlin }),
  };
});
