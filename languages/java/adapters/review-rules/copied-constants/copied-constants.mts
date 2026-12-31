import {
  type ConstantLiteral,
  copiedConstantMessage,
  valueKey,
} from '../../../../../shared/rules/copied-constants/copied-constants.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { COPIED_CONSTANT_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type {
  FindingFactory,
  ReviewFinding,
} from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { type ReviewRow, reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

export const COPIED_CONSTANT_PIN = 'assertEquals({value}, {name})';

function literalOf(data: ReviewRow['data']): ConstantLiteral {
  return typeof data['text'] === 'string'
    ? { kind: 'string', value: data['text'] }
    : { kind: 'number', value: numberOr(data['number'], 0) };
}

function copyFinding(finding: FindingFactory, { rule, file, line, data }: ReviewRow) {
  const literal = literalOf(data);
  const copied = listOf(data['copied'])
    .map((constant) => ({
      name: textOf(fieldOf(constant, 'name')),
      file: textOf(fieldOf(constant, 'file')),
    }))
    .toSorted((left, right) => left.name.localeCompare(right.name));
  const names = [...new Set(copied.map(({ name }) => name))];
  const [symbol = ''] = names;
  return finding({
    rule,
    file,
    line,
    symbol,
    key: `${symbol}:${valueKey(literal)}`,
    message: copiedConstantMessage({
      names,
      owner: [...new Set(copied.map((constant) => constant.file))].join(' and '),
      literal,
      pin: COPIED_CONSTANT_PIN,
    }),
  });
}

export function readCopiedConstantFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [COPIED_CONSTANT_RULE]),
): ReviewFinding[] {
  const copies = rows.filter(({ rule }) => rule === COPIED_CONSTANT_RULE);
  return [...Map.groupBy(copies, ({ file }) => file).values()].flatMap((inFile) => {
    const finding = findingFactory();
    return inFile.map((row) => copyFinding(finding, row));
  });
}
