import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import ts from 'typescript';
import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { typedCases } from '../../test-support/typed-cases.mts';
import { hasCollectionType, hasListType, hasOnlyTypeFlags, hasProperty } from './checked-types.mts';
import { rootIdentifierOf } from './member-roots.mts';

const rule: TSESLint.RuleModule<'answer'> = {
  meta: { type: 'problem', schema: [], messages: { answer: '{{answer}}' } },
  create(context) {
    return {
      'CallExpression[callee.name="probe"] > :first-child'(node: TSESTree.Node) {
        const answer = [
          `collection=${hasCollectionType(context, node)}`,
          `list=${hasListType(context, node)}`,
          `textual=${String(hasOnlyTypeFlags(context, node, ts.TypeFlags.StringLike))}`,
          `length=${String(hasProperty(context, node, 'length'))}`,
          `root=${rootIdentifierOf(node)?.name ?? 'none'}`,
        ].join(' ');
        context.report({ node, messageId: 'answer', data: { answer } });
      },
    };
  },
};

const { tester, cleanup, typed } = typedCases('nitpicker-checked-types-');
afterAll(cleanup);

const PROBE = 'export {}; declare function probe(value: unknown): void;';

function reported(answer: string) {
  return [{ messageId: 'answer' as const, data: { answer } }];
}

function answers(declaration: string, expression: string, answer: string) {
  return typed(`${PROBE} ${declaration} probe(${expression});`, reported(answer));
}

tester.runWithoutEngine('type answers', rule, {
  valid: [],
  invalid: [
    answers(
      'declare const xs: string;',
      'xs',
      'collection=no list=no textual=true length=true root=xs',
    ),
    answers(
      'declare const xs: { a: 1 };',
      'xs',
      'collection=no list=no textual=false length=false root=xs',
    ),
    answers(
      'declare const xs: WeakSet<object>;',
      'xs',
      'collection=yes list=no textual=false length=false root=xs',
    ),
    answers(
      'declare const xs: Set<string>;',
      'xs',
      'collection=yes list=yes textual=false length=false root=xs',
    ),
    answers(
      'declare function make(): { a: string[] };',
      'make().a',
      'collection=yes list=yes textual=false length=true root=none',
    ),
  ],
});

typescriptRuleTester().runWithoutEngine('type answers without types', rule, {
  valid: [],
  invalid: [
    {
      code: `${PROBE} probe(a.b.c);`,
      errors: reported('collection=unknown list=unknown textual=false length=false root=a'),
    },
    {
      code: `${PROBE} probe(this.b);`,
      errors: reported('collection=unknown list=unknown textual=false length=false root=none'),
    },
  ],
});
