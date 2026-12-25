import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { constantValue, declarationAt } from '../../../analysis/imported/source-modules.mts';
import type { Context } from '../../../security/security-values.mts';
import { skipped } from '../../io-origin.mts';

const { DefinitionType } = TSESLint.Scope;

function isWrittenList(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return (
      node.elements.length > 0 &&
      node.elements.every(
        (element) => element !== null && element.type !== AST_NODE_TYPES.SpreadElement,
      )
    );
  }
  return (
    node.type === AST_NODE_TYPES.ObjectExpression &&
    node.properties.length > 0 &&
    node.properties.every(({ type }) => type === AST_NODE_TYPES.Property)
  );
}

export function isImportedList(context: Context, target: TSESTree.Node): boolean {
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
  return value !== undefined && isWrittenList(skipped(value));
}
