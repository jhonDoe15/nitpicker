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
  'class-overloaded-function',
  'class-own-interface',
  'class-stated-constant',
  'closed-field-of-a-union',
  'closed-keys-of-a-stated-record',
  'closed-keys-of-a-stated-type',
  'closed-template',
  'closed-type-of-a-constant',
  'closed-values-of-a-checked-list',
  'closed-values-of-a-stated-list',
  'closed-values-of-an-object',
  'closed-imported-values-of-an-object',
  'closed-values-of-numbers',
  'startup-methods',
];

const REPORTED = {
  'open-callbacks': ['this.known', 'size'],
  'open-class-or-text': ['this.known', 'size'],
  'open-index-signature': ['this.known', 'size'],
  'open-lists-as-keys': ['this.known', 'size'],
  'open-array-of-words': ['this.known', 'length'],
  'open-unread-import': ['this.known', 'size'],
  'open-field': ['this.known', 'size'],
  'open-keys-of-a-library-constant': ['this.known', 'size'],
  'open-keys-of-a-stated-record': ['this.known', 'size'],
  'open-keys-of-an-asserted-record': ['this.known', 'size'],
  'open-elements-of-a-type': ['this.known', 'size'],
  'open-field-of-any-name': ['this.known', 'size'],
  'open-missing-field': ['this.known', 'size'],
  'open-own-class-name': ['this.known', 'size'],
  'open-own-type-name': ['this.known', 'size'],
  'open-template': ['this.known', 'size'],
  'open-type-of-a-text': ['this.known', 'size'],
  'open-type-of-a-variable': ['this.known', 'size'],
  'open-values-of-a-checked-list': ['this.known', 'size'],
  'open-values-of-a-plain-list': ['this.known', 'size'],
  'open-values-of-a-stated-list': ['this.known', 'size'],
  'open-values-of-a-made-object': ['this.known', 'size'],
  'open-values-of-a-plain-object': ['this.known', 'size'],
  'open-values-of-a-spread-object': ['this.known', 'size'],
  'open-class-beside-an-interface': ['this.known', 'size'],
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
