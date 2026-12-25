import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { startsRepeatedly } from '../../child-heaps/repeated-starts.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';
import { someNode } from '../../collections/costly-forms/repeated-runs.mts';
import { declaredInside, invariantIn, readsMemo } from '../support/loop-invariance.mts';
import { isPackageLookup, lookupInputs } from './package-lookups.mts';

type MessageId = 'repeatedLookup';

function enclosingFunction(node: TSESTree.Node): FunctionNode | undefined {
  return ancestorsOf(node).find(isFunction);
}

function remembers(sourceCode: SourceCode, fn: FunctionNode): boolean {
  return (
    readsMemo(fn.body, () => true) ||
    someNode(fn.body, (node) => {
      if (node.type !== AST_NODE_TYPES.AssignmentExpression) {
        return false;
      }
      const variable =
        node.left.type === AST_NODE_TYPES.Identifier
          ? variableNamed(sourceCode, node.left)
          : undefined;
      return variable !== undefined && !declaredInside(variable, fn);
    })
  );
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'Disallow looking up an installed package or module file again for every item with inputs that do not change',
    },
    schema: [],
    messages: {
      repeatedLookup:
        '`{{lookup}}` runs again for every item, with the same inputs. Look it up once (per process or per folder) and keep the result.',
    },
  },
  create(context) {
    const { sourceCode } = context;
    return {
      CallExpression(node) {
        if (!isPackageLookup(node)) {
          return;
        }
        const fn = enclosingFunction(node);
        const boundary = fn ?? node;
        if (
          !lookupInputs(node).every((argument) => invariantIn(sourceCode, argument, boundary)) ||
          !startsRepeatedly(context, node) ||
          (fn !== undefined && remembers(sourceCode, fn))
        ) {
          return;
        }
        context.report({
          node,
          messageId: 'repeatedLookup',
          data: { lookup: sourceCode.getText(node.callee) },
        });
      },
    };
  },
};
