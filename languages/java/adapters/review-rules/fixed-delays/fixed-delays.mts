import { textOf } from '../../../../../shared/values/readers.mts';
import { FIXED_DELAY_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

function fixedDelayMessage(parts: {
  timer: string;
  name: string;
  millis: string;
  owner: string;
  kotlin: boolean;
}): string {
  const { timer, name, millis, owner, kotlin } = parts;
  const form = kotlin
    ? `a parameter with the constant as its default, for example "delayMs: Long = ${name}"`
    : `a constructor or method parameter (or a field the constructor sets) that defaults to ${name}`;
  return (
    `${timer} waits ${name} (${millis} ms), a constant that public "${owner}" cannot override, ` +
    `so a test must wait it out or fake the clock. Accept the delay as ${form}. ` +
    'An exception fits only when the delay is deliberately fixed.'
  );
}

export function readFixedDelayFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [FIXED_DELAY_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows
    .filter(({ rule }) => rule === FIXED_DELAY_RULE)
    .map(({ rule, file, kotlin, line, data }) => {
      const name = textOf(data['name']);
      const owner = textOf(data['method']);
      return finding({
        rule,
        file,
        line,
        symbol: name,
        key: `${file}:${owner}:${name}`,
        message: fixedDelayMessage({
          timer: textOf(data['timer']),
          name,
          millis: String(data['millis']),
          owner,
          kotlin,
        }),
      });
    });
}

export const FIXED_DELAY_ALLOWED = fixedDelayMessage({
  timer: '<timer>',
  name: '<NAME>',
  millis: '<ms>',
  owner: '<function>',
  kotlin: false,
});
