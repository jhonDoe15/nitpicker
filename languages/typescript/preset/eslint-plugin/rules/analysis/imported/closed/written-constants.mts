import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type FileContext } from '../../../typed/node-views.mts';
import { annotationOf, constantValue, declarationAt, type Place } from '../source-modules.mts';

type Written = {
  readonly value?: TSESTree.Expression;
  readonly isConst?: boolean;
  readonly stated?: TSESTree.TypeNode | undefined;
};
export type WrittenConstant = Written & { readonly module: FileContext };

const LISTS = new Set<string | undefined>(['Array', 'ReadonlyArray']);

function isConstAssertion({ typeAnnotation }: TSESTree.TSAsExpression): boolean {
  return (
    typeAnnotation.type === AST_NODE_TYPES.TSTypeReference &&
    nameOf(typeAnnotation.typeName) === 'const'
  );
}

function writtenAs(value: TSESTree.Expression): Written {
  if (value.type !== AST_NODE_TYPES.TSAsExpression) {
    return { value };
  }
  return isConstAssertion(value)
    ? { value: value.expression, isConst: true }
    : { stated: value.typeAnnotation };
}

function writtenValue(value: TSESTree.Expression): Written {
  return value.type === AST_NODE_TYPES.TSSatisfiesExpression
    ? { stated: value.typeAnnotation, ...writtenAs(value.expression) }
    : writtenAs(value);
}

export function writtenConstant(
  { module }: Place,
  type: TSESTree.TypeNode,
): WrittenConstant | undefined {
  const found =
    type.type === AST_NODE_TYPES.TSTypeQuery ? declarationAt(module, type.exprName) : undefined;
  if (found === undefined) {
    return undefined;
  }
  const stated = annotationOf(found.definition.name);
  const value = constantValue(found);
  if (stated !== undefined || value === undefined) {
    return { module: found.module, stated };
  }
  return { module: found.module, ...writtenValue(value) };
}

function listElement(list: TSESTree.TypeNode | undefined): TSESTree.TypeNode | undefined {
  if (list?.type === AST_NODE_TYPES.TSArrayType) {
    return list.elementType;
  }
  return list?.type === AST_NODE_TYPES.TSTypeReference && LISTS.has(nameOf(list.typeName))
    ? list.typeArguments?.params[0]
    : undefined;
}

export function elementType(type: TSESTree.TypeNode | undefined): TSESTree.TypeNode | undefined {
  return listElement(type?.type === AST_NODE_TYPES.TSTypeOperator ? type.typeAnnotation : type);
}
