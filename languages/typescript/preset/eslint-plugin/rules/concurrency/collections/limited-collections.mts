import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../analysis/constant-resolution.mts';
import { hasFixedFields } from '../../analysis/imported/closed/closed-types.mts';
import type { Step } from '../../analysis/steps/every-step.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import { isIdentifierNamed } from '../../typed/node-views.mts';
import { skipped } from '../io-origin.mts';
import { isConfigValue } from './config-values.mts';
import { isFixedCollection } from './fixed-collections.mts';
import { isPageOfRows } from './page-sizes.mts';
import { isCheckedSize } from './outside/checked-sizes.mts';
import { isImportedConstant } from './outside/imported-constants.mts';
import { isTuple } from './outside/tuple-types.mts';
import { isPartOfList } from './part-variables.mts';

const { DefinitionType } = TSESLint.Scope;
const OBJECT_VIEWS = new Set<string | undefined>(['keys', 'values', 'entries']);

function isEmptyValue(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.ArrayExpression && node.elements.length === 0) ||
    (node.type === AST_NODE_TYPES.ObjectExpression && node.properties.length === 0)
  );
}

function withDefault(target: TSESTree.Node): Step<TSESTree.Node> {
  return (
    target.type === AST_NODE_TYPES.LogicalExpression &&
    target.operator !== '&&' &&
    [target.left, target.right].filter((operand) => !isEmptyValue(skipped(operand)))
  );
}

function viewedObject(target: TSESTree.Node): TSESTree.Node | undefined {
  if (
    target.type !== AST_NODE_TYPES.CallExpression ||
    target.callee.type !== AST_NODE_TYPES.MemberExpression ||
    !isIdentifierNamed(target.callee.object, 'Object') ||
    !OBJECT_VIEWS.has(memberName(target.callee))
  ) {
    return undefined;
  }
  return skipped(target.arguments[0]);
}

function parameterType(
  context: Context,
  identifier: TSESTree.Identifier,
): TSESTree.TypeNode | undefined {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  return definition?.type === DefinitionType.Parameter &&
    definition.name.type === AST_NODE_TYPES.Identifier
    ? definition.name.typeAnnotation?.typeAnnotation
    : undefined;
}

function isClosedParameter(context: Context, node: TSESTree.Node | undefined): boolean {
  const type = node?.type === AST_NODE_TYPES.Identifier ? parameterType(context, node) : undefined;
  return type !== undefined && hasFixedFields(context, type);
}

export function isLimitedCollection(
  context: Context,
  collection: TSESTree.Node,
  at: TSESTree.Node,
): boolean {
  return (
    isCheckedSize(context, collection, at) ||
    isFixedCollection(
      context,
      collection,
      (target) =>
        isPartOfList(context, target, at) ||
        isPageOfRows(context, target) ||
        isConfigValue(context, target) ||
        isClosedParameter(context, viewedObject(target)) ||
        isTuple(context, target) ||
        isImportedConstant(context, target) ||
        withDefault(target),
    )
  );
}
