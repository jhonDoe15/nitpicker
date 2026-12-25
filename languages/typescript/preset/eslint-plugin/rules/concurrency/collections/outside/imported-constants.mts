import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  constantValue,
  declarationAt,
  type Declaration,
} from '../../../analysis/imported/source-modules.mts';
import { constantNumber } from '../../../analysis/constant-resolution.mts';
import type { Context } from '../../../security/security-values.mts';
import { nodeChildren } from '../../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../../shared/traversal.mts';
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

function declaredElsewhere(context: Context, target: TSESTree.Node): Declaration | undefined {
  const found =
    target.type === AST_NODE_TYPES.Identifier || target.type === AST_NODE_TYPES.MemberExpression
      ? declarationAt(context, target)
      : undefined;
  return found?.module.filename === context.filename ? undefined : found;
}

function isNamed({ type }: TSESTree.Node): boolean {
  return type === AST_NODE_TYPES.Identifier;
}

export function importedNumber(context: Context, target: TSESTree.Node): number | undefined {
  const found = declaredElsewhere(context, target);
  const written = found && constantValue(found);
  const value = written && skipped(written);
  return found === undefined ||
    value === undefined ||
    [...depthFirst(value, nodeChildren)].some(isNamed)
    ? undefined
    : constantNumber(found.module, value);
}

export function isImportedList(context: Context, target: TSESTree.Node): boolean {
  const found = declaredElsewhere(context, target);
  if (found === undefined) {
    return false;
  }
  if (found.definition.type === DefinitionType.TSEnumName) {
    return true;
  }
  const value = constantValue(found);
  return value !== undefined && isWrittenList(skipped(value));
}
