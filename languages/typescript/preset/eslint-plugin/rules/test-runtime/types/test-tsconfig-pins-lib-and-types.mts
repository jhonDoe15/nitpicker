import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant } from '../../analysis/test-code-analysis.mts';
import { collectObjectKeys } from '../object-keys.mts';
import { keyName } from '../../../fixes/support/objects.mts';
import { isNamedMember } from '../../typed/syntax-views.mts';
import { fixable } from '../../../fixes/support/descriptors.mts';
import { pinsFix } from '../../../fixes/tests/tsconfig-pins-fix.mts';

function isVirtualFileEntry(node: TSESTree.CallExpression): boolean {
  const { parent } = node;
  return (
    parent.type === AST_NODE_TYPES.Property &&
    parent.value === node &&
    parent.key.type === AST_NODE_TYPES.Literal &&
    typeof parent.key.value === 'string' &&
    parent.key.value.startsWith('/')
  );
}

type Context = Readonly<TSESLint.RuleContext<'unpinnedTsconfig', []>>;

function compilerOptionsOf(
  context: Context,
  node: TSESTree.CallExpression,
): TSESTree.Property | undefined {
  const config = resolveConstant(context, node.arguments[0]);
  if (config?.type !== AST_NODE_TYPES.ObjectExpression) {
    return undefined;
  }
  return config.properties.find(
    (property): property is TSESTree.Property =>
      property.type === AST_NODE_TYPES.Property && keyName(property) === 'compilerOptions',
  );
}

function unpinnedOptions(
  context: Context,
  node: TSESTree.CallExpression,
): TSESTree.Property | undefined {
  if (!isNamedMember(node.callee, 'JSON', 'stringify') || isVirtualFileEntry(node)) {
    return undefined;
  }
  const compilerOptions = compilerOptionsOf(context, node);
  if (compilerOptions === undefined) {
    return undefined;
  }
  const { keys, complete } = collectObjectKeys(context, compilerOptions.value, keyName);
  const pinned = keys.has('noLib') || (keys.has('types') && keys.has('lib'));
  return complete && !pinned ? compilerOptions : undefined;
}

export const rule: TSESLint.RuleModule<'unpinnedTsconfig'> = {
  meta: {
    type: 'problem',
    fixable: 'code',
    schema: [],
    messages: {
      unpinnedTsconfig:
        "A tsconfig a test writes must set compilerOptions.types and compilerOptions.lib (or noLib), for example types: [] and lib: ['ES2022'], so tsc does not load every @types package and the full default lib.",
    },
  },
  create(context) {
    return {
      CallExpression(node) {
        const compilerOptions = unpinnedOptions(context, node);
        if (compilerOptions !== undefined) {
          context.report(
            fixable(
              { node: compilerOptions, messageId: 'unpinnedTsconfig' },
              pinsFix(context.sourceCode, compilerOptions),
            ),
          );
        }
      },
    };
  },
};
