import { textOf } from '../../../../../shared/values/readers.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { type ReviewRow, reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';
import { VALUE_CHECKS } from './value-check-texts.mts';

const CHECKS = new Map(VALUE_CHECKS.map((check) => [check.rule, check]));

export function valueCheckMessage({ rule, data, kotlin }: ReviewRow): string | undefined {
  const found = {
    name: textOf(data['name']),
    text: textOf(data['text']),
    owner: textOf(data['owner']),
    rejects: data['rejects'] === true,
  };
  return CHECKS.get(rule)?.message(found, kotlin);
}

export function readValueCheckFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [...CHECKS.keys()]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows
    .filter(({ rule }) => CHECKS.has(rule))
    .map((row) => {
      const { rule, file, line, data } = row;
      const name = textOf(data['name']);
      return finding({
        rule,
        file,
        line,
        symbol: name,
        key: `${file}:${textOf(data['method'])}:${name}`,
        message: valueCheckMessage(row),
      });
    });
}
