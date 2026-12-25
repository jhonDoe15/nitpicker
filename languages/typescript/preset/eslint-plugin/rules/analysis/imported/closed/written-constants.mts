import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type FileContext } from '../../../typed/node-views.mts';
import { isConstAssertion } from '../member-steps.mts';
import { annotationOf, constantValue, declarationAt, type Place } from '../source-modules.mts';

type Written = {
  readonly value?: TSESTree.Expression;
  readonly isConst: boolean;
  readonly stated?: TSESTree.TypeNode | undefined;
};
export type WrittenConstant = Written & { readonly module: FileContext };

const LISTS = new Set<string | undefined>(['Array', 'ReadonlyArray']);

function writtenAs(value: TSESTree.Expression): Written {
  if (value.type !== AST_NODE_TYPES.TSAsExpression) {
    return { value, isConst: false };
  }
  return isConstAssertion(value)
    ? { value: value.expression, isConst: true }
    : { stated: value.typeAnnotation, isConst: false };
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
    return { module: found.module, stated, isConst: false };
  }
  return { module: found.module, ...writtenValue(value) };
}

function isLiteral(value: TSESTree.Node): boolean {
  return value.type === AST_NODE_TYPES.UnaryExpression
    ? value.argument.type === AST_NODE_TYPES.Literal
    : value.type === AST_NODE_TYPES.Literal;
}

function isLiteralField(property: TSESTree.ObjectLiteralElement): boolean {
  return property.type === AST_NODE_TYPES.Property && isLiteral(property.value);
}

export function listsLiterals(constant: WrittenConstant | undefined): boolean {
  const value = constant?.isConst === true ? constant.value : undefined;
  return value?.type === AST_NODE_TYPES.ObjectExpression
    ? value.properties.every(isLiteralField)
    : value?.type === AST_NODE_TYPES.ArrayExpression &&
        value.elements.every((element) => element !== null && isLiteral(element));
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
