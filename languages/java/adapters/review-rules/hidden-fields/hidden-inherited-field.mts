import { textOf } from '../../../../../shared/values/readers.mts';
import { HIDDEN_INHERITED_FIELD_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

function hideMessage(kind: string, name: string, owner: string): string {
  return (
    `The ${kind} \`${name}\` has the name of the field \`${name}\` that this class inherits from ` +
    `\`${owner}\` and also uses, so the short name \`${name}\` means two things in one class. ` +
    `Rename the ${kind} after its own role. An exception fits only when the name is fixed from ` +
    'outside, such as a name a framework or a generated API requires.'
  );
}

export function readHiddenFieldFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [HIDDEN_INHERITED_FIELD_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows
    .filter(({ rule }) => rule === HIDDEN_INHERITED_FIELD_RULE)
    .map(({ rule, file, line, data }) => {
      const name = textOf(data['name']);
      return finding({
        rule,
        file,
        line,
        symbol: name,
        key: `${file}:${textOf(data['type'])}:${textOf(data['scope'])}:${name}`,
        message: hideMessage(textOf(data['kind']), name, textOf(data['owner'])),
      });
    });
}

export const HIDDEN_INHERITED_FIELD_ALLOWED = hideMessage('variable', '<name>', '<Superclass>');
