import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { constantValue, declarationAt } from '../../../analysis/imported/source-modules.mts';
import type { Context } from '../../../security/security-values.mts';
import { isFixedCollection } from '../fixed-collections.mts';

const { DefinitionType } = TSESLint.Scope;

export function isImportedConstant(context: Context, target: TSESTree.Node): boolean {
  const found =
    target.type === AST_NODE_TYPES.Identifier || target.type === AST_NODE_TYPES.MemberExpression
      ? declarationAt(context, target)
      : undefined;
  if (found === undefined || found.module.filename === context.filename) {
    return false;
  }
  if (found.definition.type === DefinitionType.TSEnumName) {
    return true;
  }
  const value = constantValue(found);
  return value !== undefined && isFixedCollection(found.module, value);
}
