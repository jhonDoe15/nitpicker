import { listOf, textOf } from '../../../../../shared/values/readers.mts';
import { DELEGATE_SKIPS_DEFAULT_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

function skipMessage(contract: string, delegate: string, missing: string): string {
  return (
    `This wrapper forwards \`${contract}\` methods to \`${delegate}\` but not the default ` +
    `${missing}, so those calls run the default and never reach the delegate; forward ` +
    `them, or override one calling \`${contract}.super.<method>()\` to keep the default.`
  );
}

function namesOf(missing: readonly unknown[]): string {
  const names = missing.map((name) => `\`${textOf(name)}()\``).join(', ');
  return `method${missing.length === 1 ? '' : 's'} ${names}`;
}

export function readDelegateDefaultFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [DELEGATE_SKIPS_DEFAULT_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows
    .filter(({ rule }) => rule === DELEGATE_SKIPS_DEFAULT_RULE)
    .map(({ rule, file, line, data }) => {
      const name = textOf(data['name']);
      return finding({
        rule,
        file,
        line,
        symbol: name,
        key: `${file}:${name}`,
        message: skipMessage(
          textOf(data['contract']),
          textOf(data['delegate']),
          namesOf(listOf(data['missing'])),
        ),
      });
    });
}

export const DELEGATE_SKIPS_DEFAULT_ALLOWED = skipMessage('<Interface>', '<delegate>', 'methods');
