import { textOf } from '../../../../../shared/values/readers.mts';
import { MUTATING_METHOD_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { ruleReader } from '../engine-rows/rule-reader.mts';
import { type Kind, javaFormsOf, kindOf, kotlinFormsOf } from './unchanged-forms.mts';

type Mutation = {
  readonly name: string;
  readonly type: string;
  readonly kind: Kind;
  readonly method: string;
};

function mutationMessage({ name, type, kind, method }: Mutation, kotlin: boolean): string {
  const forms = kotlin ? kotlinFormsOf(kind) : javaFormsOf(kind);
  return (
    `Domain code does not change a value it was given, and \`${name}.${method}(...)\` changes the ` +
    `\`${type}\` parameter \`${name}\`; leave it as it is and build a new one instead: ${forms}. ` +
    'A collection created and filled in the same function is allowed.'
  );
}

export const readMutatingMethodFindings = ruleReader(
  MUTATING_METHOD_RULE,
  ({ file, kotlin, data }) => {
    const mutation = {
      name: textOf(data['name']),
      type: textOf(data['type']),
      kind: kindOf(textOf(data['kind'])),
      method: textOf(data['method']),
    };
    return {
      symbol: mutation.name,
      key: `${file}:${mutation.name}.${mutation.method}`,
      message: mutationMessage(mutation, kotlin),
    };
  },
);

export const MUTATING_METHOD_ALLOWED = mutationMessage(
  { name: 'items', type: 'List', kind: 'list', method: 'add' },
  false,
);
