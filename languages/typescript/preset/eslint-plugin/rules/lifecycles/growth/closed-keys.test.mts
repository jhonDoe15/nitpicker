import { readFileSync } from 'node:fs';
import path from 'node:path';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-add-only-collection.mts';

const CASES = path.resolve(
  import.meta.dirname,
  '../../../../../../../engine/tests/fixtures/typescript-runtime-rules/no-add-only-collection',
);

function written(name: string) {
  const filename = path.join(CASES, `${name}.ts`);
  return { name, filename, code: readFileSync(filename, 'utf8') };
}

const SILENT = [
  'closed-imported-union',
  'closed-imported-enum',
  'closed-alias-of-alias',
  'closed-annotated-field',
  'closed-in-the-constructor',
  'closed-in-a-closure',
  'closed-record',
  'closed-boolean',
  'closed-enum-members',
  'closed-keys-of-a-constant',
  'closed-values-of-a-list',
  'closed-union-of-enum-and-word',
  'class-type-query',
  'class-named-type',
  'class-behind-an-alias',
  'class-or-word',
  'startup-methods',
];

const REPORTED = {
  'open-callbacks': ['this.known', 'size'],
  'open-class-or-text': ['this.known', 'size'],
  'open-index-signature': ['this.known', 'size'],
  'open-lists-as-keys': ['this.known', 'size'],
  'open-array-of-words': ['this.known', 'length'],
  'open-unread-import': ['this.known', 'size'],
  'open-settings-method': ['this.known', 'size'],
} as const;

typescriptRuleTester().run('no-add-only-collection and the keys a type allows', rule, {
  valid: SILENT.map(written),
  invalid: Object.entries(REPORTED).map(([name, [collection, bound]]) => ({
    ...written(name),
    errors: [
      {
        messageId: 'grows' as const,
        data: {
          name: collection,
          adder: name === 'open-settings-method' ? 'settleSession()' : 'open()',
          bound,
        },
      },
    ],
  })),
});
