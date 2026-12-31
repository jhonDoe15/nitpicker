import { textOf } from '../../../../../shared/values/readers.mts';
import { HIDDEN_INHERITED_FIELD_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { ruleReader } from '../engine-rows/rule-reader.mts';

function hideMessage(kind: string, name: string, owner: string): string {
  return (
    `The ${kind} \`${name}\` has the name of the field \`${name}\` that this class inherits from ` +
    `\`${owner}\` and also uses, so the short name \`${name}\` means two things in one class. ` +
    `Rename the ${kind} after its own role. An exception fits only when the name is fixed from ` +
    'outside, such as a name a framework or a generated API requires.'
  );
}

export const readHiddenFieldFindings = ruleReader(HIDDEN_INHERITED_FIELD_RULE, ({ file, data }) => {
  const name = textOf(data['name']);
  return {
    symbol: name,
    key: `${file}:${textOf(data['type'])}:${textOf(data['scope'])}:${name}`,
    message: hideMessage(textOf(data['kind']), name, textOf(data['owner'])),
  };
});

export const HIDDEN_INHERITED_FIELD_ALLOWED = hideMessage('variable', '<name>', '<Superclass>');
