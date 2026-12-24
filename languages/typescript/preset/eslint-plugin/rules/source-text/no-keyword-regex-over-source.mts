import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { textOf } from '../../../../../../shared/values/readers.mts';
import { nameOf } from '../typed/node-views.mts';
import { enclosingFunction } from '../typed/syntax-views.mts';
import {
  hasKeyword,
  holdsSourceText,
  regexPattern,
  skipsCommentsIn,
} from './source-text-views.mts';

const TEXT_METHODS = new Set(['match', 'matchAll', 'replace', 'replaceAll', 'split', 'search']);
const REGEX_METHODS = new Set(['test', 'exec']);

type Pair = [text: TSESTree.Node, regex: TSESTree.Node];

function textAndRegex(
  method: string,
  object: TSESTree.Node,
  first: TSESTree.Node,
): Pair | undefined {
  if (TEXT_METHODS.has(method)) {
    return [object, first];
  }
  return REGEX_METHODS.has(method) ? [first, object] : undefined;
}

function regexUse({ callee, arguments: [first] }: TSESTree.CallExpression): Pair | undefined {
  return callee.type === AST_NODE_TYPES.MemberExpression && !callee.computed && first !== undefined
    ? textAndRegex(textOf(nameOf(callee.property)), callee.object, first)
    : undefined;
}

export const rule: TSESLint.RuleModule<'keywordRegex'> = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Disallow matching a language keyword with a regex over raw source text',
    },
    schema: [],
    messages: {
      keywordRegex:
        'This matches a keyword of a programming language with a regular expression over raw source text, so comments, strings and text blocks match as well ("in this case" matches case). Use a parser or a tokenizer, or strip comments and strings first (and add a call such as stripComments to this function).',
    },
  },
  create(context) {
    return {
      CallExpression(node) {
        const use = regexUse(node);
        if (use === undefined) {
          return;
        }
        const [text, regex] = use;
        const pattern = regexPattern(context, regex);
        if (
          pattern !== undefined &&
          hasKeyword(pattern) &&
          holdsSourceText(context, text) &&
          !skipsCommentsIn(enclosingFunction(node) ?? context.sourceCode.ast)
        ) {
          context.report({ node, messageId: 'keywordRegex' });
        }
      },
    };
  },
};
