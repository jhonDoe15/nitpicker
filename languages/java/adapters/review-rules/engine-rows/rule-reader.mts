import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import type { MainSourceOptions } from '../java-sources.mts';
import { type ReviewRow, reviewRows } from './review-rows.mts';

type Described = { readonly symbol: string; readonly key: string; readonly message: string };
type RuleReader = (
  projectRoot: string,
  options: MainSourceOptions,
  rows?: readonly ReviewRow[],
) => ReviewFinding[];

export function ruleReader(wanted: string, describe: (row: ReviewRow) => Described): RuleReader {
  return (projectRoot, options, rows = reviewRows(projectRoot, options, [wanted])) => {
    const finding = findingFactory();
    return rows
      .filter(({ rule }) => rule === wanted)
      .map((row) => {
        const { rule, file, line } = row;
        return finding({ rule, file, line, ...describe(row) });
      });
  };
}
