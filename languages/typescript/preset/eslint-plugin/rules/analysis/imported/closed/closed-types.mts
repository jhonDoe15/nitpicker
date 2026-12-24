import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { everyStep, type Step } from '../../steps/every-step.mts';
import { nameOf, type FileContext } from '../../../typed/node-views.mts';
import { constantValue, declarationAt, type Declaration, type Place } from '../source-modules.mts';

const FIELDS = 'fields';
const VALUES = 'values';

type Goal = Place & { readonly wanted: typeof FIELDS | typeof VALUES };

const { DefinitionType } = TSESLint.Scope;
const MAX_STEPS = 12;
const SAME_FIELDS = new Set<string | undefined>([
  'Readonly',
  'Partial',
  'Required',
  'Pick',
  'Omit',
]);
const SAME_VALUES = new Set<string | undefined>(['Exclude', 'Extract', 'NonNullable']);
const EMPTY_TYPES = new Set<string>(['TSUndefinedKeyword', 'TSNullKeyword', 'TSNeverKeyword']);
const CLOSED_VALUES = new Set<string>([...EMPTY_TYPES, 'TSBooleanKeyword', 'TSLiteralType']);

function withoutIndex(members: readonly TSESTree.TypeElement[]): boolean {
  return members.every(({ type }) => type !== AST_NODE_TYPES.TSIndexSignature);
}

function interfaceStep(goal: Goal, node: TSESTree.TSInterfaceDeclaration): Step<Goal> {
  const { body } = node.body;
  const bases = node.extends;
  if (!withoutIndex(body) || body.length + bases.length === 0) {
    return false;
  }
  return bases.map((base) => ({ ...goal, node: base }));
}

function declaredStep(goal: Goal, { module, definition }: Declaration): Step<Goal> {
  const { node } = definition;
  if (node.type === AST_NODE_TYPES.TSTypeAliasDeclaration) {
    return [{ ...goal, module, node: node.typeAnnotation }];
  }
  if (goal.wanted === VALUES) {
    return node.type === AST_NODE_TYPES.TSEnumDeclaration;
  }
  return node.type === AST_NODE_TYPES.TSInterfaceDeclaration && [{ ...goal, module, node }];
}

function namedStep(goal: Goal, name: TSESTree.Node): Step<Goal> {
  const declaration = declarationAt(goal.module, name);
  return declaration !== undefined && declaredStep(goal, declaration);
}

function referenceStep(goal: Goal, node: TSESTree.TSTypeReference): Step<Goal> {
  const argument = node.typeArguments?.params[0];
  const kept = goal.wanted === FIELDS ? SAME_FIELDS : SAME_VALUES;
  if (argument !== undefined) {
    return kept.has(nameOf(node.typeName)) && [{ ...goal, node: argument }];
  }
  const { typeName } = node;
  return typeName.type === AST_NODE_TYPES.TSQualifiedName
    ? goal.wanted === VALUES && isEnumMember(goal.module, typeName)
    : namedStep(goal, typeName);
}

function isEnumMember(module: FileContext, name: TSESTree.TSQualifiedName): boolean {
  const found = declarationAt(module, name.left);
  return found?.definition.type === DefinitionType.TSEnumName;
}

function writtenConstant(
  goal: Goal,
  type: TSESTree.TypeNode | undefined,
): TSESTree.Expression | undefined {
  const found =
    type?.type === AST_NODE_TYPES.TSTypeQuery
      ? declarationAt(goal.module, type.exprName)
      : undefined;
  const value = found && constantValue(found);
  return value?.type === AST_NODE_TYPES.TSAsExpression ||
    value?.type === AST_NODE_TYPES.TSSatisfiesExpression
    ? value.expression
    : value;
}

function keysStep(goal: Goal, node: TSESTree.TSTypeOperator): Step<Goal> {
  if (node.operator !== 'keyof' || node.typeAnnotation === undefined) {
    return false;
  }
  const constant = writtenConstant(goal, node.typeAnnotation);
  if (constant?.type === AST_NODE_TYPES.ObjectExpression) {
    return constant.properties.every((property) => property.type === AST_NODE_TYPES.Property);
  }
  return [{ ...goal, wanted: FIELDS, node: node.typeAnnotation }];
}

function elementStep(goal: Goal, node: TSESTree.TSIndexedAccessType): boolean {
  const constant = writtenConstant(goal, node.objectType);
  return (
    node.indexType.type === AST_NODE_TYPES.TSNumberKeyword &&
    constant?.type === AST_NODE_TYPES.ArrayExpression &&
    constant.elements.every((element) => element?.type === AST_NODE_TYPES.Literal)
  );
}

function valuesStep(goal: Goal): Step<Goal> {
  const { node } = goal;
  if (node.type === AST_NODE_TYPES.TSTypeOperator) {
    return keysStep(goal, node);
  }
  return node.type === AST_NODE_TYPES.TSIndexedAccessType
    ? elementStep(goal, node)
    : CLOSED_VALUES.has(node.type);
}

function fieldsStep(goal: Goal): Step<Goal> {
  const { node } = goal;
  if (node.type === AST_NODE_TYPES.TSInterfaceDeclaration) {
    return interfaceStep(goal, node);
  }
  if (node.type === AST_NODE_TYPES.TSInterfaceHeritage) {
    return node.typeArguments === undefined && namedStep(goal, node.expression);
  }
  if (node.type === AST_NODE_TYPES.TSIntersectionType) {
    return node.types.map((part) => ({ ...goal, node: part }));
  }
  return (
    node.type === AST_NODE_TYPES.TSTypeLiteral &&
    node.members.length > 0 &&
    withoutIndex(node.members)
  );
}

function stepOf(goal: Goal): Step<Goal> {
  const { node, wanted } = goal;
  if (node.type === AST_NODE_TYPES.TSUnionType) {
    const parts = node.types.filter(({ type }) => !EMPTY_TYPES.has(type));
    return parts.map((part) => ({ ...goal, node: part }));
  }
  if (node.type === AST_NODE_TYPES.TSTypeReference) {
    return referenceStep(goal, node);
  }
  return wanted === FIELDS ? fieldsStep(goal) : valuesStep(goal);
}

export function hasFixedFields(module: FileContext, node: TSESTree.Node): boolean {
  return everyStep<Goal>({ module, node, wanted: FIELDS }, MAX_STEPS, stepOf);
}

export function hasFixedValues(module: FileContext, node: TSESTree.Node): boolean {
  return everyStep<Goal>({ module, node, wanted: VALUES }, MAX_STEPS, stepOf);
}
